import { isTauri } from '../ipc/client';
import { onRecordingTick } from '../ipc/capture';
import {
  deleteCamera as ipcDeleteCamera,
  listCameras as ipcListCameras,
  reorderCameras as ipcReorderCameras,
  saveCamera as ipcSaveCamera
} from '../ipc/cameras';
import {
  onCameraHevcUnsupported,
  onCameraStatus,
  setHostHevcSupport,
  streamSwitchProfile
} from '../ipc/stream';
import { onPtzTourState } from '../ipc/ptz';
import {
  onTrayAction,
  onTrayVisibility,
  windowSetFullscreenState,
  windowTogglePip
} from '../ipc/window';
import { probeHevcSupport } from '../media/hevcProbe';
import type { Keybindings, ShortcutAction } from '../keybindings';
import type { AudioInputDevice } from '../media/microphone';
import type {
  CameraRecordDto,
  CameraStatusEvent,
  DeviceInformationDto,
  HevcUnsupportedEvent,
  PtzTourDto,
  PtzTourStateEvent,
  PtzTourStepDto,
  RecordingTickEvent,
  ReplaySessionDto,
  SaveCameraInput,
  UpdateCheckDto
} from '../ipc/types';
import type {
  Camera,
  CameraStatus,
  ImagingSettings,
  IrMode,
  LayoutMode,
  RecordingSegment,
  StreamMode,
  StreamQuality,
  ThemeMode
} from '../types';
import { CaptureTalkbackStore } from './captureTalkback.svelte';
import { createMockCamera, INITIAL_CAMERAS, MOCK_DISCOVERED, MOCK_SEGMENTS } from './mockData';
import { PlaybackStore } from './playback.svelte';
import { PtzImagingStore } from './ptzImaging.svelte';
import { SettingsStore } from './settings.svelte';

export { MOCK_DISCOVERED, MOCK_SEGMENTS };

function recordToCamera(record: CameraRecordDto): Camera {
  const activeProfileToken =
    record.preferredProfileToken ?? record.profiles[0]?.token ?? null;
  const activeProfile =
    record.profiles.find((p) => p.token === activeProfileToken) ?? record.profiles[0];
  const resolution = activeProfile?.height ? `${activeProfile.height}p` : 'Connecting';

  return {
    id: record.id,
    name: record.name,
    ip: record.ip,
    status: 'connecting',
    quality:
      activeProfileToken && activeProfileToken === record.substreamProfileToken ? 'SD' : 'HD',
    resolution,
    scene: 'living',
    hasPtz: record.capabilities.hasPtz,
    hasAudio: record.capabilities.hasAudio,
    hasProfileG: record.capabilities.hasProfileG,
    panOffset: 0,
    tiltOffset: 0,
    zoomFactor: 1,
    activePresetId: null,
    presets: [],
    tours: [],
    imaging: { ir: 'auto', brightness: 50, contrast: 50, saturation: 50, sharpness: 50 },
    onvifPort: record.onvifPort,
    xaddr: record.xaddr,
    rtspUrl: record.rtspUrl,
    username: record.username,
    transport: record.transport,
    preferredProfileToken: record.preferredProfileToken,
    substreamProfileToken: record.substreamProfileToken,
    activeProfileToken,
    profiles: record.profiles,
    codec: activeProfile?.codec ?? null,
    fps: activeProfile?.fps ?? 0,
    bitrateKbps: 0,
    lastError: null
  };
}

function mapStreamStateToStatus(state: CameraStatusEvent['state']): CameraStatus {
  switch (state) {
    case 'streaming':
      return 'live';
    case 'connecting':
      return 'connecting';
    case 'reconnecting':
      return 'reconnecting';
    case 'auth_error':
      return 'auth_error';
    case 'disconnected':
    default:
      return 'offline';
  }
}

export function resolveTargetProfileToken(
  cam: Camera,
  isFocusTile: boolean,
  override?: StreamQuality
): string | null {
  const mainToken = cam.preferredProfileToken ?? cam.profiles?.[0]?.token ?? null;
  const subToken = cam.substreamProfileToken ?? mainToken;
  if (override === 'HD') return mainToken;
  if (override === 'SD') return subToken;
  return isFocusTile ? mainToken : subToken;
}

class AppStore {
  private readonly runningInTauri = isTauri();

  cameras = $state<Camera[]>(this.runningInTauri ? [] : INITIAL_CAMERAS);
  activeCameraId = $state<string>(this.runningInTauri ? '' : 'cam-living');
  hevcSupported = $state<boolean>(true);
  hevcAlerts = $state<Record<string, HevcUnsupportedEvent>>({});
  reconnectNonce = $state<Record<string, number>>({});
  qualityOverrides = $state<Record<string, StreamQuality>>({});

  // Launch state: cleanest live stage first (both drawers hidden)
  sidebarOpen = $state<boolean>(false);
  inspectorOpen = $state<boolean>(false);
  inspectorTab = $state<'ptz' | 'imaging'>('ptz');

  layout = $state<LayoutMode>('1x1');
  previousGridLayout = $state<LayoutMode | null>(null);
  mode = $state<StreamMode>('live');

  pipOpen = $state<boolean>(false);
  trayHidden = $state<boolean>(false);
  fullscreen = $state<boolean>(false);
  addCameraOpen = $state<boolean>(false);
  settingsOpen = $state<boolean>(false);

  private readonly settingsStore: SettingsStore;
  private readonly ptzImagingStore: PtzImagingStore;
  private readonly captureTalkbackStore: CaptureTalkbackStore;
  private readonly playbackStore: PlaybackStore;

  constructor() {
    const checkTauri = () => this.runningInTauri;
    const getActive = () => this.activeCamera;
    const getById = (id: string) => this.cameras.find((c) => c.id === id);

    this.captureTalkbackStore = new CaptureTalkbackStore({
      isTauri: checkTauri,
      getActiveCamera: getActive,
      getCameras: () => this.cameras,
      getMode: () => this.mode,
      getMicDeviceId: () => this.settingsStore.micDeviceId
    });

    this.settingsStore = new SettingsStore({
      isTauri: checkTauri,
      onAudioSettingsLoaded: (audioByCam) => this.captureTalkbackStore.setLoadedAudio(audioByCam)
    });

    this.ptzImagingStore = new PtzImagingStore({
      isTauri: checkTauri,
      getActiveCamera: getActive,
      getCameraById: getById
    });

    this.playbackStore = new PlaybackStore({
      isTauri: checkTauri,
      getActiveCamera: getActive,
      getMode: () => this.mode
    });
  }

  get activeCamera(): Camera | null {
    return this.cameras.find((c) => c.id === this.activeCameraId) ?? this.cameras[0] ?? null;
  }

  get visibleCameras(): Camera[] {
    if (this.layout === '1x1') {
      return this.activeCamera ? [this.activeCamera] : [];
    }
    if (this.layout === 'focus') {
      if (!this.activeCamera) return [];
      const strip = this.cameras.filter((c) => c.id !== this.activeCamera!.id).slice(0, 3);
      return [this.activeCamera, ...strip];
    }
    const maxSlots = this.layout === '1x2' ? 2 : this.layout === '2x2' ? 4 : 9;
    const slice = this.cameras.slice(0, maxSlots);
    const active = this.activeCamera;
    if (active && !slice.some((c) => c.id === active.id) && slice.length > 0) {
      return [...slice.slice(0, maxSlots - 1), active];
    }
    return slice;
  }

  // --- Settings delegation ---
  get theme(): ThemeMode { return this.settingsStore.theme; }
  get micDeviceId(): string { return this.settingsStore.micDeviceId; }
  get micDevices(): AudioInputDevice[] { return this.settingsStore.micDevices; }
  get snapshotDir(): string { return this.settingsStore.snapshotDir; }
  get recordingDir(): string { return this.settingsStore.recordingDir; }
  get filenameTemplate(): string { return this.settingsStore.filenameTemplate; }
  get closeToTray(): boolean { return this.settingsStore.closeToTray; }
  get autoUpdate(): boolean { return this.settingsStore.autoUpdate; }
  get keybindings(): Keybindings { return this.settingsStore.keybindings; }
  get appVersion(): string { return this.settingsStore.appVersion; }
  get updateCheck(): UpdateCheckDto | null { return this.settingsStore.updateCheck; }
  get updateChecking(): boolean { return this.settingsStore.updateChecking; }
  get updateInstalling(): boolean { return this.settingsStore.updateInstalling; }

  setTheme(mode: ThemeMode) { this.settingsStore.setTheme(mode); }
  loadAppSettings() { return this.settingsStore.loadFromDisk(); }
  refreshMicDevices() { return this.settingsStore.refreshMicDevices(); }
  setMicDeviceId(deviceId: string) { this.settingsStore.setMicDeviceId(deviceId); }
  setSnapshotDir(dir: string) { this.settingsStore.setSnapshotDir(dir); }
  setRecordingDir(dir: string) { this.settingsStore.setRecordingDir(dir); }
  setFilenameTemplate(template: string) { this.settingsStore.setFilenameTemplate(template); }
  setCloseToTray(enabled: boolean) { this.settingsStore.setCloseToTray(enabled); }
  setAutoUpdate(enabled: boolean) { this.settingsStore.setAutoUpdate(enabled); }
  setKeybinding(action: ShortcutAction, binding: string) { this.settingsStore.setKeybinding(action, binding); }
  resetKeybindings() { this.settingsStore.resetKeybindings(); }
  checkForUpdates(silent = false) { return this.settingsStore.checkForUpdates(silent); }
  installUpdate() { return this.settingsStore.installUpdate(); }

  // --- Capture & Talkback delegation ---
  get talkActive(): boolean { return this.captureTalkbackStore.talkActive; }
  get talkMode(): 'off' | 'ptt' | 'toggle' { return this.captureTalkbackStore.talkMode; }
  get talkCameraId(): string | null { return this.captureTalkbackStore.talkCameraId; }
  get talkError(): string | null { return this.captureTalkbackStore.talkError; }
  get muted(): boolean { return this.captureTalkbackStore.muted; }
  get volume(): number { return this.captureTalkbackStore.volume; }
  get recordingByCamera(): Record<string, RecordingTickEvent> { return this.captureTalkbackStore.recordingByCamera; }
  get activeCameraRecording(): boolean { return this.captureTalkbackStore.activeCameraRecording; }
  get activeCameraRecordingSeconds(): number { return this.captureTalkbackStore.activeCameraRecordingSeconds; }
  get recording(): boolean { return this.captureTalkbackStore.recording; }
  get recordingSeconds(): number { return this.captureTalkbackStore.recordingSeconds; }
  get snapshotToastVisible(): boolean { return this.captureTalkbackStore.snapshotToastVisible; }
  get snapshotFilename(): string { return this.captureTalkbackStore.snapshotFilename; }
  get lastSnapshotPath(): string { return this.captureTalkbackStore.lastSnapshotPath; }
  get snapshotCopied(): boolean { return this.captureTalkbackStore.snapshotCopied; }
  get captureError(): string | null { return this.captureTalkbackStore.captureError; }
  set captureError(val: string | null) { this.captureTalkbackStore.captureError = val; }

  isCameraMuted(cameraId: string) { return this.captureTalkbackStore.isCameraMuted(cameraId); }
  getCameraVolume(cameraId: string) { return this.captureTalkbackStore.getCameraVolume(cameraId); }
  isCameraRecording(cameraId: string) { return this.captureTalkbackStore.isCameraRecording(cameraId); }
  getCameraRecordingSeconds(cameraId: string) { return this.captureTalkbackStore.getCameraRecordingSeconds(cameraId); }
  startTalk(mode: 'ptt' | 'toggle') { return this.captureTalkbackStore.startTalk(mode); }
  stopTalk() { this.captureTalkbackStore.stopTalk(); }
  toggleTalk() { this.captureTalkbackStore.toggleTalk(); }
  toggleMute(cameraId?: string) { this.captureTalkbackStore.toggleMute(cameraId); }
  muteAll() { this.captureTalkbackStore.muteAll(); }
  setCameraVolume(cameraId: string, volume: number) { this.captureTalkbackStore.setCameraVolume(cameraId, volume); }
  toggleRecord() { this.captureTalkbackStore.toggleRecord(); }
  captureSnapshot(preferFallback = false) { return this.captureTalkbackStore.captureSnapshot(preferFallback); }
  copyLastSnapshot() { return this.captureTalkbackStore.copyLastSnapshot(); }
  openLastSnapshotFolder() { return this.captureTalkbackStore.openLastSnapshotFolder(); }
  dismissSnapshotToast() { this.captureTalkbackStore.dismissSnapshotToast(); }

  // --- PTZ & Imaging delegation ---
  get ptzSpeed(): number { return this.ptzImagingStore.ptzSpeed; }
  set ptzSpeed(val: number) { this.ptzImagingStore.ptzSpeed = val; }
  get ptzBusy(): boolean { return this.ptzImagingStore.ptzBusy; }
  get ptzError(): string | null { return this.ptzImagingStore.ptzError; }
  set ptzError(val: string | null) { this.ptzImagingStore.ptzError = val; }
  get patrolStateByCamera(): Record<string, PtzTourStateEvent> { return this.ptzImagingStore.patrolStateByCamera; }
  get patrolActive(): boolean { return this.ptzImagingStore.patrolActive; }
  get deviceInfoByCamera(): Record<string, DeviceInformationDto> { return this.ptzImagingStore.deviceInfoByCamera; }
  get imagingBusy(): boolean { return this.ptzImagingStore.imagingBusy; }
  get imagingError(): string | null { return this.ptzImagingStore.imagingError; }
  get clockSyncFeedback(): string | null { return this.ptzImagingStore.clockSyncFeedback; }
  get rebootFeedback(): string | null { return this.ptzImagingStore.rebootFeedback; }
  get rebootConfirming(): boolean { return this.ptzImagingStore.rebootConfirming; }
  set rebootConfirming(val: boolean) { this.ptzImagingStore.rebootConfirming = val; }

  loadPtzData(cameraId: string, syncRemote = false) { return this.ptzImagingStore.loadPtzData(cameraId, syncRemote); }
  startPtzMove(pan: number, tilt: number, zoom = 0) { this.ptzImagingStore.startPtzMove(pan, tilt, zoom); }
  stopPtz(fallbackToActive = true) { this.ptzImagingStore.stopPtz(fallbackToActive); }
  gotoPreset(hotkeyOrId: number | string) { return this.ptzImagingStore.gotoPreset(hotkeyOrId); }
  savePreset(name: string, hotkey: number | null) { return this.ptzImagingStore.savePreset(name, hotkey); }
  removePreset(presetId: string) { return this.ptzImagingStore.removePreset(presetId); }
  syncPresets() { return this.ptzImagingStore.syncPresets(); }
  saveTour(name: string, steps: PtzTourStepDto[], tourId?: string): Promise<PtzTourDto | null> {
    return this.ptzImagingStore.saveTour(name, steps, tourId);
  }
  deleteTour(tourId: string) { return this.ptzImagingStore.deleteTour(tourId); }
  togglePatrol(tourId?: string) { return this.ptzImagingStore.togglePatrol(tourId); }
  stopPatrol(cameraId?: string) { return this.ptzImagingStore.stopPatrol(cameraId); }
  loadImagingAndDeviceInfo(cameraId: string) { return this.ptzImagingStore.loadImagingAndDeviceInfo(cameraId); }
  setIrMode(ir: IrMode) { this.ptzImagingStore.setIrMode(ir); }
  updateImaging<K extends keyof ImagingSettings>(key: K, value: ImagingSettings[K]) {
    this.ptzImagingStore.updateImaging(key, value);
  }
  resetImaging() { return this.ptzImagingStore.resetImaging(); }
  syncCameraClock() { return this.ptzImagingStore.syncCameraClock(); }
  rebootCamera() { return this.ptzImagingStore.rebootCamera(); }

  // --- Playback delegation ---
  get playbackPlaying(): boolean { return this.playbackStore.playbackPlaying; }
  get playbackDate(): string { return this.playbackStore.playbackDate; }
  get playbackPct(): number { return this.playbackStore.playbackPct; }
  get playbackSpeed(): number { return this.playbackStore.playbackSpeed; }
  get playbackTimecode(): string { return this.playbackStore.playbackTimecode; }
  get playbackSegments(): RecordingSegment[] { return this.playbackStore.playbackSegments; }
  get playbackLoading(): boolean { return this.playbackStore.playbackLoading; }
  get playbackError(): string | null { return this.playbackStore.playbackError; }
  get playbackSession(): ReplaySessionDto | null { return this.playbackStore.playbackSession; }
  get playbackScrubbing(): boolean { return this.playbackStore.playbackScrubbing; }
  set playbackScrubbing(val: boolean) { this.playbackStore.playbackScrubbing = val; }

  stopPlaybackSession() { this.playbackStore.stopPlaybackSession(); }
  loadPlaybackSegments(dateIso?: string) { return this.playbackStore.loadPlaybackSegments(dateIso); }
  updatePlaybackTimeFromStream(currentIso: string) { this.playbackStore.updatePlaybackTimeFromStream(currentIso); }
  scrubTimeline(pct: number, commit = true) { this.playbackStore.scrubTimeline(pct, commit); }
  stepPlaybackSeconds(deltaSeconds: number) { this.playbackStore.stepPlaybackSeconds(deltaSeconds); }
  cyclePlaybackSpeed() { this.playbackStore.cyclePlaybackSpeed(); }
  togglePlaybackPlay() { this.playbackStore.togglePlaybackPlay(); }

  // --- Core camera & workspace coordination ---
  isCameraFocusTile(camId: string): boolean {
    if (this.layout === '1x1') return true;
    if (this.layout === 'focus') return camId === this.activeCamera?.id;
    return false;
  }

  syncVisibleStreamProfiles() {
    for (const cam of this.visibleCameras) {
      const isFocus = this.isCameraFocusTile(cam.id);
      const override = this.qualityOverrides[cam.id];
      const desiredQuality: StreamQuality =
        override ?? (isFocus ? 'HD' : cam.substreamProfileToken || !this.runningInTauri ? 'SD' : 'HD');

      if (!this.runningInTauri) {
        if (cam.quality !== desiredQuality) {
          cam.quality = desiredQuality;
          cam.resolution =
            cam.status === 'offline' || cam.status === 'auth_error'
              ? 'Offline'
              : desiredQuality === 'HD'
                ? '1080p'
                : '480p';
        }
        continue;
      }

      const targetToken = resolveTargetProfileToken(cam, isFocus, override);
      if (targetToken && targetToken !== cam.activeProfileToken) {
        void this.switchCameraProfile(cam.id, targetToken).catch(() => {});
      } else {
        cam.quality =
          targetToken && targetToken === cam.substreamProfileToken ? 'SD' : 'HD';
      }
    }
  }

  async init(): Promise<() => void> {
    if (!this.runningInTauri) {
      return () => {};
    }

    const unlistenStatus = await onCameraStatus((ev) => this.applyStatusEvent(ev));
    const unlistenHevc = await onCameraHevcUnsupported((ev) => {
      this.hevcAlerts = { ...this.hevcAlerts, [ev.cameraId]: ev };
    });
    const unlistenTour = await onPtzTourState((ev) => this.ptzImagingStore.applyTourStateEvent(ev));
    const unlistenRec = await onRecordingTick((ev) => this.captureTalkbackStore.applyRecordingTick(ev));
    const unlistenTrayAction = await onTrayAction((ev) => {
      if (ev.action === 'mute_all') {
        this.muteAll();
      } else if (ev.action === 'snapshot_active') {
        void this.captureSnapshot();
      } else if (ev.action === 'toggle_pip') {
        void this.togglePip();
      }
    });
    const unlistenTrayVis = await onTrayVisibility((ev) => {
      this.trayHidden = ev.hidden;
      if (ev.hidden) {
        this.stopTalk();
        this.stopPtz();
        this.ptzImagingStore.clearAllPatrolStates();
        this.stopPlaybackSession();
      } else if (this.mode === 'playback') {
        void this.loadPlaybackSegments();
      }
    });

    const detachTheme = this.settingsStore.attachSystemThemeListener();

    const hevc = await probeHevcSupport();
    this.hevcSupported = hevc.supported;
    await setHostHevcSupport(hevc.supported).catch(() => {});

    await this.settingsStore.loadFromDisk();
    await this.refreshCameras();
    this.settingsStore.loadRuntimeInfo();

    return () => {
      this.stopTalk();
      this.stopPlaybackSession();
      detachTheme();
      unlistenStatus();
      unlistenHevc();
      unlistenTour();
      unlistenRec();
      unlistenTrayAction();
      unlistenTrayVis();
    };
  }

  async refreshCameras(): Promise<void> {
    if (!this.runningInTauri) return;
    const records = await ipcListCameras();
    this.cameras = records.map(recordToCamera);
    if (
      this.cameras.length > 0 &&
      !this.cameras.some((c) => c.id === this.activeCameraId)
    ) {
      this.activeCameraId = this.cameras[0].id;
    } else if (this.cameras.length === 0) {
      this.activeCameraId = '';
    }
    this.syncVisibleStreamProfiles();
    if (this.activeCameraId) {
      void this.loadPtzData(this.activeCameraId, false);
    }
  }

  private applyStatusEvent(ev: CameraStatusEvent) {
    const cam = this.cameras.find((c) => c.id === ev.cameraId);
    if (!cam) return;

    cam.status = mapStreamStateToStatus(ev.state);
    if (ev.profileToken) cam.activeProfileToken = ev.profileToken;
    if (ev.resolution) cam.resolution = ev.resolution;
    if (ev.codec) cam.codec = ev.codec;
    cam.fps = ev.fps;
    cam.bitrateKbps = ev.bitrateKbps;
    cam.lastError = ev.error;

    if (ev.codec && ev.codec.toUpperCase() === 'H264' && this.hevcAlerts[ev.cameraId]) {
      const next = { ...this.hevcAlerts };
      delete next[ev.cameraId];
      this.hevcAlerts = next;
    }
  }

  async saveRealCamera(input: SaveCameraInput): Promise<Camera> {
    if (!this.runningInTauri) {
      this.addCamera(input.name, input.ip);
      return this.activeCamera!;
    }
    const saved = await ipcSaveCamera(input);
    const cam = recordToCamera(saved);
    const idx = this.cameras.findIndex((c) => c.id === cam.id);
    if (idx >= 0) {
      this.cameras[idx] = cam;
    } else {
      this.cameras.push(cam);
    }
    this.activeCameraId = cam.id;
    this.addCameraOpen = false;
    this.syncVisibleStreamProfiles();
    return cam;
  }

  async deleteCamera(id: string): Promise<void> {
    if (this.playbackStore.playbackCameraId === id) {
      this.stopPlaybackSession();
    }
    this.ptzImagingStore.cleanupCamera(id);
    this.captureTalkbackStore.cleanupCamera(id);
    if (this.runningInTauri) {
      await ipcDeleteCamera(id);
    }
    this.cameras = this.cameras.filter((c) => c.id !== id);
    if (this.activeCameraId === id) {
      this.activeCameraId = this.cameras[0]?.id ?? '';
    }
    if (id in this.hevcAlerts) {
      const next = { ...this.hevcAlerts };
      delete next[id];
      this.hevcAlerts = next;
    }
    if (id in this.qualityOverrides) {
      const next = { ...this.qualityOverrides };
      delete next[id];
      this.qualityOverrides = next;
    }
    this.syncVisibleStreamProfiles();
  }

  async reorderCameras(orderedIds: string[]): Promise<void> {
    const prev = [...this.cameras];
    const byId = new Map(prev.map((c) => [c.id, c]));
    const reordered: Camera[] = [];
    for (const id of orderedIds) {
      const cam = byId.get(id);
      if (cam) {
        reordered.push(cam);
        byId.delete(id);
      }
    }
    for (const remaining of byId.values()) {
      reordered.push(remaining);
    }
    this.cameras = reordered;
    this.syncVisibleStreamProfiles();

    if (this.runningInTauri) {
      try {
        await ipcReorderCameras(reordered.map((c) => c.id));
      } catch (err) {
        this.cameras = prev;
        this.syncVisibleStreamProfiles();
        throw err;
      }
    }
  }

  async switchCameraProfile(id: string, profileToken: string): Promise<void> {
    const cam = this.cameras.find((c) => c.id === id);
    if (!cam) return;
    cam.activeProfileToken = profileToken;
    cam.quality = profileToken === cam.substreamProfileToken ? 'SD' : 'HD';

    if (this.hevcAlerts[id]) {
      const next = { ...this.hevcAlerts };
      delete next[id];
      this.hevcAlerts = next;
    }

    if (this.runningInTauri) {
      await streamSwitchProfile(id, profileToken);
      if (cam.status === 'offline' || cam.status === 'auth_error') {
        this.reconnectNonce = {
          ...this.reconnectNonce,
          [id]: (this.reconnectNonce[id] ?? 0) + 1
        };
      }
    }
  }

  selectCamera(id: string) {
    if (this.talkActive && this.talkCameraId && this.talkCameraId !== id) {
      this.stopTalk();
    }
    this.ptzImagingStore.stopMovingIfNot(id);
    this.activeCameraId = id;
    this.ptzImagingStore.clearSelectionFeedback();
    this.syncVisibleStreamProfiles();
    if (this.mode === 'playback') {
      void this.loadPlaybackSegments();
    }
    if (this.runningInTauri) {
      void this.loadPtzData(id, false);
      if (this.inspectorOpen && this.inspectorTab === 'imaging') {
        void this.loadImagingAndDeviceInfo(id);
      }
    }
  }

  toggleSidebar() {
    this.sidebarOpen = !this.sidebarOpen;
  }

  toggleInspector() {
    this.inspectorOpen = !this.inspectorOpen;
    if (this.inspectorOpen && this.activeCameraId && this.runningInTauri) {
      void this.loadPtzData(this.activeCameraId, false);
      if (this.inspectorTab === 'imaging') {
        void this.loadImagingAndDeviceInfo(this.activeCameraId);
      }
    }
  }

  setInspectorTab(tab: 'ptz' | 'imaging') {
    this.inspectorTab = tab;
    if (tab === 'imaging' && this.activeCameraId && this.runningInTauri) {
      void this.loadImagingAndDeviceInfo(this.activeCameraId);
    }
  }

  setLayout(next: LayoutMode) {
    this.layout = next;
    if (next !== '1x1') {
      this.previousGridLayout = null;
    }
    this.syncVisibleStreamProfiles();
  }

  toggleGridFocus(camId: string) {
    this.activeCameraId = camId;
    if (this.layout !== '1x1') {
      this.previousGridLayout = this.layout;
      this.layout = '1x1';
    } else if (this.previousGridLayout) {
      this.layout = this.previousGridLayout;
      this.previousGridLayout = null;
    }
    this.syncVisibleStreamProfiles();
  }

  exitFocusToGrid(): boolean {
    if (this.layout === '1x1' && this.previousGridLayout) {
      this.layout = this.previousGridLayout;
      this.previousGridLayout = null;
      this.syncVisibleStreamProfiles();
      return true;
    }
    return false;
  }

  setMode(next: StreamMode) {
    if (next === this.mode) return;
    if (next !== 'live' && this.talkActive) {
      this.stopTalk();
    }
    this.mode = next;
    if (next === 'playback') {
      void this.loadPlaybackSegments();
    } else {
      this.stopPlaybackSession();
    }
  }

  async togglePip(force?: boolean): Promise<void> {
    const next = typeof force === 'boolean' ? force : !this.pipOpen;
    if (next && this.fullscreen) {
      this.fullscreen = false;
    }
    if (next && this.mode === 'playback') {
      this.setMode('live');
    }
    if (!this.runningInTauri) {
      this.pipOpen = next;
      return;
    }
    try {
      this.pipOpen = await windowTogglePip(next);
    } catch {
      // keep previous pipOpen when native window transition fails
    }
  }

  toggleFullscreen() {
    if (this.pipOpen) {
      void this.togglePip(false);
    }
    this.fullscreen = !this.fullscreen;
    if (this.fullscreen) {
      this.sidebarOpen = false;
      this.inspectorOpen = false;
    }
    if (this.runningInTauri) {
      void windowSetFullscreenState(this.fullscreen).catch(() => {});
    }
  }

  toggleQuality(cameraId?: string) {
    const cam = cameraId
      ? this.cameras.find((c) => c.id === cameraId) ?? null
      : this.activeCamera;
    if (!cam) return;
    if (this.runningInTauri) {
      if (!cam.preferredProfileToken || !cam.substreamProfileToken) return;
      const nextQuality: StreamQuality = cam.quality === 'HD' ? 'SD' : 'HD';
      this.qualityOverrides = {
        ...this.qualityOverrides,
        [cam.id]: nextQuality
      };
      const nextToken =
        nextQuality === 'SD' ? cam.substreamProfileToken : cam.preferredProfileToken;
      void this.switchCameraProfile(cam.id, nextToken);
      return;
    }
    const nextQuality: StreamQuality = cam.quality === 'HD' ? 'SD' : 'HD';
    this.qualityOverrides = {
      ...this.qualityOverrides,
      [cam.id]: nextQuality
    };
    cam.quality = nextQuality;
    cam.resolution =
      cam.status === 'offline' || cam.status === 'auth_error'
        ? 'Offline'
        : nextQuality === 'HD'
          ? '1080p'
          : '480p';
  }

  reconnectCamera(id: string) {
    const cam = this.cameras.find((c) => c.id === id);
    if (!cam) return;
    if (this.runningInTauri) {
      cam.status = 'connecting';
      cam.lastError = null;
      this.reconnectNonce = {
        ...this.reconnectNonce,
        [id]: (this.reconnectNonce[id] ?? 0) + 1
      };
      return;
    }
    cam.status = 'live';
    cam.quality = 'HD';
    cam.resolution = '1080p';
  }

  addCamera(name: string, ip: string) {
    const newCam = createMockCamera(name, ip);
    this.cameras.push(newCam);
    this.activeCameraId = newCam.id;
    this.addCameraOpen = false;
  }
}

export const app = new AppStore();

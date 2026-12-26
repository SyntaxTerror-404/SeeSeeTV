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
  streamSwitchProfile
} from '../ipc/stream';
import { onPtzTourState } from '../ipc/ptz';
import {
  onTrayAction,
  onTrayVisibility,
  windowSetFullscreenState,
  windowTogglePip
} from '../ipc/window';
import { resolveTargetProfileToken, selectVisibleCameras } from '../cameraLayout';
import type {
  CameraRecordDto,
  CameraStatusEvent,
  HevcUnsupportedEvent,
  SaveCameraInput
} from '../ipc/types';
import type {
  Camera,
  CameraStatus,
  LayoutMode,
  StreamMode,
  StreamQuality
} from '../types';
import { CaptureTalkbackStore } from './captureTalkback.svelte';
import { createMockCamera, INITIAL_CAMERAS, MOCK_DISCOVERED } from './mockData';
import { PlaybackStore } from './playback.svelte';
import { PtzImagingStore } from './ptzImaging.svelte';
import { SettingsStore } from './settings.svelte';

export { MOCK_DISCOVERED, resolveTargetProfileToken };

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

class AppStore {
  private readonly runningInTauri = isTauri();

  cameras = $state<Camera[]>(
    import.meta.env.DEV && !this.runningInTauri ? INITIAL_CAMERAS : []
  );
  activeCameraId = $state<string>(
    import.meta.env.DEV && !this.runningInTauri ? 'cam-living' : ''
  );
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

  readonly settings: SettingsStore;
  readonly ptz: PtzImagingStore;
  readonly capture: CaptureTalkbackStore;
  readonly playback: PlaybackStore;

  constructor() {
    const checkTauri = () => this.runningInTauri;
    const getActive = () => this.activeCamera;
    const getById = (id: string) => this.cameras.find((c) => c.id === id);

    this.capture = new CaptureTalkbackStore({
      isTauri: checkTauri,
      getActiveCamera: getActive,
      getCameras: () => this.cameras,
      getMode: () => this.mode,
      getMicDeviceId: () => this.settings.micDeviceId
    });

    this.settings = new SettingsStore({
      isTauri: checkTauri,
      onAudioSettingsLoaded: (audioByCam) => this.capture.setLoadedAudio(audioByCam)
    });

    this.ptz = new PtzImagingStore({
      isTauri: checkTauri,
      getActiveCamera: getActive,
      getCameraById: getById
    });

    this.playback = new PlaybackStore({
      isTauri: checkTauri,
      getActiveCamera: getActive,
      getMode: () => this.mode
    });
  }

  get activeCamera(): Camera | null {
    return this.cameras.find((c) => c.id === this.activeCameraId) ?? this.cameras[0] ?? null;
  }

  get visibleCameras(): Camera[] {
    return selectVisibleCameras(this.cameras, this.activeCamera, this.layout);
  }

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
    const unlistenTour = await onPtzTourState((ev) => this.ptz.applyTourStateEvent(ev));
    const unlistenRec = await onRecordingTick((ev) => this.capture.applyRecordingTick(ev));
    const unlistenTrayAction = await onTrayAction((ev) => {
      if (ev.action === 'mute_all') {
        this.capture.muteAll();
      } else if (ev.action === 'snapshot_active') {
        void this.capture.captureSnapshot();
      } else if (ev.action === 'toggle_pip') {
        void this.togglePip();
      }
    });
    const unlistenTrayVis = await onTrayVisibility((ev) => {
      this.trayHidden = ev.hidden;
      if (ev.hidden) {
        this.capture.stopTalk();
        this.ptz.stopPtz();
        this.ptz.clearAllPatrolStates();
        this.playback.stopPlaybackSession();
      } else if (this.mode === 'playback') {
        void this.playback.loadPlaybackSegments();
      }
    });

    const detachTheme = this.settings.attachSystemThemeListener();

    await this.settings.loadFromDisk();
    await this.refreshCameras();
    this.settings.loadRuntimeInfo();

    return () => {
      this.capture.stopTalk();
      this.playback.stopPlaybackSession();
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
      void this.ptz.loadPtzData(this.activeCameraId, false);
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
    if (this.playback.playbackCameraId === id) {
      this.playback.stopPlaybackSession();
    }
    this.ptz.cleanupCamera(id);
    this.capture.cleanupCamera(id);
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
    if (this.capture.talkActive && this.capture.talkCameraId && this.capture.talkCameraId !== id) {
      this.capture.stopTalk();
    }
    this.ptz.stopMovingIfNot(id);
    this.activeCameraId = id;
    this.ptz.clearSelectionFeedback();
    this.syncVisibleStreamProfiles();
    if (this.mode === 'playback') {
      void this.playback.loadPlaybackSegments();
    }
    if (this.runningInTauri) {
      void this.ptz.loadPtzData(id, false);
      if (this.inspectorOpen && this.inspectorTab === 'imaging') {
        void this.ptz.loadImagingAndDeviceInfo(id);
      }
    }
  }

  toggleSidebar() {
    this.sidebarOpen = !this.sidebarOpen;
  }

  toggleInspector() {
    this.inspectorOpen = !this.inspectorOpen;
    if (this.inspectorOpen && this.activeCameraId && this.runningInTauri) {
      void this.ptz.loadPtzData(this.activeCameraId, false);
      if (this.inspectorTab === 'imaging') {
        void this.ptz.loadImagingAndDeviceInfo(this.activeCameraId);
      }
    }
  }

  setInspectorTab(tab: 'ptz' | 'imaging') {
    this.inspectorTab = tab;
    if (tab === 'imaging' && this.activeCameraId && this.runningInTauri) {
      void this.ptz.loadImagingAndDeviceInfo(this.activeCameraId);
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
    if (next !== 'live' && this.capture.talkActive) {
      this.capture.stopTalk();
    }
    this.mode = next;
    if (next === 'playback') {
      void this.playback.loadPlaybackSegments();
    } else {
      this.playback.stopPlaybackSession();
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
    if (!import.meta.env.DEV) return;
    const newCam = createMockCamera(name, ip);
    this.cameras.push(newCam);
    this.activeCameraId = newCam.id;
    this.addCameraOpen = false;
  }
}

export const app = new AppStore();

import { isTauri } from '../ipc/client';
import {
  captureOpenFolder,
  captureReadSnapshot,
  captureSnapshot as ipcCaptureSnapshot,
  onRecordingTick,
  recordingStart,
  recordingStop
} from '../ipc/capture';
import {
  deleteCamera as ipcDeleteCamera,
  getSettings as ipcGetSettings,
  listCameras as ipcListCameras,
  reorderCameras as ipcReorderCameras,
  saveCamera as ipcSaveCamera,
  setSetting as ipcSetSetting
} from '../ipc/cameras';
import {
  onCameraHevcUnsupported,
  onCameraStatus,
  setHostHevcSupport,
  streamSwitchProfile,
  talkbackSendAudio,
  talkbackStart,
  talkbackStop
} from '../ipc/stream';
import {
  replayListSegments,
  replaySeek,
  replaySetPaused,
  replaySetSpeed,
  replayStart,
  replayStop
} from '../ipc/playback';
import {
  onPtzTourState,
  ptzDeleteTour,
  ptzGotoPreset,
  ptzListPresets,
  ptzListTours,
  ptzMove,
  ptzRemovePreset,
  ptzSavePreset,
  ptzSaveTour,
  ptzStop,
  ptzTourStart,
  ptzTourStop
} from '../ipc/ptz';
import {
  deviceGetInfo,
  deviceReboot,
  deviceSyncTime,
  imagingGet,
  imagingReset,
  imagingSet
} from '../ipc/imaging';
import {
  onTrayAction,
  onTrayVisibility,
  updaterCheck,
  updaterInstall,
  windowGetAppVersion,
  windowSetFullscreenState,
  windowSetTheme,
  windowTogglePip
} from '../ipc/window';
import {
  DEFAULT_KEYBINDINGS,
  normalizeKeybindings,
  type Keybindings,
  type ShortcutAction
} from '../keybindings';
import { probeHevcSupport } from '../media/hevcProbe';
import { listAudioInputs, MicCapture, type AudioInputDevice } from '../media/microphone';
import type {
  CameraRecordDto,
  CameraStatusEvent,
  DeviceInformationDto,
  HevcUnsupportedEvent,
  ImagingPatchDto,
  PtzPresetDto,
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
  DiscoveredDevice,
  ImagingSettings,
  IrMode,
  LayoutMode,
  RecordingSegment,
  StreamMode,
  StreamQuality,
  ThemeMode
} from '../types';

const INITIAL_CAMERAS: Camera[] = [
  {
    id: 'cam-living',
    name: 'Living Room',
    ip: '192.168.1.41',
    status: 'live',
    quality: 'HD',
    resolution: '1080p',
    scene: 'living',
    hasPtz: true,
    hasAudio: true,
    hasProfileG: true,
    panOffset: 0,
    tiltOffset: 0,
    zoomFactor: 1,
    activePresetId: 'p1',
    presets: [
      { id: 'p1', name: 'Entry', hotkey: 1, pan: 3, tilt: 0, zoom: 1.1 },
      { id: 'p2', name: 'Sofa', hotkey: 2, pan: 1, tilt: -1, zoom: 1.2 },
      { id: 'p3', name: 'Window', hotkey: 3, pan: -2, tilt: 1, zoom: 1.15 },
      { id: 'p4', name: 'Wide', hotkey: 4, pan: 0, tilt: 0, zoom: 1 }
    ],
    imaging: { ir: 'auto', brightness: 50, contrast: 54, saturation: 48, sharpness: 62 }
  },
  {
    id: 'cam-porch',
    name: 'Front Porch',
    ip: '192.168.1.42',
    status: 'live',
    quality: 'HD',
    resolution: '1080p',
    scene: 'porch',
    hasPtz: true,
    hasAudio: true,
    hasProfileG: true,
    panOffset: 0,
    tiltOffset: 0,
    zoomFactor: 1,
    activePresetId: 'p1',
    presets: [
      { id: 'p1', name: 'Steps', hotkey: 1, pan: 2, tilt: -1, zoom: 1.1 },
      { id: 'p2', name: 'Gate', hotkey: 2, pan: -2, tilt: 0, zoom: 1.25 },
      { id: 'p3', name: 'Drive', hotkey: 3, pan: -4, tilt: 1, zoom: 1.1 },
      { id: 'p4', name: 'Wide', hotkey: 4, pan: 0, tilt: 0, zoom: 1 }
    ],
    imaging: { ir: 'auto', brightness: 52, contrast: 56, saturation: 50, sharpness: 60 }
  },
  {
    id: 'cam-garage',
    name: 'Garage',
    ip: '192.168.1.43',
    status: 'reconnecting',
    quality: 'SD',
    resolution: '720p',
    scene: 'garage',
    hasPtz: false,
    hasAudio: false,
    hasProfileG: true,
    panOffset: 0,
    tiltOffset: 0,
    zoomFactor: 1,
    activePresetId: null,
    presets: [],
    imaging: { ir: 'night', brightness: 48, contrast: 58, saturation: 10, sharpness: 64 }
  },
  {
    id: 'cam-backyard',
    name: 'Backyard',
    ip: '192.168.1.44',
    status: 'offline',
    quality: 'SD',
    resolution: 'Offline',
    scene: 'backyard',
    hasPtz: true,
    hasAudio: true,
    hasProfileG: true,
    panOffset: 0,
    tiltOffset: 0,
    zoomFactor: 1,
    activePresetId: null,
    presets: [
      { id: 'p1', name: 'Patio', hotkey: 1, pan: 0, tilt: 0, zoom: 1 },
      { id: 'p2', name: 'Fence', hotkey: 2, pan: -3, tilt: 0, zoom: 1.2 }
    ],
    imaging: { ir: 'auto', brightness: 50, contrast: 50, saturation: 48, sharpness: 55 }
  }
];

export const MOCK_DISCOVERED: DiscoveredDevice[] = [
  { id: 'disc-1', name: 'Side Alley', ip: '192.168.1.48', model: 'Reolink RLC-823A' },
  { id: 'disc-2', name: 'Nursery', ip: '192.168.1.51', model: 'TP-Link Tapo C225' }
];

function todayLocalIso(): string {
  const d = new Date();
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

export const MOCK_SEGMENTS: RecordingSegment[] = [
  { startPct: 6, widthPct: 18, kind: 'continuous' },
  { startPct: 31, widthPct: 14, kind: 'motion' },
  { startPct: 52, widthPct: 32, kind: 'continuous' }
];

const PLAYBACK_SPEEDS = [0.5, 1, 2, 4] as const;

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
  theme = $state<ThemeMode>('dark');

  pipOpen = $state<boolean>(false);
  trayHidden = $state<boolean>(false);
  fullscreen = $state<boolean>(false);
  talkActive = $state<boolean>(false);
  talkMode = $state<'off' | 'ptt' | 'toggle'>('off');
  talkCameraId = $state<string | null>(null);
  talkLevel = $state<number>(0);
  talkError = $state<string | null>(null);
  micDeviceId = $state<string>('');
  micDevices = $state<AudioInputDevice[]>([]);
  snapshotDir = $state<string>('');
  recordingDir = $state<string>('');
  filenameTemplate = $state<string>('{camera}_{YYYY-MM-DD}_{HH-mm-ss}');
  closeToTray = $state<boolean>(false);
  autoUpdate = $state<boolean>(false);
  keybindings = $state<Keybindings>({ ...DEFAULT_KEYBINDINGS });
  appVersion = $state<string>('0.1.0');
  updateCheck = $state<UpdateCheckDto | null>(null);
  updateChecking = $state<boolean>(false);
  updateInstalling = $state<boolean>(false);
  audioByCamera = $state<Record<string, { muted: boolean; volume: number }>>({});
  recordingByCamera = $state<Record<string, RecordingTickEvent>>({});
  mockRecording = $state<boolean>(false);
  mockRecordingSeconds = $state<number>(0);

  ptzSpeed = $state<number>(60);
  ptzBusy = $state<boolean>(false);
  ptzError = $state<string | null>(null);
  patrolStateByCamera = $state<Record<string, PtzTourStateEvent>>({});

  deviceInfoByCamera = $state<Record<string, DeviceInformationDto>>({});
  imagingBusy = $state<boolean>(false);
  imagingError = $state<string | null>(null);
  clockSyncFeedback = $state<string | null>(null);
  rebootFeedback = $state<string | null>(null);
  rebootConfirming = $state<boolean>(false);

  snapshotToastVisible = $state<boolean>(false);
  snapshotFilename = $state<string>('');
  lastSnapshotPath = $state<string>('');
  snapshotCopied = $state<boolean>(false);
  captureError = $state<string | null>(null);

  addCameraOpen = $state<boolean>(false);
  settingsOpen = $state<boolean>(false);

  playbackPlaying = $state<boolean>(true);
  playbackDate = $state<string>(todayLocalIso());
  playbackPct = $state<number>(62);
  playbackSpeedIndex = $state<number>(1);
  playbackSegments = $state<RecordingSegment[]>(this.runningInTauri ? [] : MOCK_SEGMENTS);
  playbackLoading = $state<boolean>(false);
  playbackError = $state<string | null>(null);
  playbackSession = $state<ReplaySessionDto | null>(null);
  playbackCameraId = $state<string | null>(null);
  playbackToken = $state<string | null>(null);
  playbackScrubbing = $state<boolean>(false);

  private recInterval: ReturnType<typeof setInterval> | null = null;
  private toastTimeout: ReturnType<typeof setTimeout> | null = null;
  private ptzKeepaliveTimer: ReturnType<typeof setInterval> | null = null;
  private movingCameraId: string | null = null;
  private mockPatrolTimers = new Map<string, ReturnType<typeof setInterval>>();
  private imagingDebounceTimers = new Map<string, ReturnType<typeof setTimeout>>();
  private imagingPendingPatches = new Map<string, ImagingPatchDto>();
  private clockFeedbackTimer: ReturnType<typeof setTimeout> | null = null;
  private rebootFeedbackTimer: ReturnType<typeof setTimeout> | null = null;
  private volumePersistTimers = new Map<string, ReturnType<typeof setTimeout>>();
  private micCapture = new MicCapture();
  private talkStartNonce = 0;

  get muted(): boolean {
    const id = this.activeCamera?.id;
    return id ? (this.audioByCamera[id]?.muted ?? false) : false;
  }

  get volume(): number {
    const id = this.activeCamera?.id;
    return id ? (this.audioByCamera[id]?.volume ?? 78) : 78;
  }

  isCameraMuted(cameraId: string): boolean {
    return this.audioByCamera[cameraId]?.muted ?? false;
  }

  getCameraVolume(cameraId: string): number {
    return this.audioByCamera[cameraId]?.volume ?? 78;
  }

  isCameraRecording(cameraId: string): boolean {
    if (!this.runningInTauri) {
      return this.mockRecording && cameraId === this.activeCamera?.id;
    }
    return this.recordingByCamera[cameraId]?.active ?? false;
  }

  getCameraRecordingSeconds(cameraId: string): number {
    if (!this.runningInTauri) {
      return this.mockRecordingSeconds;
    }
    return this.recordingByCamera[cameraId]?.elapsedSecs ?? 0;
  }

  get recording(): boolean {
    if (!this.runningInTauri) return this.mockRecording;
    const activeId = this.activeCamera?.id;
    if (activeId && this.recordingByCamera[activeId]?.active) return true;
    return Object.values(this.recordingByCamera).some((r) => r.active);
  }

  get recordingSeconds(): number {
    if (!this.runningInTauri) return this.mockRecordingSeconds;
    const activeId = this.activeCamera?.id;
    if (activeId && this.recordingByCamera[activeId]?.active) {
      return this.recordingByCamera[activeId].elapsedSecs;
    }
    const anyActive = Object.values(this.recordingByCamera).find((r) => r.active);
    return anyActive?.elapsedSecs ?? 0;
  }

  get activeCamera(): Camera | null {
    return this.cameras.find((c) => c.id === this.activeCameraId) ?? this.cameras[0] ?? null;
  }

  get patrolActive(): boolean {
    const cam = this.activeCamera;
    if (!cam) return false;
    return this.patrolStateByCamera[cam.id]?.active ?? false;
  }

  get playbackSpeed(): number {
    return PLAYBACK_SPEEDS[this.playbackSpeedIndex];
  }

  get playbackTimecode(): string {
    const totalSeconds = Math.round((this.playbackPct / 100) * 86_400);
    const clamped = Math.max(0, Math.min(86_399, totalSeconds));
    const hh = String(Math.floor(clamped / 3600)).padStart(2, '0');
    const mm = String(Math.floor((clamped % 3600) / 60)).padStart(2, '0');
    const ss = String(clamped % 60).padStart(2, '0');
    return `${hh}:${mm}:${ss}`;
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
    const unlistenTour = await onPtzTourState((ev) => this.applyTourStateEvent(ev));
    const unlistenRec = await onRecordingTick((ev) => {
      this.recordingByCamera = { ...this.recordingByCamera, [ev.cameraId]: ev };
      if (!ev.active && ev.filePath) {
        this.captureError = null;
      }
    });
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
      }
    });

    const colorSchemeQuery = window.matchMedia('(prefers-color-scheme: light)');
    const onSystemThemeChange = () => {
      if (this.theme === 'system') {
        this.applyThemeDom('system');
        void windowSetTheme('system').catch(() => {});
      }
    };
    colorSchemeQuery.addEventListener('change', onSystemThemeChange);

    const hevc = await probeHevcSupport();
    this.hevcSupported = hevc.supported;
    await setHostHevcSupport(hevc.supported).catch(() => {});

    await this.loadAppSettings();
    await this.refreshCameras();
    void this.refreshMicDevices();
    void windowGetAppVersion()
      .then((v) => {
        this.appVersion = v;
      })
      .catch(() => {});
    if (this.autoUpdate) {
      void this.checkForUpdates(true);
    }

    return () => {
      this.stopTalk();
      this.stopPlaybackSession();
      colorSchemeQuery.removeEventListener('change', onSystemThemeChange);
      unlistenStatus();
      unlistenHevc();
      unlistenTour();
      unlistenRec();
      unlistenTrayAction();
      unlistenTrayVis();
    };
  }

  async loadAppSettings(): Promise<void> {
    if (!this.runningInTauri) return;
    try {
      const settings = await ipcGetSettings();
      const nextAudio: Record<string, { muted: boolean; volume: number }> = {};
      for (const s of settings) {
        if (s.key === 'theme' && (s.value === 'dark' || s.value === 'light' || s.value === 'system')) {
          this.applyThemeDom(s.value);
          this.theme = s.value;
        } else if (s.key === 'mic_device_id') {
          this.micDeviceId = s.value;
        } else if (s.key === 'snapshot_dir') {
          this.snapshotDir = s.value;
        } else if (s.key === 'recording_dir') {
          this.recordingDir = s.value;
        } else if (s.key === 'filename_template') {
          this.filenameTemplate = s.value.trim() || '{camera}_{YYYY-MM-DD}_{HH-mm-ss}';
        } else if (s.key === 'close_to_tray') {
          this.closeToTray = s.value.trim().toLowerCase() === 'true';
        } else if (s.key === 'auto_update') {
          this.autoUpdate = s.value.trim().toLowerCase() === 'true';
        } else if (s.key === 'keybindings_json') {
          try {
            this.keybindings = normalizeKeybindings(JSON.parse(s.value));
          } catch {
            this.keybindings = { ...DEFAULT_KEYBINDINGS };
          }
        } else if (s.key.startsWith('camera_audio:')) {
          const camId = s.key.slice('camera_audio:'.length);
          try {
            const parsed = JSON.parse(s.value) as { muted?: boolean; volume?: number };
            nextAudio[camId] = {
              muted: Boolean(parsed.muted),
              volume:
                typeof parsed.volume === 'number'
                  ? Math.max(0, Math.min(100, Math.round(parsed.volume)))
                  : 78
            };
          } catch {
            // ignore malformed setting
          }
        }
      }
      this.audioByCamera = nextAudio;
    } catch {
      // ignore startup settings load error
    }
  }

  async refreshMicDevices(): Promise<void> {
    try {
      this.micDevices = await listAudioInputs();
      if (this.micDeviceId && !this.micDevices.some((d) => d.deviceId === this.micDeviceId)) {
        this.micDeviceId = '';
      }
    } catch {
      this.micDevices = [];
    }
  }

  setMicDeviceId(deviceId: string) {
    this.micDeviceId = deviceId;
    if (this.runningInTauri) {
      void ipcSetSetting('mic_device_id', deviceId).catch(() => {});
    }
  }

  setSnapshotDir(dir: string) {
    this.snapshotDir = dir.trim();
    if (this.runningInTauri) {
      void ipcSetSetting('snapshot_dir', this.snapshotDir).catch(() => {});
    }
  }

  setRecordingDir(dir: string) {
    this.recordingDir = dir.trim();
    if (this.runningInTauri) {
      void ipcSetSetting('recording_dir', this.recordingDir).catch(() => {});
    }
  }

  setFilenameTemplate(template: string) {
    const trimmed = template.trim() || '{camera}_{YYYY-MM-DD}_{HH-mm-ss}';
    this.filenameTemplate = trimmed;
    if (this.runningInTauri) {
      void ipcSetSetting('filename_template', trimmed).catch(() => {});
    }
  }

  setCloseToTray(enabled: boolean) {
    this.closeToTray = enabled;
    if (this.runningInTauri) {
      void ipcSetSetting('close_to_tray', enabled ? 'true' : 'false').catch(() => {});
    }
  }

  setAutoUpdate(enabled: boolean) {
    this.autoUpdate = enabled;
    if (this.runningInTauri) {
      void ipcSetSetting('auto_update', enabled ? 'true' : 'false').catch(() => {});
    }
  }

  setKeybinding(action: ShortcutAction, binding: string) {
    const next = { ...this.keybindings, [action]: binding };
    this.keybindings = next;
    if (this.runningInTauri) {
      void ipcSetSetting('keybindings_json', JSON.stringify(next)).catch(() => {});
    }
  }

  resetKeybindings() {
    this.keybindings = { ...DEFAULT_KEYBINDINGS };
    if (this.runningInTauri) {
      void ipcSetSetting('keybindings_json', JSON.stringify(this.keybindings)).catch(() => {});
    }
  }

  async checkForUpdates(silent = false): Promise<void> {
    if (this.updateChecking) return;
    if (!this.runningInTauri) {
      if (!silent) {
        this.updateCheck = {
          status: 'unconfigured',
          currentVersion: this.appVersion,
          availableVersion: null,
          notes: null,
          message: 'Desktop build required'
        };
      }
      return;
    }

    this.updateChecking = true;
    try {
      const res = await updaterCheck();
      if (!silent || res.status === 'available') {
        this.updateCheck = res;
      }
    } catch (err) {
      if (!silent) {
        this.updateCheck = {
          status: 'offline',
          currentVersion: this.appVersion,
          availableVersion: null,
          notes: null,
          message: err instanceof Error ? err.message : String(err)
        };
      }
    } finally {
      this.updateChecking = false;
    }
  }

  async installUpdate(): Promise<void> {
    if (!this.runningInTauri || this.updateInstalling) return;
    this.updateInstalling = true;
    try {
      await updaterInstall();
    } catch (err) {
      this.updateCheck = {
        status: 'error',
        currentVersion: this.appVersion,
        availableVersion: this.updateCheck?.availableVersion ?? null,
        notes: this.updateCheck?.notes ?? null,
        message: err instanceof Error ? err.message : String(err)
      };
    } finally {
      this.updateInstalling = false;
    }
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

  private applyTourStateEvent(ev: PtzTourStateEvent) {
    this.patrolStateByCamera = {
      ...this.patrolStateByCamera,
      [ev.cameraId]: ev
    };
    const cam = this.cameras.find((c) => c.id === ev.cameraId);
    if (cam && ev.active && ev.currentPresetId) {
      cam.activePresetId = ev.currentPresetId;
    }
  }

  private mapPresetDto(dto: PtzPresetDto) {
    return {
      id: dto.id,
      onvifToken: dto.onvifToken,
      name: dto.name,
      hotkey: dto.hotkey,
      pan: 0,
      tilt: 0,
      zoom: 1
    };
  }

  async loadPtzData(cameraId: string, syncRemote = false): Promise<void> {
    if (!this.runningInTauri || !cameraId) return;
    const cam = this.cameras.find((c) => c.id === cameraId);
    if (!cam) return;
    try {
      const [presets, tours] = await Promise.all([
        ptzListPresets(cameraId, syncRemote),
        ptzListTours(cameraId)
      ]);
      const target = this.cameras.find((c) => c.id === cameraId);
      if (!target) return;
      target.presets = presets.map((p) => this.mapPresetDto(p));
      target.tours = tours;
      this.ptzError = null;
    } catch (err) {
      this.ptzError = err instanceof Error ? err.message : String(err);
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
    if (this.talkActive && this.talkCameraId === id) {
      this.stopTalk();
    }
    this.clearImagingDebounce(id);
    this.clearMockPatrol(id);
    if (this.movingCameraId === id) {
      this.clearPtzKeepalive();
      this.movingCameraId = null;
    }
    if (this.runningInTauri) {
      await ipcDeleteCamera(id);
    }
    this.cameras = this.cameras.filter((c) => c.id !== id);
    if (this.activeCameraId === id) {
      this.activeCameraId = this.cameras[0]?.id ?? '';
    }
    const dropKey = <T>(record: Record<string, T>): Record<string, T> => {
      if (!(id in record)) return record;
      const next = { ...record };
      delete next[id];
      return next;
    };
    this.hevcAlerts = dropKey(this.hevcAlerts);
    this.qualityOverrides = dropKey(this.qualityOverrides);
    this.deviceInfoByCamera = dropKey(this.deviceInfoByCamera);
    this.patrolStateByCamera = dropKey(this.patrolStateByCamera);
    this.audioByCamera = dropKey(this.audioByCamera);
    this.recordingByCamera = dropKey(this.recordingByCamera);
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
    if (this.movingCameraId && this.movingCameraId !== id) {
      this.stopPtz();
    }
    this.activeCameraId = id;
    this.rebootConfirming = false;
    this.clockSyncFeedback = null;
    this.rebootFeedback = null;
    this.imagingError = null;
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
      this.pipOpen = next;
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

  async startTalk(mode: 'ptt' | 'toggle'): Promise<void> {
    const cam = this.activeCamera;
    if (!cam || this.mode !== 'live') return;
    if (this.talkActive && this.talkCameraId === cam.id) {
      this.talkMode = mode;
      return;
    }

    this.stopTalk();
    const nonce = ++this.talkStartNonce;
    this.talkError = null;
    this.talkActive = true;
    this.talkMode = mode;
    this.talkCameraId = cam.id;
    this.talkLevel = 0;

    if (!this.runningInTauri) {
      return;
    }

    try {
      const session = await talkbackStart(cam.id);
      if (nonce !== this.talkStartNonce || !this.talkActive) {
        await talkbackStop(cam.id).catch(() => {});
        return;
      }

      await this.micCapture.start(
        this.micDeviceId || null,
        session.sampleRate || 8000,
        (pcmChunk) => {
          if (nonce !== this.talkStartNonce || !this.talkActive) return;
          void talkbackSendAudio(cam.id, pcmChunk).catch((err) => {
            if (nonce === this.talkStartNonce && this.talkActive) {
              this.talkError = err instanceof Error ? err.message : String(err);
              this.stopTalk();
            }
          });
        },
        (level) => {
          if (nonce === this.talkStartNonce && this.talkActive) {
            this.talkLevel = level;
          }
        }
      );

      if (nonce !== this.talkStartNonce || !this.talkActive) {
        this.micCapture.stop();
        await talkbackStop(cam.id).catch(() => {});
      }
    } catch (err) {
      if (nonce === this.talkStartNonce) {
        this.talkError = err instanceof Error ? err.message : String(err);
        this.stopTalk();
      }
    }
  }

  stopTalk() {
    this.talkStartNonce += 1;
    const prevCamId = this.talkCameraId;
    this.talkActive = false;
    this.talkMode = 'off';
    this.talkCameraId = null;
    this.talkLevel = 0;
    this.micCapture.stop();
    if (this.runningInTauri && prevCamId) {
      void talkbackStop(prevCamId).catch(() => {});
    }
  }

  toggleTalk() {
    if (this.talkActive) {
      this.stopTalk();
    } else {
      void this.startTalk('toggle');
    }
  }

  setTalk(active: boolean) {
    if (active) {
      void this.startTalk('ptt');
    } else {
      this.stopTalk();
    }
  }

  private persistCameraAudio(cameraId: string, state: { muted: boolean; volume: number }) {
    if (!this.runningInTauri) return;
    const existing = this.volumePersistTimers.get(cameraId);
    if (existing) clearTimeout(existing);
    const timer = setTimeout(() => {
      this.volumePersistTimers.delete(cameraId);
      void ipcSetSetting(`camera_audio:${cameraId}`, JSON.stringify(state)).catch(() => {});
    }, 180);
    this.volumePersistTimers.set(cameraId, timer);
  }

  toggleMute(cameraId?: string) {
    const camId = cameraId ?? this.activeCamera?.id;
    if (!camId) return;
    const prev = this.audioByCamera[camId] ?? { muted: false, volume: 78 };
    const next = { ...prev, muted: !prev.muted };
    this.audioByCamera = { ...this.audioByCamera, [camId]: next };
    this.persistCameraAudio(camId, next);
  }

  muteAll() {
    const nextMap = { ...this.audioByCamera };
    for (const cam of this.cameras) {
      const prev = nextMap[cam.id] ?? { muted: false, volume: 78 };
      if (!prev.muted) {
        const next = { ...prev, muted: true };
        nextMap[cam.id] = next;
        this.persistCameraAudio(cam.id, next);
      }
    }
    this.audioByCamera = nextMap;
  }

  setCameraVolume(cameraId: string, volume: number) {
    const clamped = Math.max(0, Math.min(100, Math.round(volume)));
    const prev = this.audioByCamera[cameraId] ?? { muted: false, volume: 78 };
    const next = {
      muted: clamped === 0 ? true : prev.muted && prev.volume === 0 ? false : prev.muted,
      volume: clamped
    };
    this.audioByCamera = { ...this.audioByCamera, [cameraId]: next };
    this.persistCameraAudio(cameraId, next);
  }

  toggleRecord() {
    const cam = this.activeCamera;
    if (!cam) return;

    if (!this.runningInTauri) {
      this.mockRecording = !this.mockRecording;
      if (this.mockRecording) {
        this.mockRecordingSeconds = 0;
        this.recInterval = setInterval(() => {
          this.mockRecordingSeconds += 1;
        }, 1000);
      } else if (this.recInterval) {
        clearInterval(this.recInterval);
        this.recInterval = null;
      }
      return;
    }

    this.captureError = null;
    const isRec = this.recordingByCamera[cam.id]?.active ?? false;
    if (isRec) {
      void recordingStop(cam.id)
        .then((ev) => {
          this.recordingByCamera = { ...this.recordingByCamera, [cam.id]: ev };
        })
        .catch((err) => {
          this.captureError = err instanceof Error ? err.message : String(err);
        });
    } else {
      void recordingStart(cam.id)
        .then((ev) => {
          this.recordingByCamera = { ...this.recordingByCamera, [cam.id]: ev };
        })
        .catch((err) => {
          this.captureError = err instanceof Error ? err.message : String(err);
        });
    }
  }

  private captureVideoFrameDataUrl(cameraId: string, replayMode: boolean): string | null {
    const selector = replayMode
      ? 'video[data-replay-video="true"]'
      : `video[data-camera-id="${CSS.escape(cameraId)}"]`;
    const videoEl = document.querySelector(selector) as HTMLVideoElement | null;
    if (!videoEl || videoEl.videoWidth === 0 || videoEl.videoHeight === 0) {
      return null;
    }
    const canvas = document.createElement('canvas');
    canvas.width = videoEl.videoWidth;
    canvas.height = videoEl.videoHeight;
    const ctx = canvas.getContext('2d');
    if (!ctx) return null;
    ctx.drawImage(videoEl, 0, 0, canvas.width, canvas.height);
    return canvas.toDataURL('image/png');
  }

  private showSnapshotToast(filename: string, filePath: string) {
    this.snapshotFilename = filename;
    this.lastSnapshotPath = filePath;
    this.snapshotCopied = false;
    this.snapshotToastVisible = true;
    if (this.toastTimeout) clearTimeout(this.toastTimeout);
    this.toastTimeout = setTimeout(() => {
      this.snapshotToastVisible = false;
    }, 3600);
  }

  async captureSnapshot(preferFallback = false): Promise<void> {
    const cam = this.activeCamera;
    if (!cam) return;

    if (!this.runningInTauri) {
      const camSlug = cam.name.toLowerCase().replace(/\s+/g, '_');
      const now = new Date();
      const pad = (n: number) => String(n).padStart(2, '0');
      this.showSnapshotToast(
        `${camSlug}_${pad(now.getHours())}-${pad(now.getMinutes())}-${pad(now.getSeconds())}.png`,
        ''
      );
      return;
    }

    this.captureError = null;
    const isReplay = this.mode === 'playback' || preferFallback;
    const fallbackDataUrl = this.captureVideoFrameDataUrl(cam.id, this.mode === 'playback');
    try {
      const res = await ipcCaptureSnapshot(cam.id, fallbackDataUrl, isReplay);
      this.showSnapshotToast(res.filename, res.filePath);
    } catch (err) {
      this.captureError = err instanceof Error ? err.message : String(err);
    }
  }

  async copyLastSnapshot(): Promise<void> {
    if (!this.runningInTauri || !this.lastSnapshotPath) {
      this.dismissSnapshotToast();
      return;
    }
    try {
      const data = await captureReadSnapshot(this.lastSnapshotPath);
      const bin = atob(data.base64);
      const bytes = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i += 1) {
        bytes[i] = bin.charCodeAt(i);
      }
      let pngBlob = new Blob([bytes], { type: data.mimeType });
      if (data.mimeType !== 'image/png') {
        const bitmap = await createImageBitmap(pngBlob);
        const canvas = document.createElement('canvas');
        canvas.width = bitmap.width;
        canvas.height = bitmap.height;
        const ctx = canvas.getContext('2d');
        if (ctx) {
          ctx.drawImage(bitmap, 0, 0);
          const converted = await new Promise<Blob | null>((resolve) =>
            canvas.toBlob(resolve, 'image/png')
          );
          if (converted) pngBlob = converted;
        }
        bitmap.close();
      }
      await navigator.clipboard.write([new ClipboardItem({ 'image/png': pngBlob })]);
      this.snapshotCopied = true;
      setTimeout(() => {
        this.snapshotCopied = false;
      }, 1500);
    } catch (err) {
      this.captureError = err instanceof Error ? err.message : String(err);
    }
  }

  async openLastSnapshotFolder(): Promise<void> {
    if (!this.runningInTauri || !this.lastSnapshotPath) {
      this.dismissSnapshotToast();
      return;
    }
    try {
      await captureOpenFolder(this.lastSnapshotPath);
      this.dismissSnapshotToast();
    } catch (err) {
      this.captureError = err instanceof Error ? err.message : String(err);
    }
  }

  dismissSnapshotToast() {
    this.snapshotToastVisible = false;
  }

  toggleQuality(cameraId?: string) {
    const cam = cameraId
      ? this.cameras.find((c) => c.id === cameraId) ?? null
      : this.activeCamera;
    if (!cam) return;
    const nextQuality: StreamQuality = cam.quality === 'HD' ? 'SD' : 'HD';
    this.qualityOverrides = {
      ...this.qualityOverrides,
      [cam.id]: nextQuality
    };

    if (this.runningInTauri && cam.preferredProfileToken && cam.substreamProfileToken) {
      const nextToken =
        nextQuality === 'SD' ? cam.substreamProfileToken : cam.preferredProfileToken;
      void this.switchCameraProfile(cam.id, nextToken);
      return;
    }
    cam.quality = nextQuality;
    cam.resolution =
      cam.status === 'offline' || cam.status === 'auth_error'
        ? 'Offline'
        : nextQuality === 'HD'
          ? '1080p'
          : '480p';
  }

  private clearMockPatrol(cameraId: string) {
    const timer = this.mockPatrolTimers.get(cameraId);
    if (timer) {
      clearInterval(timer);
      this.mockPatrolTimers.delete(cameraId);
    }
    if (this.patrolStateByCamera[cameraId]?.active) {
      this.applyTourStateEvent({
        cameraId,
        tourId: null,
        active: false,
        currentPresetId: null
      });
    }
  }

  private clearPtzKeepalive() {
    if (this.ptzKeepaliveTimer) {
      clearInterval(this.ptzKeepaliveTimer);
      this.ptzKeepaliveTimer = null;
    }
  }

  startPtzMove(pan: number, tilt: number, zoom = 0) {
    const cam = this.activeCamera;
    if (!cam) return;
    if (pan === 0 && tilt === 0 && zoom === 0) {
      this.stopPtz();
      return;
    }

    if (this.movingCameraId && this.movingCameraId !== cam.id) {
      this.stopPtz();
    }
    this.clearPtzKeepalive();
    this.ptzError = null;

    if (!this.runningInTauri) {
      this.clearMockPatrol(cam.id);
      this.movingCameraId = cam.id;
      const applyMockStep = () => {
        const step = Math.max(0.5, (this.ptzSpeed / 100) * 2.5);
        cam.panOffset = Math.max(-8, Math.min(8, +(cam.panOffset - pan * step).toFixed(2)));
        cam.tiltOffset = Math.max(-6, Math.min(6, +(cam.tiltOffset + tilt * step).toFixed(2)));
        if (zoom !== 0) {
          cam.zoomFactor = Math.max(1, Math.min(4, +(cam.zoomFactor + zoom * 0.2).toFixed(2)));
        }
      };
      applyMockStep();
      this.ptzKeepaliveTimer = setInterval(applyMockStep, 160);
      return;
    }

    if (this.patrolStateByCamera[cam.id]?.active) {
      this.applyTourStateEvent({
        cameraId: cam.id,
        tourId: null,
        active: false,
        currentPresetId: null
      });
    }

    const scale = Math.max(0.1, Math.min(1, this.ptzSpeed / 100));
    const vx = +(pan * scale).toFixed(3);
    const vy = +(tilt * scale).toFixed(3);
    const vz = +(zoom * scale).toFixed(3);
    const camId = cam.id;
    this.movingCameraId = camId;

    const sendMove = () => {
      void ptzMove(camId, vx, vy, vz).catch((err) => {
        this.ptzError = err instanceof Error ? err.message : String(err);
      });
    };
    sendMove();
    // Renew before the mandatory 2.5s Rust dead-man timeout
    this.ptzKeepaliveTimer = setInterval(sendMove, 1200);
  }

  stopPtz() {
    this.clearPtzKeepalive();
    const targetId = this.movingCameraId ?? this.activeCamera?.id ?? null;
    this.movingCameraId = null;
    if (!targetId) return;
    if (!this.runningInTauri) return;

    const cam = this.cameras.find((c) => c.id === targetId);
    if (!cam?.hasPtz && !cam?.xaddr) return;
    void ptzStop(targetId).catch(() => {});
  }

  async gotoPreset(hotkeyOrId: number | string): Promise<void> {
    const cam = this.activeCamera;
    if (!cam) return;
    const preset =
      typeof hotkeyOrId === 'number'
        ? cam.presets.find((p) => p.hotkey === hotkeyOrId)
        : cam.presets.find((p) => p.id === hotkeyOrId);
    if (!preset) return;

    if (!this.runningInTauri) {
      this.clearMockPatrol(cam.id);
      cam.activePresetId = preset.id;
      cam.panOffset = preset.pan;
      cam.tiltOffset = preset.tilt;
      cam.zoomFactor = preset.zoom;
      return;
    }

    this.ptzError = null;
    const speed = Math.max(0.1, Math.min(1, this.ptzSpeed / 100));
    try {
      await ptzGotoPreset(cam.id, preset.id, speed);
      cam.activePresetId = preset.id;
    } catch (err) {
      this.ptzError = err instanceof Error ? err.message : String(err);
    }
  }

  async savePreset(name: string, hotkey: number | null): Promise<void> {
    const cam = this.activeCamera;
    if (!cam) return;
    const trimmed = name.trim();
    if (!trimmed) return;

    if (!this.runningInTauri) {
      if (hotkey !== null) {
        for (const p of cam.presets) {
          if (p.hotkey === hotkey) p.hotkey = null;
        }
      }
      const id = `p-${Date.now()}`;
      cam.presets.push({
        id,
        name: trimmed,
        hotkey,
        pan: cam.panOffset,
        tilt: cam.tiltOffset,
        zoom: cam.zoomFactor
      });
      cam.activePresetId = id;
      return;
    }

    this.ptzBusy = true;
    this.ptzError = null;
    try {
      const saved = await ptzSavePreset({
        cameraId: cam.id,
        name: trimmed,
        hotkey
      });
      await this.loadPtzData(cam.id, false);
      cam.activePresetId = saved.id;
    } catch (err) {
      this.ptzError = err instanceof Error ? err.message : String(err);
      throw err;
    } finally {
      this.ptzBusy = false;
    }
  }

  async removePreset(presetId: string): Promise<void> {
    const cam = this.activeCamera;
    if (!cam) return;

    if (!this.runningInTauri) {
      cam.presets = cam.presets.filter((p) => p.id !== presetId);
      if (cam.activePresetId === presetId) cam.activePresetId = null;
      return;
    }

    this.ptzError = null;
    try {
      await ptzRemovePreset(cam.id, presetId);
      cam.presets = cam.presets.filter((p) => p.id !== presetId);
      if (cam.activePresetId === presetId) cam.activePresetId = null;
    } catch (err) {
      this.ptzError = err instanceof Error ? err.message : String(err);
    }
  }

  async syncPresets(): Promise<void> {
    const cam = this.activeCamera;
    if (!cam || !this.runningInTauri) return;
    this.ptzBusy = true;
    try {
      await this.loadPtzData(cam.id, true);
    } finally {
      this.ptzBusy = false;
    }
  }

  async saveTour(name: string, steps: PtzTourStepDto[], tourId?: string): Promise<PtzTourDto | null> {
    const cam = this.activeCamera;
    if (!cam || steps.length === 0) return null;
    const trimmed = name.trim() || 'Patrol';

    if (!this.runningInTauri) {
      const id = tourId ?? `tour-${Date.now()}`;
      const tour: PtzTourDto = { id, cameraId: cam.id, name: trimmed, steps };
      const list = cam.tours ?? [];
      const idx = list.findIndex((t) => t.id === id);
      if (idx >= 0) {
        list[idx] = tour;
      } else {
        list.push(tour);
      }
      cam.tours = [...list];
      return tour;
    }

    const saved = await ptzSaveTour({
      id: tourId,
      cameraId: cam.id,
      name: trimmed,
      steps
    });
    await this.loadPtzData(cam.id, false);
    return saved;
  }

  async deleteTour(tourId: string): Promise<void> {
    const cam = this.activeCamera;
    if (!cam) return;
    if (!this.runningInTauri) {
      this.clearMockPatrol(cam.id);
      cam.tours = (cam.tours ?? []).filter((t) => t.id !== tourId);
      return;
    }
    await ptzDeleteTour(cam.id, tourId);
    cam.tours = (cam.tours ?? []).filter((t) => t.id !== tourId);
  }

  async togglePatrol(tourId?: string): Promise<void> {
    const cam = this.activeCamera;
    if (!cam) return;
    const isActive = this.patrolStateByCamera[cam.id]?.active ?? false;

    if (isActive) {
      await this.stopPatrol(cam.id);
      return;
    }

    if (!this.runningInTauri) {
      const tour = tourId
        ? (cam.tours ?? []).find((t) => t.id === tourId)
        : (cam.tours ?? [])[0];
      const steps: PtzTourStepDto[] =
        tour && tour.steps.length > 0
          ? tour.steps
          : cam.presets.map((p) => ({ presetId: p.id, dwellSecs: 3, speed: 0.6 }));
      if (steps.length === 0) return;

      let stepIdx = 0;
      const runStep = () => {
        const step = steps[stepIdx % steps.length];
        const preset = cam.presets.find((p) => p.id === step.presetId);
        if (preset) {
          cam.activePresetId = preset.id;
          cam.panOffset = preset.pan;
          cam.tiltOffset = preset.tilt;
          cam.zoomFactor = preset.zoom;
        }
        this.applyTourStateEvent({
          cameraId: cam.id,
          tourId: tour?.id ?? 'default',
          active: true,
          currentPresetId: step.presetId
        });
        stepIdx += 1;
      };
      runStep();
      const dwellMs = Math.max(1500, (steps[0]?.dwellSecs ?? 3) * 1000);
      this.mockPatrolTimers.set(cam.id, setInterval(runStep, dwellMs));
      return;
    }

    this.ptzError = null;
    try {
      let targetTour = tourId
        ? (cam.tours ?? []).find((t) => t.id === tourId)
        : (cam.tours ?? [])[0];
      if (!targetTour) {
        if (cam.presets.length === 0) {
          this.ptzError = 'Save at least one preset to run Patrol';
          return;
        }
        targetTour =
          (await this.saveTour(
            'Patrol',
            cam.presets.map((p) => ({
              presetId: p.id,
              dwellSecs: 8,
              speed: Math.max(0.1, Math.min(1, this.ptzSpeed / 100))
            }))
          )) ?? undefined;
      }
      if (!targetTour) return;
      await ptzTourStart(cam.id, targetTour.id);
    } catch (err) {
      this.ptzError = err instanceof Error ? err.message : String(err);
    }
  }

  async stopPatrol(cameraId?: string): Promise<void> {
    const camId = cameraId ?? this.activeCamera?.id;
    if (!camId) return;
    if (!this.runningInTauri) {
      this.clearMockPatrol(camId);
      return;
    }
    await ptzTourStop(camId).catch(() => {});
  }

  private clearImagingDebounce(cameraId: string) {
    const timer = this.imagingDebounceTimers.get(cameraId);
    if (timer) {
      clearTimeout(timer);
      this.imagingDebounceTimers.delete(cameraId);
    }
    this.imagingPendingPatches.delete(cameraId);
  }

  async loadImagingAndDeviceInfo(cameraId: string): Promise<void> {
    if (!this.runningInTauri || !cameraId) return;
    const cam = this.cameras.find((c) => c.id === cameraId);
    if (!cam?.xaddr) return;
    this.imagingError = null;
    const [imgRes, devRes] = await Promise.allSettled([
      imagingGet(cameraId),
      deviceGetInfo(cameraId)
    ]);
    const target = this.cameras.find((c) => c.id === cameraId);
    if (!target) return;
    if (imgRes.status === 'fulfilled') {
      target.imaging = { ...imgRes.value.settings };
    }
    if (devRes.status === 'fulfilled') {
      this.deviceInfoByCamera = {
        ...this.deviceInfoByCamera,
        [cameraId]: devRes.value
      };
    }
  }

  setIrMode(ir: IrMode) {
    const cam = this.activeCamera;
    if (!cam) return;
    cam.imaging.ir = ir;
    if (!this.runningInTauri || !cam.xaddr) return;

    this.imagingError = null;
    const camId = cam.id;
    void imagingSet(camId, { ir }).catch((err) => {
      this.imagingError = err instanceof Error ? err.message : String(err);
    });
  }

  updateImaging<K extends keyof ImagingSettings>(key: K, value: ImagingSettings[K]) {
    const cam = this.activeCamera;
    if (!cam) return;
    cam.imaging[key] = value;
    if (!this.runningInTauri || !cam.xaddr) return;

    const camId = cam.id;
    const existingTimer = this.imagingDebounceTimers.get(camId);
    if (existingTimer) clearTimeout(existingTimer);

    const prevPatch = this.imagingPendingPatches.get(camId) ?? {};
    this.imagingPendingPatches.set(camId, { ...prevPatch, [key]: value });

    const timer = setTimeout(() => {
      this.imagingDebounceTimers.delete(camId);
      const patch = this.imagingPendingPatches.get(camId);
      this.imagingPendingPatches.delete(camId);
      if (!patch) return;
      this.imagingError = null;
      void imagingSet(camId, patch).catch((err) => {
        this.imagingError = err instanceof Error ? err.message : String(err);
      });
    }, 180);
    this.imagingDebounceTimers.set(camId, timer);
  }

  async resetImaging(): Promise<void> {
    const cam = this.activeCamera;
    if (!cam) return;
    this.clearImagingDebounce(cam.id);

    if (!this.runningInTauri || !cam.xaddr) {
      cam.imaging = {
        ir: 'auto',
        brightness: 50,
        contrast: 50,
        saturation: 50,
        sharpness: 50
      };
      return;
    }

    this.imagingBusy = true;
    this.imagingError = null;
    try {
      const defaults = await imagingReset(cam.id);
      cam.imaging = { ...defaults };
    } catch (err) {
      this.imagingError = err instanceof Error ? err.message : String(err);
    } finally {
      this.imagingBusy = false;
    }
  }

  async syncCameraClock(): Promise<void> {
    const cam = this.activeCamera;
    if (!cam) return;
    this.imagingError = null;
    if (this.runningInTauri) {
      if (!cam.xaddr) return;
      try {
        await deviceSyncTime(cam.id);
      } catch (err) {
        this.imagingError = err instanceof Error ? err.message : String(err);
        return;
      }
    }
    this.clockSyncFeedback = 'Synced';
    if (this.clockFeedbackTimer) clearTimeout(this.clockFeedbackTimer);
    this.clockFeedbackTimer = setTimeout(() => {
      this.clockSyncFeedback = null;
    }, 2500);
  }

  async rebootCamera(): Promise<void> {
    const cam = this.activeCamera;
    if (!cam) return;
    this.rebootConfirming = false;
    this.imagingError = null;
    if (this.runningInTauri) {
      if (!cam.xaddr) return;
      try {
        await deviceReboot(cam.id);
      } catch (err) {
        this.imagingError = err instanceof Error ? err.message : String(err);
        return;
      }
    }
    this.rebootFeedback = 'Rebooting';
    if (this.rebootFeedbackTimer) clearTimeout(this.rebootFeedbackTimer);
    this.rebootFeedbackTimer = setTimeout(() => {
      this.rebootFeedback = null;
    }, 4000);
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
    const id = `cam-${Date.now()}`;
    const newCam: Camera = {
      id,
      name: name.trim() || 'New Camera',
      ip: ip.trim() || '192.168.1.60',
      status: 'live',
      quality: 'HD',
      resolution: '1080p',
      scene: 'living',
      hasPtz: true,
      hasAudio: true,
      hasProfileG: true,
      panOffset: 0,
      tiltOffset: 0,
      zoomFactor: 1,
      activePresetId: 'p1',
      presets: [{ id: 'p1', name: 'Home', hotkey: 1, pan: 0, tilt: 0, zoom: 1 }],
      imaging: { ir: 'auto', brightness: 50, contrast: 50, saturation: 50, sharpness: 50 }
    };
    this.cameras.push(newCam);
    this.activeCameraId = id;
    this.addCameraOpen = false;
  }

  private applyThemeDom(mode: ThemeMode) {
    const resolved =
      mode === 'system'
        ? window.matchMedia('(prefers-color-scheme: light)').matches
          ? 'light'
          : 'dark'
        : mode;
    document.documentElement.setAttribute('data-theme', resolved);
  }

  setTheme(mode: ThemeMode) {
    this.theme = mode;
    this.applyThemeDom(mode);
    if (this.runningInTauri) {
      void windowSetTheme(mode).catch(() => {});
      void ipcSetSetting('theme', mode).catch(() => {});
    }
  }

  private pctToUtcIso(dateIso: string, pct: number): string {
    const [y, m, d] = dateIso.split('-').map(Number);
    const baseMs = Date.UTC(y || 2026, (m || 1) - 1, d || 1, 0, 0, 0);
    const offsetMs = Math.round((Math.max(0, Math.min(100, pct)) / 100) * 86_400_000);
    return new Date(baseMs + offsetMs).toISOString();
  }

  private isoToDatePct(dateIso: string, iso: string): number | null {
    const [y, m, d] = dateIso.split('-').map(Number);
    const baseMs = Date.UTC(y || 2026, (m || 1) - 1, d || 1, 0, 0, 0);
    const ts = Date.parse(iso);
    if (Number.isNaN(ts)) return null;
    const pct = ((ts - baseMs) / 86_400_000) * 100;
    return Math.max(0, Math.min(100, pct));
  }

  private pickSegmentForPct(pct: number): RecordingSegment | null {
    if (this.playbackSegments.length === 0) return null;
    const inside = this.playbackSegments.find(
      (s) => pct >= s.startPct && pct <= s.startPct + s.widthPct
    );
    if (inside) return inside;
    return (
      this.playbackSegments.find((s) => s.startPct >= pct) ??
      this.playbackSegments[this.playbackSegments.length - 1]
    );
  }

  stopPlaybackSession() {
    const camId = this.playbackCameraId;
    this.playbackSession = null;
    this.playbackCameraId = null;
    this.playbackToken = null;
    if (this.runningInTauri && camId) {
      void replayStop(camId).catch(() => {});
    }
  }

  async loadPlaybackSegments(dateIso?: string): Promise<void> {
    if (dateIso) {
      this.playbackDate = dateIso;
    }
    const cam = this.activeCamera;
    if (!cam) return;

    if (!this.runningInTauri) {
      this.playbackSegments = MOCK_SEGMENTS;
      this.playbackError = null;
      return;
    }

    this.stopPlaybackSession();
    this.playbackLoading = true;
    this.playbackError = null;
    try {
      const resp = await replayListSegments(cam.id, this.playbackDate);
      if (this.activeCamera?.id !== cam.id || this.mode !== 'playback') return;
      this.playbackSegments = resp.segments;
      if (resp.segments.length > 0) {
        const first = resp.segments[0];
        this.playbackPct = first.startPct;
        await this.startOrSeekPlayback(cam.id, first, first.startPct);
      }
    } catch (err) {
      this.playbackSegments = [];
      this.playbackError = err instanceof Error ? err.message : String(err);
    } finally {
      this.playbackLoading = false;
    }
  }

  private async startOrSeekPlayback(
    cameraId: string,
    segment: RecordingSegment,
    targetPct: number
  ): Promise<void> {
    if (!this.runningInTauri || !segment.recordingToken) return;
    const clampedPct = Math.max(
      segment.startPct,
      Math.min(segment.startPct + segment.widthPct, targetPct)
    );
    const startIso = this.pctToUtcIso(this.playbackDate, clampedPct);
    this.playbackError = null;

    try {
      if (
        this.playbackSession &&
        this.playbackCameraId === cameraId &&
        this.playbackToken === segment.recordingToken
      ) {
        await replaySeek(cameraId, startIso, this.playbackSpeed);
      } else {
        const session = await replayStart(
          cameraId,
          segment.recordingToken,
          startIso,
          this.playbackSpeed
        );
        if (this.activeCamera?.id !== cameraId || this.mode !== 'playback') {
          await replayStop(cameraId).catch(() => {});
          return;
        }
        this.playbackSession = session;
        this.playbackCameraId = cameraId;
        this.playbackToken = segment.recordingToken;
      }
      this.playbackPlaying = true;
    } catch (err) {
      this.playbackError = err instanceof Error ? err.message : String(err);
    }
  }

  updatePlaybackTimeFromStream(currentIso: string) {
    if (this.playbackScrubbing) return;
    const pct = this.isoToDatePct(this.playbackDate, currentIso);
    if (pct !== null) {
      this.playbackPct = pct;
    }
  }

  scrubTimeline(pct: number, commit = true) {
    const clamped = Math.max(0, Math.min(100, pct));
    this.playbackPct = clamped;
    if (!commit || !this.runningInTauri) return;
    const cam = this.activeCamera;
    if (!cam) return;
    const seg = this.pickSegmentForPct(clamped);
    if (seg) {
      void this.startOrSeekPlayback(cam.id, seg, clamped);
    }
  }

  stepPlaybackSeconds(deltaSeconds: number) {
    const deltaPct = (deltaSeconds / 86_400) * 100;
    this.scrubTimeline(this.playbackPct + deltaPct, true);
  }

  stepPlayback(deltaPct: number) {
    this.scrubTimeline(this.playbackPct + deltaPct, true);
  }

  cyclePlaybackSpeed() {
    this.playbackSpeedIndex = (this.playbackSpeedIndex + 1) % PLAYBACK_SPEEDS.length;
    if (this.runningInTauri && this.playbackSession && this.playbackCameraId) {
      void replaySetSpeed(this.playbackCameraId, this.playbackSpeed).catch((err) => {
        this.playbackError = err instanceof Error ? err.message : String(err);
      });
    }
  }

  togglePlaybackPlay() {
    this.playbackPlaying = !this.playbackPlaying;
    if (this.runningInTauri && this.playbackSession && this.playbackCameraId) {
      void replaySetPaused(this.playbackCameraId, !this.playbackPlaying).catch((err) => {
        this.playbackError = err instanceof Error ? err.message : String(err);
      });
    }
  }
}

export const app = new AppStore();

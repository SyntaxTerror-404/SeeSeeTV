import { isTauri } from '../ipc/client';
import {
  deleteCamera as ipcDeleteCamera,
  listCameras as ipcListCameras,
  saveCamera as ipcSaveCamera
} from '../ipc/cameras';
import {
  onCameraHevcUnsupported,
  onCameraStatus,
  setHostHevcSupport,
  streamSwitchProfile
} from '../ipc/stream';
import { probeHevcSupport } from '../media/hevcProbe';
import type {
  CameraRecordDto,
  CameraStatusEvent,
  HevcUnsupportedEvent,
  SaveCameraInput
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

export const MOCK_SEGMENTS: RecordingSegment[] = [
  { startPct: 6, widthPct: 18 },
  { startPct: 31, widthPct: 14 },
  { startPct: 52, widthPct: 32 }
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

  cameras = $state<Camera[]>(this.runningInTauri ? [] : INITIAL_CAMERAS);
  activeCameraId = $state<string>(this.runningInTauri ? '' : 'cam-living');
  hevcSupported = $state<boolean>(true);
  hevcAlerts = $state<Record<string, HevcUnsupportedEvent>>({});
  reconnectNonce = $state<Record<string, number>>({});

  // Launch state: cleanest live stage first (both drawers hidden)
  sidebarOpen = $state<boolean>(false);
  inspectorOpen = $state<boolean>(false);
  inspectorTab = $state<'ptz' | 'imaging'>('ptz');

  layout = $state<LayoutMode>('1x1');
  previousGridLayout = $state<LayoutMode | null>(null);
  mode = $state<StreamMode>('live');
  theme = $state<ThemeMode>('dark');

  pipOpen = $state<boolean>(false);
  fullscreen = $state<boolean>(false);
  talkActive = $state<boolean>(false);
  muted = $state<boolean>(false);
  volume = $state<number>(78);
  recording = $state<boolean>(false);
  recordingSeconds = $state<number>(0);

  ptzSpeed = $state<number>(60);
  patrolActive = $state<boolean>(false);

  snapshotToastVisible = $state<boolean>(false);
  snapshotFilename = $state<string>('');

  addCameraOpen = $state<boolean>(false);
  settingsOpen = $state<boolean>(false);

  playbackPlaying = $state<boolean>(true);
  playbackDate = $state<string>('2026-12-13');
  playbackPct = $state<number>(62);
  playbackSpeedIndex = $state<number>(1);

  private recInterval: ReturnType<typeof setInterval> | null = null;
  private toastTimeout: ReturnType<typeof setTimeout> | null = null;

  get activeCamera(): Camera | null {
    return this.cameras.find((c) => c.id === this.activeCameraId) ?? this.cameras[0] ?? null;
  }

  get playbackSpeed(): number {
    return PLAYBACK_SPEEDS[this.playbackSpeedIndex];
  }

  get playbackTimecode(): string {
    const totalMinutes = Math.round((this.playbackPct / 100) * 1440);
    const hh = String(Math.floor(totalMinutes / 60)).padStart(2, '0');
    const mm = String(totalMinutes % 60).padStart(2, '0');
    return `${hh}:${mm}:08`;
  }

  get visibleCameras(): Camera[] {
    if (this.layout === '1x1') {
      return this.activeCamera ? [this.activeCamera] : [];
    }
    if (this.layout === '1x2') return this.cameras.slice(0, 2);
    if (this.layout === '2x2') return this.cameras.slice(0, 4);
    if (this.layout === '3x3') return this.cameras.slice(0, 9);
    return this.cameras.slice(0, 4);
  }

  async init(): Promise<() => void> {
    if (!this.runningInTauri) {
      return () => {};
    }

    const unlistenStatus = await onCameraStatus((ev) => this.applyStatusEvent(ev));
    const unlistenHevc = await onCameraHevcUnsupported((ev) => {
      this.hevcAlerts = { ...this.hevcAlerts, [ev.cameraId]: ev };
    });

    const hevc = await probeHevcSupport();
    this.hevcSupported = hevc.supported;
    await setHostHevcSupport(hevc.supported).catch(() => {});

    await this.refreshCameras();

    return () => {
      unlistenStatus();
      unlistenHevc();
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
    return cam;
  }

  async deleteCamera(id: string): Promise<void> {
    if (this.runningInTauri) {
      await ipcDeleteCamera(id);
    }
    this.cameras = this.cameras.filter((c) => c.id !== id);
    if (this.activeCameraId === id) {
      this.activeCameraId = this.cameras[0]?.id ?? '';
    }
    if (this.hevcAlerts[id]) {
      const next = { ...this.hevcAlerts };
      delete next[id];
      this.hevcAlerts = next;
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
    this.activeCameraId = id;
  }

  toggleSidebar() {
    this.sidebarOpen = !this.sidebarOpen;
  }

  toggleInspector() {
    this.inspectorOpen = !this.inspectorOpen;
  }

  openInspectorTab(tab: 'ptz' | 'imaging') {
    this.inspectorTab = tab;
    this.inspectorOpen = true;
  }

  setLayout(next: LayoutMode) {
    this.layout = next;
    if (next !== '1x1') {
      this.previousGridLayout = null;
    }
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
  }

  exitFocusToGrid(): boolean {
    if (this.layout === '1x1' && this.previousGridLayout) {
      this.layout = this.previousGridLayout;
      this.previousGridLayout = null;
      return true;
    }
    return false;
  }

  setMode(next: StreamMode) {
    this.mode = next;
  }

  togglePip() {
    this.pipOpen = !this.pipOpen;
  }

  toggleFullscreen() {
    this.fullscreen = !this.fullscreen;
    if (this.fullscreen) {
      this.sidebarOpen = false;
      this.inspectorOpen = false;
    }
  }

  toggleTalk() {
    this.talkActive = !this.talkActive;
  }

  setTalk(active: boolean) {
    this.talkActive = active;
  }

  toggleMute() {
    this.muted = !this.muted;
  }

  toggleRecord() {
    this.recording = !this.recording;
    if (this.recording) {
      this.recordingSeconds = 0;
      this.recInterval = setInterval(() => {
        this.recordingSeconds += 1;
      }, 1000);
    } else if (this.recInterval) {
      clearInterval(this.recInterval);
      this.recInterval = null;
    }
  }

  captureSnapshot() {
    const cam = this.activeCamera;
    if (!cam) return;
    const camSlug = cam.name.toLowerCase().replace(/\s+/g, '_');
    const now = new Date();
    const pad = (n: number) => String(n).padStart(2, '0');
    this.snapshotFilename = `${camSlug}_${pad(now.getHours())}-${pad(now.getMinutes())}-${pad(now.getSeconds())}.png`;
    this.snapshotToastVisible = true;
    if (this.toastTimeout) clearTimeout(this.toastTimeout);
    this.toastTimeout = setTimeout(() => {
      this.snapshotToastVisible = false;
    }, 3200);
  }

  dismissSnapshotToast() {
    this.snapshotToastVisible = false;
  }

  toggleQuality() {
    const cam = this.activeCamera;
    if (!cam) return;
    if (this.runningInTauri && cam.preferredProfileToken && cam.substreamProfileToken) {
      const nextToken =
        cam.activeProfileToken === cam.substreamProfileToken
          ? cam.preferredProfileToken
          : cam.substreamProfileToken;
      void this.switchCameraProfile(cam.id, nextToken);
      return;
    }
    cam.quality = cam.quality === 'HD' ? 'SD' : 'HD';
    cam.resolution =
      cam.status === 'offline' ? 'Offline' : cam.quality === 'HD' ? '1080p' : '480p';
  }

  nudgePtz(dx: number, dy: number, dz = 0) {
    const cam = this.activeCamera;
    if (!cam) return;
    const step = Math.max(0.5, (this.ptzSpeed / 100) * 2.5);
    cam.panOffset = Math.max(-8, Math.min(8, +(cam.panOffset + dx * step).toFixed(2)));
    cam.tiltOffset = Math.max(-6, Math.min(6, +(cam.tiltOffset + dy * step).toFixed(2)));
    if (dz !== 0) {
      cam.zoomFactor = Math.max(1, Math.min(4, +(cam.zoomFactor + dz * 0.2).toFixed(2)));
    }
  }

  stopPtz() {
    // Hook for ONVIF PTZ Stop command + dead-man cancellation
  }

  gotoPreset(hotkeyOrId: number | string) {
    const cam = this.activeCamera;
    if (!cam) return;
    const preset =
      typeof hotkeyOrId === 'number'
        ? cam.presets.find((p) => p.hotkey === hotkeyOrId)
        : cam.presets.find((p) => p.id === hotkeyOrId);
    if (!preset) return;
    cam.activePresetId = preset.id;
    cam.panOffset = preset.pan;
    cam.tiltOffset = preset.tilt;
    cam.zoomFactor = preset.zoom;
  }

  togglePatrol() {
    this.patrolActive = !this.patrolActive;
  }

  setIrMode(ir: IrMode) {
    const cam = this.activeCamera;
    if (!cam) return;
    cam.imaging.ir = ir;
  }

  updateImaging<K extends keyof ImagingSettings>(key: K, value: ImagingSettings[K]) {
    const cam = this.activeCamera;
    if (!cam) return;
    cam.imaging[key] = value;
  }

  resetImaging() {
    const cam = this.activeCamera;
    if (!cam) return;
    cam.imaging = {
      ir: 'auto',
      brightness: 50,
      contrast: 50,
      saturation: 50,
      sharpness: 50
    };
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

  setTheme(mode: ThemeMode) {
    this.theme = mode;
    const resolved =
      mode === 'system'
        ? window.matchMedia('(prefers-color-scheme: light)').matches
          ? 'light'
          : 'dark'
        : mode;
    document.documentElement.setAttribute('data-theme', resolved);
  }

  scrubTimeline(pct: number) {
    this.playbackPct = Math.max(0, Math.min(100, pct));
  }

  stepPlayback(deltaPct: number) {
    this.scrubTimeline(this.playbackPct + deltaPct);
  }

  cyclePlaybackSpeed() {
    this.playbackSpeedIndex = (this.playbackSpeedIndex + 1) % PLAYBACK_SPEEDS.length;
  }

  togglePlaybackPlay() {
    this.playbackPlaying = !this.playbackPlaying;
  }
}

export const app = new AppStore();

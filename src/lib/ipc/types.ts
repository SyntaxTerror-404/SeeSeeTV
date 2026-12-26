export type TransportProtocol = 'tcp' | 'udp';

export type StreamState =
  | 'disconnected'
  | 'connecting'
  | 'streaming'
  | 'reconnecting'
  | 'auth_error';

export interface AppIpcError {
  code: string;
  message: string;
}

export interface CameraCapabilitiesDto {
  hasPtz: boolean;
  hasAudio: boolean;
  hasProfileG: boolean;
  mediaXaddr: string | null;
  ptzXaddr: string | null;
  imagingXaddr: string | null;
  replayXaddr: string | null;
  searchXaddr?: string | null;
  videoSourceToken?: string | null;
  isMedia2?: boolean;
}

export interface CameraProfileDto {
  token: string;
  name: string;
  codec: string;
  width: number;
  height: number;
  fps: number;
  rtspUri: string;
}

export interface CameraRecordDto {
  id: string;
  name: string;
  ip: string;
  onvifPort: number;
  xaddr: string | null;
  rtspUrl: string | null;
  username: string;
  transport: TransportProtocol;
  preferredProfileToken: string | null;
  substreamProfileToken: string | null;
  capabilities: CameraCapabilitiesDto;
  profiles: CameraProfileDto[];
  sortOrder: number;
  createdAt: string;
}

export interface SaveCameraInput {
  id?: string;
  name: string;
  ip: string;
  onvifPort?: number;
  xaddr?: string | null;
  rtspUrl?: string | null;
  username?: string;
  password?: string;
  transport?: TransportProtocol;
  preferredProfileToken?: string | null;
  substreamProfileToken?: string | null;
  capabilities?: CameraCapabilitiesDto;
  profiles?: CameraProfileDto[];
  sortOrder?: number;
}

export interface DiscoveredCameraDto {
  id: string;
  name: string;
  ip: string;
  port: number;
  xaddr: string;
  model: string;
  location: string | null;
}

export interface ProbeCameraInput {
  target: string;
  onvifPort?: number;
  username?: string;
  password?: string;
  transport?: TransportProtocol;
}

export interface ProbeCameraResult {
  ip: string;
  onvifPort: number;
  xaddr: string | null;
  rtspUrl: string | null;
  name: string;
  model: string;
  capabilities: CameraCapabilitiesDto;
  profiles: CameraProfileDto[];
  preferredProfileToken: string | null;
  substreamProfileToken: string | null;
}

export interface StreamStartResponse {
  cameraId: string;
  profileToken: string;
  sdpAnswer: string;
}

export interface CameraStatusEvent {
  cameraId: string;
  state: StreamState;
  profileToken: string | null;
  bitrateKbps: number;
  fps: number;
  codec: string | null;
  resolution: string | null;
  error: string | null;
}

export interface HevcUnsupportedEvent {
  cameraId: string;
  activeProfile: string;
  suggestedH264Profile: CameraProfileDto | null;
}

export interface AppSettingDto {
  key: string;
  value: string;
}

export interface PtzPresetDto {
  id: string;
  cameraId: string;
  onvifToken: string;
  name: string;
  hotkey: number | null;
  sortOrder: number;
}

export interface SavePtzPresetInput {
  id?: string;
  cameraId: string;
  onvifToken?: string;
  name: string;
  hotkey?: number | null;
  sortOrder?: number;
}

export interface PtzTourStepDto {
  presetId: string;
  dwellSecs: number;
  speed: number;
}

export interface PtzTourDto {
  id: string;
  cameraId: string;
  name: string;
  steps: PtzTourStepDto[];
}

export interface SavePtzTourInput {
  id?: string;
  cameraId: string;
  name: string;
  steps: PtzTourStepDto[];
}

export interface PtzTourStateEvent {
  cameraId: string;
  tourId: string | null;
  active: boolean;
  currentPresetId: string | null;
}

export type IrCutFilterMode = 'auto' | 'day' | 'night';

export interface ImagingSettingsDto {
  ir: IrCutFilterMode;
  brightness: number;
  contrast: number;
  saturation: number;
  sharpness: number;
}

export interface ImagingPatchDto {
  ir?: IrCutFilterMode;
  brightness?: number;
  contrast?: number;
  saturation?: number;
  sharpness?: number;
}

export interface ImagingStateDto {
  cameraId: string;
  settings: ImagingSettingsDto;
  defaults: ImagingSettingsDto;
}

export interface DeviceInformationDto {
  manufacturer: string;
  model: string;
  firmwareVersion: string;
  serialNumber: string;
  hardwareId: string;
}

export interface TalkbackSessionDto {
  cameraId: string;
  codec: string;
  sampleRate: number;
}

export interface SnapshotResultDto {
  filePath: string;
  filename: string;
  source: string;
  bytes: number;
}

export interface SnapshotBytesDto {
  base64: string;
  mimeType: string;
}

export interface RecordingTickEvent {
  cameraId: string;
  active: boolean;
  elapsedSecs: number;
  bytesWritten: number;
  filePath: string;
}

export type RecordingSegmentKind = 'continuous' | 'motion' | 'manual';

export interface RecordingSegmentDto {
  recordingToken: string;
  startIso: string;
  endIso: string;
  startPct: number;
  widthPct: number;
  kind: RecordingSegmentKind;
}

export interface ReplaySegmentsResponseDto {
  dateIso: string;
  dataFromIso: string | null;
  dataUntilIso: string | null;
  segments: RecordingSegmentDto[];
}

export interface ReplaySessionDto {
  sessionId: string;
  wsUrl: string;
  bearerToken: string;
}

export interface TrayActionEvent {
  action: 'mute_all' | 'snapshot_active' | 'toggle_pip';
}

export interface TrayVisibilityEvent {
  hidden: boolean;
}

export interface UpdateCheckDto {
  status: 'available' | 'up_to_date' | 'offline' | 'unconfigured' | 'error';
  currentVersion: string;
  availableVersion: string | null;
  notes: string | null;
  message: string | null;
}

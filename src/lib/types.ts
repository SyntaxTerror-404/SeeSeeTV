import type { CameraProfileDto, PtzTourDto, TransportProtocol } from './ipc/types';

export type CameraStatus =
  | 'live'
  | 'connecting'
  | 'reconnecting'
  | 'offline'
  | 'auth_error';

export type LayoutMode = '1x1' | '1x2' | '2x2' | '3x3' | 'focus';

export type StreamMode = 'live' | 'playback';

export type ThemeMode = 'dark' | 'light' | 'system';

export type IrMode = 'auto' | 'day' | 'night';

export type StreamQuality = 'HD' | 'SD';

export type SceneKind = 'living' | 'porch' | 'garage' | 'backyard';

export interface PtzPreset {
  id: string;
  onvifToken?: string;
  name: string;
  hotkey: number | null;
  pan: number;
  tilt: number;
  zoom: number;
}

export interface ImagingSettings {
  ir: IrMode;
  brightness: number;
  contrast: number;
  saturation: number;
  sharpness: number;
}

export interface Camera {
  id: string;
  name: string;
  ip: string;
  status: CameraStatus;
  quality: StreamQuality;
  resolution: string;
  scene: SceneKind;
  hasPtz: boolean;
  hasAudio: boolean;
  hasProfileG: boolean;
  panOffset: number;
  tiltOffset: number;
  zoomFactor: number;
  activePresetId: string | null;
  presets: PtzPreset[];
  tours?: PtzTourDto[];
  imaging: ImagingSettings;
  onvifPort?: number;
  xaddr?: string | null;
  rtspUrl?: string | null;
  username?: string;
  transport?: TransportProtocol;
  preferredProfileToken?: string | null;
  substreamProfileToken?: string | null;
  activeProfileToken?: string | null;
  profiles?: CameraProfileDto[];
  codec?: string | null;
  fps?: number;
  bitrateKbps?: number;
  lastError?: string | null;
}

export interface RecordingSegment {
  startPct: number;
  widthPct: number;
  recordingToken?: string;
  startIso?: string;
  endIso?: string;
  kind?: 'continuous' | 'motion' | 'manual';
}

export interface DiscoveredDevice {
  id: string;
  name: string;
  ip: string;
  model: string;
  port?: number;
  xaddr?: string;
  location?: string | null;
}

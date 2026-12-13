export type CameraStatus = 'live' | 'reconnecting' | 'offline';

export type LayoutMode = '1x1' | '1x2' | '2x2' | '3x3' | 'focus';

export type StreamMode = 'live' | 'playback';

export type ThemeMode = 'dark' | 'light' | 'system';

export type IrMode = 'auto' | 'day' | 'night';

export type StreamQuality = 'HD' | 'SD';

export type SceneKind = 'living' | 'porch' | 'garage' | 'backyard';

export interface PtzPreset {
  id: string;
  name: string;
  hotkey: number;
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
  imaging: ImagingSettings;
}

export interface RecordingSegment {
  startPct: number;
  widthPct: number;
}

export interface DiscoveredDevice {
  id: string;
  name: string;
  ip: string;
  model: string;
}

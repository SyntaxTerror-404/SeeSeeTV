import type { UnlistenFn } from '@tauri-apps/api/event';
import { invokeCommand, listenEvent } from './client';
import type { CameraStatusEvent, HevcUnsupportedEvent, StreamStartResponse } from './types';

export function streamStart(
  cameraId: string,
  profileToken: string | null,
  sdpOffer: string
): Promise<StreamStartResponse> {
  return invokeCommand<StreamStartResponse>('stream_start', {
    cameraId,
    profileToken,
    sdpOffer
  });
}

export function streamStop(cameraId: string): Promise<void> {
  return invokeCommand<void>('stream_stop', { cameraId });
}

export function streamSwitchProfile(cameraId: string, profileToken: string): Promise<void> {
  return invokeCommand<void>('stream_switch_profile', { cameraId, profileToken });
}

export function setHostHevcSupport(supported: boolean): Promise<void> {
  return invokeCommand<void>('set_host_hevc_support', { supported });
}

export function onCameraStatus(
  handler: (event: CameraStatusEvent) => void
): Promise<UnlistenFn> {
  return listenEvent<CameraStatusEvent>('camera:status', handler);
}

export function onCameraHevcUnsupported(
  handler: (event: HevcUnsupportedEvent) => void
): Promise<UnlistenFn> {
  return listenEvent<HevcUnsupportedEvent>('camera:hevc_unsupported', handler);
}

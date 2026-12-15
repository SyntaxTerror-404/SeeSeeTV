import type { UnlistenFn } from '@tauri-apps/api/event';
import { invokeCommand, invokeRawCommand, listenEvent } from './client';
import type {
  CameraStatusEvent,
  HevcUnsupportedEvent,
  StreamStartResponse,
  TalkbackSessionDto
} from './types';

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

export function talkbackStart(cameraId: string): Promise<TalkbackSessionDto> {
  return invokeCommand<TalkbackSessionDto>('talkback_start', { cameraId });
}

export function talkbackSendAudio(cameraId: string, pcmI16Le: Uint8Array): Promise<void> {
  return invokeRawCommand<void>('talkback_send_audio', pcmI16Le, {
    'x-camera-id': cameraId
  });
}

export function talkbackStop(cameraId: string): Promise<void> {
  return invokeCommand<void>('talkback_stop', { cameraId });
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

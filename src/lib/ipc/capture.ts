import type { UnlistenFn } from '@tauri-apps/api/event';
import { invokeCommand, listenEvent } from './client';
import type { RecordingTickEvent, SnapshotBytesDto, SnapshotResultDto } from './types';

export function captureSnapshot(
  cameraId: string,
  fallbackImageB64: string | null,
  preferFallback = false
): Promise<SnapshotResultDto> {
  return invokeCommand<SnapshotResultDto>('capture_snapshot', {
    cameraId,
    fallbackImageB64,
    preferFallback
  });
}

export function captureReadSnapshot(filePath: string): Promise<SnapshotBytesDto> {
  return invokeCommand<SnapshotBytesDto>('capture_read_snapshot', { filePath });
}

export function captureOpenFolder(filePath: string): Promise<void> {
  return invokeCommand<void>('capture_open_folder', { filePath });
}

export function recordingStart(cameraId: string): Promise<RecordingTickEvent> {
  return invokeCommand<RecordingTickEvent>('recording_start', { cameraId });
}

export function recordingStop(cameraId: string): Promise<RecordingTickEvent> {
  return invokeCommand<RecordingTickEvent>('recording_stop', { cameraId });
}

export function onRecordingTick(
  handler: (event: RecordingTickEvent) => void
): Promise<UnlistenFn> {
  return listenEvent<RecordingTickEvent>('recording:tick', handler);
}

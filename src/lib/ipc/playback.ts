import { invokeCommand } from './client';
import type { ReplaySegmentsResponseDto, ReplaySessionDto } from './types';

export function replayListSegments(
  cameraId: string,
  dateIso: string,
  tzOffsetMins?: number
): Promise<ReplaySegmentsResponseDto> {
  return invokeCommand<ReplaySegmentsResponseDto>('replay_list_segments', {
    cameraId,
    dateIso,
    tzOffsetMins
  });
}

export function replayStart(
  cameraId: string,
  recordingToken: string,
  startIso: string,
  speed: number
): Promise<ReplaySessionDto> {
  return invokeCommand<ReplaySessionDto>('replay_start', {
    cameraId,
    recordingToken,
    startIso,
    speed
  });
}

export function replaySeek(
  cameraId: string,
  startIso: string,
  speed: number
): Promise<void> {
  return invokeCommand<void>('replay_seek', {
    cameraId,
    startIso,
    speed
  });
}

export function replaySetSpeed(cameraId: string, speed: number): Promise<void> {
  return invokeCommand<void>('replay_set_speed', {
    cameraId,
    speed
  });
}

export function replaySetPaused(cameraId: string, paused: boolean): Promise<void> {
  return invokeCommand<void>('replay_set_paused', {
    cameraId,
    paused
  });
}

export function replayStop(cameraId: string): Promise<void> {
  return invokeCommand<void>('replay_stop', { cameraId });
}

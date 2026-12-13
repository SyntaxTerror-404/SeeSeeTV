import type { UnlistenFn } from '@tauri-apps/api/event';
import { invokeCommand, listenEvent } from './client';
import type {
  PtzPresetDto,
  PtzTourDto,
  PtzTourStateEvent,
  SavePtzPresetInput,
  SavePtzTourInput
} from './types';

export function ptzMove(
  cameraId: string,
  pan: number,
  tilt: number,
  zoom: number
): Promise<void> {
  return invokeCommand<void>('ptz_move', { cameraId, pan, tilt, zoom });
}

export function ptzStop(cameraId: string): Promise<void> {
  return invokeCommand<void>('ptz_stop', { cameraId });
}

export function ptzListPresets(
  cameraId: string,
  syncRemote = false
): Promise<PtzPresetDto[]> {
  return invokeCommand<PtzPresetDto[]>('ptz_list_presets', { cameraId, syncRemote });
}

export function ptzSavePreset(input: SavePtzPresetInput): Promise<PtzPresetDto> {
  return invokeCommand<PtzPresetDto>('ptz_save_preset', { input });
}

export function ptzGotoPreset(
  cameraId: string,
  presetId: string,
  speed?: number
): Promise<void> {
  return invokeCommand<void>('ptz_goto_preset', { cameraId, presetId, speed });
}

export function ptzRemovePreset(cameraId: string, presetId: string): Promise<void> {
  return invokeCommand<void>('ptz_remove_preset', { cameraId, presetId });
}

export function ptzListTours(cameraId: string): Promise<PtzTourDto[]> {
  return invokeCommand<PtzTourDto[]>('ptz_list_tours', { cameraId });
}

export function ptzSaveTour(input: SavePtzTourInput): Promise<PtzTourDto> {
  return invokeCommand<PtzTourDto>('ptz_save_tour', { input });
}

export function ptzDeleteTour(cameraId: string, tourId: string): Promise<void> {
  return invokeCommand<void>('ptz_delete_tour', { cameraId, tourId });
}

export function ptzTourStart(cameraId: string, tourId: string): Promise<void> {
  return invokeCommand<void>('ptz_tour_start', { cameraId, tourId });
}

export function ptzTourStop(cameraId: string): Promise<void> {
  return invokeCommand<void>('ptz_tour_stop', { cameraId });
}

export function onPtzTourState(
  handler: (event: PtzTourStateEvent) => void
): Promise<UnlistenFn> {
  return listenEvent<PtzTourStateEvent>('ptz:tour_state', handler);
}

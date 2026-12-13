import { invokeCommand } from './client';
import type {
  DeviceInformationDto,
  ImagingPatchDto,
  ImagingSettingsDto,
  ImagingStateDto
} from './types';

export function imagingGet(cameraId: string): Promise<ImagingStateDto> {
  return invokeCommand<ImagingStateDto>('imaging_get', { cameraId });
}

export function imagingSet(
  cameraId: string,
  patch: ImagingPatchDto
): Promise<ImagingSettingsDto> {
  return invokeCommand<ImagingSettingsDto>('imaging_set', { cameraId, patch });
}

export function imagingReset(cameraId: string): Promise<ImagingSettingsDto> {
  return invokeCommand<ImagingSettingsDto>('imaging_reset', { cameraId });
}

export function deviceGetInfo(cameraId: string): Promise<DeviceInformationDto> {
  return invokeCommand<DeviceInformationDto>('device_get_info', { cameraId });
}

export function deviceSyncTime(cameraId: string): Promise<void> {
  return invokeCommand<void>('device_sync_time', { cameraId });
}

export function deviceReboot(cameraId: string): Promise<string> {
  return invokeCommand<string>('device_reboot', { cameraId });
}

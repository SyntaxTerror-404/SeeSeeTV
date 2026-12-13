import { invokeCommand } from './client';
import type { AppSettingDto, CameraRecordDto, SaveCameraInput } from './types';

export function listCameras(): Promise<CameraRecordDto[]> {
  return invokeCommand<CameraRecordDto[]>('list_cameras');
}

export function saveCamera(input: SaveCameraInput): Promise<CameraRecordDto> {
  return invokeCommand<CameraRecordDto>('save_camera', { input });
}

export function deleteCamera(id: string): Promise<void> {
  return invokeCommand<void>('delete_camera', { id });
}

export function reorderCameras(orderedIds: string[]): Promise<void> {
  return invokeCommand<void>('reorder_cameras', { orderedIds });
}

export function getSettings(): Promise<AppSettingDto[]> {
  return invokeCommand<AppSettingDto[]>('get_settings');
}

export function setSetting(key: string, value: string): Promise<void> {
  return invokeCommand<void>('set_setting', { key, value });
}

import { invokeCommand } from './client';
import type { DiscoveredCameraDto, ProbeCameraInput, ProbeCameraResult } from './types';

export function discoverOnvifCameras(timeoutMs = 2500): Promise<DiscoveredCameraDto[]> {
  return invokeCommand<DiscoveredCameraDto[]>('discover_onvif_cameras', { timeoutMs });
}

export function probeCameraConnection(input: ProbeCameraInput): Promise<ProbeCameraResult> {
  return invokeCommand<ProbeCameraResult>('probe_camera_connection', { input });
}

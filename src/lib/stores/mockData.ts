import type { Camera, DiscoveredDevice, RecordingSegment } from '../types';

export const INITIAL_CAMERAS: Camera[] = [
  {
    id: 'cam-living',
    name: 'Living Room',
    ip: '192.168.1.41',
    status: 'live',
    quality: 'HD',
    resolution: '1080p',
    scene: 'living',
    hasPtz: true,
    hasAudio: true,
    hasProfileG: true,
    panOffset: 0,
    tiltOffset: 0,
    zoomFactor: 1,
    activePresetId: 'p1',
    presets: [
      { id: 'p1', name: 'Entry', hotkey: 1, pan: 3, tilt: 0, zoom: 1.1 },
      { id: 'p2', name: 'Sofa', hotkey: 2, pan: 1, tilt: -1, zoom: 1.2 },
      { id: 'p3', name: 'Window', hotkey: 3, pan: -2, tilt: 1, zoom: 1.15 },
      { id: 'p4', name: 'Wide', hotkey: 4, pan: 0, tilt: 0, zoom: 1 }
    ],
    imaging: { ir: 'auto', brightness: 50, contrast: 54, saturation: 48, sharpness: 62 }
  },
  {
    id: 'cam-porch',
    name: 'Front Porch',
    ip: '192.168.1.42',
    status: 'live',
    quality: 'HD',
    resolution: '1080p',
    scene: 'porch',
    hasPtz: true,
    hasAudio: true,
    hasProfileG: true,
    panOffset: 0,
    tiltOffset: 0,
    zoomFactor: 1,
    activePresetId: 'p1',
    presets: [
      { id: 'p1', name: 'Steps', hotkey: 1, pan: 2, tilt: -1, zoom: 1.1 },
      { id: 'p2', name: 'Gate', hotkey: 2, pan: -2, tilt: 0, zoom: 1.25 },
      { id: 'p3', name: 'Drive', hotkey: 3, pan: -4, tilt: 1, zoom: 1.1 },
      { id: 'p4', name: 'Wide', hotkey: 4, pan: 0, tilt: 0, zoom: 1 }
    ],
    imaging: { ir: 'auto', brightness: 52, contrast: 56, saturation: 50, sharpness: 60 }
  },
  {
    id: 'cam-garage',
    name: 'Garage',
    ip: '192.168.1.43',
    status: 'reconnecting',
    quality: 'SD',
    resolution: '720p',
    scene: 'garage',
    hasPtz: false,
    hasAudio: false,
    hasProfileG: true,
    panOffset: 0,
    tiltOffset: 0,
    zoomFactor: 1,
    activePresetId: null,
    presets: [],
    imaging: { ir: 'night', brightness: 48, contrast: 58, saturation: 10, sharpness: 64 }
  },
  {
    id: 'cam-backyard',
    name: 'Backyard',
    ip: '192.168.1.44',
    status: 'offline',
    quality: 'SD',
    resolution: 'Offline',
    scene: 'backyard',
    hasPtz: true,
    hasAudio: true,
    hasProfileG: true,
    panOffset: 0,
    tiltOffset: 0,
    zoomFactor: 1,
    activePresetId: null,
    presets: [
      { id: 'p1', name: 'Patio', hotkey: 1, pan: 0, tilt: 0, zoom: 1 },
      { id: 'p2', name: 'Fence', hotkey: 2, pan: -3, tilt: 0, zoom: 1.2 }
    ],
    imaging: { ir: 'auto', brightness: 50, contrast: 50, saturation: 48, sharpness: 55 }
  }
];

export const MOCK_DISCOVERED: DiscoveredDevice[] = [
  { id: 'disc-1', name: 'Side Alley', ip: '192.168.1.48', model: 'Reolink RLC-823A' },
  { id: 'disc-2', name: 'Nursery', ip: '192.168.1.51', model: 'TP-Link Tapo C225' }
];

export const MOCK_SEGMENTS: RecordingSegment[] = [
  { startPct: 6, widthPct: 18, kind: 'continuous' },
  { startPct: 31, widthPct: 14, kind: 'motion' },
  { startPct: 52, widthPct: 32, kind: 'continuous' }
];

export function createMockCamera(name: string, ip: string): Camera {
  return {
    id: `cam-${Date.now()}`,
    name: name.trim() || 'New Camera',
    ip: ip.trim() || '192.168.1.60',
    status: 'live',
    quality: 'HD',
    resolution: '1080p',
    scene: 'living',
    hasPtz: true,
    hasAudio: true,
    hasProfileG: true,
    panOffset: 0,
    tiltOffset: 0,
    zoomFactor: 1,
    activePresetId: 'p1',
    presets: [{ id: 'p1', name: 'Home', hotkey: 1, pan: 0, tilt: 0, zoom: 1 }],
    imaging: { ir: 'auto', brightness: 50, contrast: 50, saturation: 50, sharpness: 50 }
  };
}

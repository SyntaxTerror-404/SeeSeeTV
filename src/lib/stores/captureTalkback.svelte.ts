import {
  captureOpenFolder,
  captureReadSnapshot,
  captureSnapshot as ipcCaptureSnapshot,
  recordingStart,
  recordingStop
} from '../ipc/capture';
import { setSetting as ipcSetSetting } from '../ipc/cameras';
import { talkbackSendAudio, talkbackStart, talkbackStop } from '../ipc/stream';
import { MicCapture } from '../media/microphone';
import type { RecordingTickEvent } from '../ipc/types';
import type { Camera, StreamMode } from '../types';

export interface CaptureTalkbackHost {
  isTauri: () => boolean;
  getActiveCamera: () => Camera | null;
  getCameras: () => Camera[];
  getMode: () => StreamMode;
  getMicDeviceId: () => string;
}

export class CaptureTalkbackStore {
  talkActive = $state<boolean>(false);
  talkMode = $state<'off' | 'ptt' | 'toggle'>('off');
  talkCameraId = $state<string | null>(null);
  talkError = $state<string | null>(null);

  audioByCamera = $state<Record<string, { muted: boolean; volume: number }>>({});
  recordingByCamera = $state<Record<string, RecordingTickEvent>>({});
  mockRecording = $state<boolean>(false);
  mockRecordingSeconds = $state<number>(0);

  snapshotToastVisible = $state<boolean>(false);
  snapshotFilename = $state<string>('');
  lastSnapshotPath = $state<string>('');
  snapshotCopied = $state<boolean>(false);
  captureError = $state<string | null>(null);

  private recInterval: ReturnType<typeof setInterval> | null = null;
  private toastTimeout: ReturnType<typeof setTimeout> | null = null;
  private volumePersistTimers = new Map<string, ReturnType<typeof setTimeout>>();
  private micCapture = new MicCapture();
  private talkStartNonce = 0;

  private readonly host: CaptureTalkbackHost;

  constructor(host: CaptureTalkbackHost) {
    this.host = host;
  }

  get muted(): boolean {
    const id = this.host.getActiveCamera()?.id;
    return id ? (this.audioByCamera[id]?.muted ?? false) : false;
  }

  get volume(): number {
    const id = this.host.getActiveCamera()?.id;
    return id ? (this.audioByCamera[id]?.volume ?? 78) : 78;
  }

  isCameraMuted(cameraId: string): boolean {
    return this.audioByCamera[cameraId]?.muted ?? false;
  }

  getCameraVolume(cameraId: string): number {
    return this.audioByCamera[cameraId]?.volume ?? 78;
  }

  isCameraRecording(cameraId: string): boolean {
    if (!this.host.isTauri()) {
      return this.mockRecording && cameraId === this.host.getActiveCamera()?.id;
    }
    return this.recordingByCamera[cameraId]?.active ?? false;
  }

  getCameraRecordingSeconds(cameraId: string): number {
    if (!this.host.isTauri()) {
      return this.mockRecordingSeconds;
    }
    return this.recordingByCamera[cameraId]?.elapsedSecs ?? 0;
  }

  get activeCameraRecording(): boolean {
    const activeId = this.host.getActiveCamera()?.id;
    return activeId ? this.isCameraRecording(activeId) : false;
  }

  get activeCameraRecordingSeconds(): number {
    const activeId = this.host.getActiveCamera()?.id;
    return activeId ? this.getCameraRecordingSeconds(activeId) : 0;
  }

  get recording(): boolean {
    if (!this.host.isTauri()) return this.mockRecording;
    const activeId = this.host.getActiveCamera()?.id;
    if (activeId && this.recordingByCamera[activeId]?.active) return true;
    return Object.values(this.recordingByCamera).some((r) => r.active);
  }

  get recordingSeconds(): number {
    if (!this.host.isTauri()) return this.mockRecordingSeconds;
    const activeId = this.host.getActiveCamera()?.id;
    if (activeId && this.recordingByCamera[activeId]?.active) {
      return this.recordingByCamera[activeId].elapsedSecs;
    }
    const anyActive = Object.values(this.recordingByCamera).find((r) => r.active);
    return anyActive?.elapsedSecs ?? 0;
  }

  setLoadedAudio(nextAudio: Record<string, { muted: boolean; volume: number }>) {
    this.audioByCamera = nextAudio;
  }

  applyRecordingTick(ev: RecordingTickEvent) {
    this.recordingByCamera = { ...this.recordingByCamera, [ev.cameraId]: ev };
    if (!ev.active && ev.filePath) {
      this.captureError = null;
    }
  }

  cleanupCamera(cameraId: string) {
    if (this.talkActive && this.talkCameraId === cameraId) {
      this.stopTalk();
    }
    const timer = this.volumePersistTimers.get(cameraId);
    if (timer) {
      clearTimeout(timer);
      this.volumePersistTimers.delete(cameraId);
    }
    if (cameraId in this.audioByCamera) {
      const next = { ...this.audioByCamera };
      delete next[cameraId];
      this.audioByCamera = next;
    }
    if (cameraId in this.recordingByCamera) {
      const next = { ...this.recordingByCamera };
      delete next[cameraId];
      this.recordingByCamera = next;
    }
  }

  async startTalk(mode: 'ptt' | 'toggle'): Promise<void> {
    const cam = this.host.getActiveCamera();
    if (!cam || this.host.getMode() !== 'live') return;
    if (this.talkActive && this.talkCameraId === cam.id) {
      this.talkMode = mode;
      return;
    }

    this.stopTalk();
    const nonce = ++this.talkStartNonce;
    this.talkError = null;
    this.talkActive = true;
    this.talkMode = mode;
    this.talkCameraId = cam.id;

    if (!this.host.isTauri()) {
      return;
    }

    try {
      const session = await talkbackStart(cam.id);
      if (nonce !== this.talkStartNonce || !this.talkActive) {
        await talkbackStop(cam.id).catch(() => {});
        return;
      }

      await this.micCapture.start(
        this.host.getMicDeviceId() || null,
        session.sampleRate || 8000,
        (pcmChunk) => {
          if (nonce !== this.talkStartNonce || !this.talkActive) return;
          void talkbackSendAudio(cam.id, pcmChunk).catch((err) => {
            if (nonce === this.talkStartNonce && this.talkActive) {
              this.talkError = err instanceof Error ? err.message : String(err);
              this.stopTalk();
            }
          });
        }
      );

      if (nonce !== this.talkStartNonce || !this.talkActive) {
        this.micCapture.stop();
        await talkbackStop(cam.id).catch(() => {});
      }
    } catch (err) {
      if (nonce === this.talkStartNonce) {
        this.talkError = err instanceof Error ? err.message : String(err);
        this.stopTalk();
      }
    }
  }

  stopTalk() {
    this.talkStartNonce += 1;
    const prevCamId = this.talkCameraId;
    this.talkActive = false;
    this.talkMode = 'off';
    this.talkCameraId = null;
    this.micCapture.stop();
    if (this.host.isTauri() && prevCamId) {
      void talkbackStop(prevCamId).catch(() => {});
    }
  }

  toggleTalk() {
    if (this.talkActive) {
      this.stopTalk();
    } else {
      void this.startTalk('toggle');
    }
  }

  private persistCameraAudio(cameraId: string, state: { muted: boolean; volume: number }) {
    if (!this.host.isTauri()) return;
    const existing = this.volumePersistTimers.get(cameraId);
    if (existing) clearTimeout(existing);
    const timer = setTimeout(() => {
      this.volumePersistTimers.delete(cameraId);
      void ipcSetSetting(`camera_audio:${cameraId}`, JSON.stringify(state)).catch(() => {});
    }, 180);
    this.volumePersistTimers.set(cameraId, timer);
  }

  toggleMute(cameraId?: string) {
    const camId = cameraId ?? this.host.getActiveCamera()?.id;
    if (!camId) return;
    const prev = this.audioByCamera[camId] ?? { muted: false, volume: 78 };
    const next = { ...prev, muted: !prev.muted };
    this.audioByCamera = { ...this.audioByCamera, [camId]: next };
    this.persistCameraAudio(camId, next);
  }

  muteAll() {
    const nextMap = { ...this.audioByCamera };
    for (const cam of this.host.getCameras()) {
      const prev = nextMap[cam.id] ?? { muted: false, volume: 78 };
      if (!prev.muted) {
        const next = { ...prev, muted: true };
        nextMap[cam.id] = next;
        this.persistCameraAudio(cam.id, next);
      }
    }
    this.audioByCamera = nextMap;
  }

  setCameraVolume(cameraId: string, volume: number) {
    const clamped = Math.max(0, Math.min(100, Math.round(volume)));
    const prev = this.audioByCamera[cameraId] ?? { muted: false, volume: 78 };
    const next = {
      muted: clamped === 0 ? true : prev.muted && prev.volume === 0 ? false : prev.muted,
      volume: clamped
    };
    this.audioByCamera = { ...this.audioByCamera, [cameraId]: next };
    this.persistCameraAudio(cameraId, next);
  }

  toggleRecord() {
    const cam = this.host.getActiveCamera();
    if (!cam) return;

    if (!this.host.isTauri()) {
      this.mockRecording = !this.mockRecording;
      if (this.mockRecording) {
        this.mockRecordingSeconds = 0;
        this.recInterval = setInterval(() => {
          this.mockRecordingSeconds += 1;
        }, 1000);
      } else if (this.recInterval) {
        clearInterval(this.recInterval);
        this.recInterval = null;
      }
      return;
    }

    this.captureError = null;
    const isRec = this.recordingByCamera[cam.id]?.active ?? false;
    if (isRec) {
      void recordingStop(cam.id)
        .then((ev) => {
          this.recordingByCamera = { ...this.recordingByCamera, [cam.id]: ev };
        })
        .catch((err) => {
          this.captureError = err instanceof Error ? err.message : String(err);
        });
    } else {
      void recordingStart(cam.id)
        .then((ev) => {
          this.recordingByCamera = { ...this.recordingByCamera, [cam.id]: ev };
        })
        .catch((err) => {
          this.captureError = err instanceof Error ? err.message : String(err);
        });
    }
  }

  private captureVideoFrameDataUrl(cameraId: string, replayMode: boolean): string | null {
    const selector = replayMode
      ? 'video[data-replay-video="true"]'
      : `video[data-camera-id="${CSS.escape(cameraId)}"]`;
    const videoEl = document.querySelector(selector) as HTMLVideoElement | null;
    if (!videoEl || videoEl.videoWidth === 0 || videoEl.videoHeight === 0) {
      return null;
    }
    const canvas = document.createElement('canvas');
    canvas.width = videoEl.videoWidth;
    canvas.height = videoEl.videoHeight;
    const ctx = canvas.getContext('2d');
    if (!ctx) return null;
    ctx.drawImage(videoEl, 0, 0, canvas.width, canvas.height);
    return canvas.toDataURL('image/png');
  }

  private showSnapshotToast(filename: string, filePath: string) {
    this.snapshotFilename = filename;
    this.lastSnapshotPath = filePath;
    this.snapshotCopied = false;
    this.snapshotToastVisible = true;
    if (this.toastTimeout) clearTimeout(this.toastTimeout);
    this.toastTimeout = setTimeout(() => {
      this.snapshotToastVisible = false;
    }, 3600);
  }

  async captureSnapshot(preferFallback = false): Promise<void> {
    const cam = this.host.getActiveCamera();
    if (!cam) return;

    if (!this.host.isTauri()) {
      const camSlug = cam.name.toLowerCase().replace(/\s+/g, '_');
      const now = new Date();
      const pad = (n: number) => String(n).padStart(2, '0');
      this.showSnapshotToast(
        `${camSlug}_${pad(now.getHours())}-${pad(now.getMinutes())}-${pad(now.getSeconds())}.png`,
        ''
      );
      return;
    }

    this.captureError = null;
    const mode = this.host.getMode();
    const isReplay = mode === 'playback' || preferFallback;
    const fallbackDataUrl = this.captureVideoFrameDataUrl(cam.id, mode === 'playback');
    try {
      const res = await ipcCaptureSnapshot(cam.id, fallbackDataUrl, isReplay);
      this.showSnapshotToast(res.filename, res.filePath);
    } catch (err) {
      this.captureError = err instanceof Error ? err.message : String(err);
    }
  }

  async copyLastSnapshot(): Promise<void> {
    if (!this.host.isTauri() || !this.lastSnapshotPath) {
      this.dismissSnapshotToast();
      return;
    }
    try {
      const data = await captureReadSnapshot(this.lastSnapshotPath);
      const bin = atob(data.base64);
      const bytes = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i += 1) {
        bytes[i] = bin.charCodeAt(i);
      }
      let pngBlob = new Blob([bytes], { type: data.mimeType });
      if (data.mimeType !== 'image/png') {
        const bitmap = await createImageBitmap(pngBlob);
        const canvas = document.createElement('canvas');
        canvas.width = bitmap.width;
        canvas.height = bitmap.height;
        const ctx = canvas.getContext('2d');
        if (ctx) {
          ctx.drawImage(bitmap, 0, 0);
          const converted = await new Promise<Blob | null>((resolve) =>
            canvas.toBlob(resolve, 'image/png')
          );
          if (converted) pngBlob = converted;
        }
        bitmap.close();
      }
      await navigator.clipboard.write([new ClipboardItem({ 'image/png': pngBlob })]);
      this.snapshotCopied = true;
      setTimeout(() => {
        this.snapshotCopied = false;
      }, 1500);
    } catch (err) {
      this.captureError = err instanceof Error ? err.message : String(err);
    }
  }

  async openLastSnapshotFolder(): Promise<void> {
    if (!this.host.isTauri() || !this.lastSnapshotPath) {
      this.dismissSnapshotToast();
      return;
    }
    try {
      await captureOpenFolder(this.lastSnapshotPath);
      this.dismissSnapshotToast();
    } catch (err) {
      this.captureError = err instanceof Error ? err.message : String(err);
    }
  }

  dismissSnapshotToast() {
    this.snapshotToastVisible = false;
  }
}

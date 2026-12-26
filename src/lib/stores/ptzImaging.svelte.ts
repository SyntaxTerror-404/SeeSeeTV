import {
  ptzDeleteTour,
  ptzGotoPreset,
  ptzListPresets,
  ptzListTours,
  ptzMove,
  ptzRemovePreset,
  ptzSavePreset,
  ptzSaveTour,
  ptzStop,
  ptzTourStart,
  ptzTourStop
} from '../ipc/ptz';
import {
  deviceGetInfo,
  deviceReboot,
  deviceSyncTime,
  imagingGet,
  imagingReset,
  imagingSet
} from '../ipc/imaging';
import type {
  DeviceInformationDto,
  ImagingPatchDto,
  PtzPresetDto,
  PtzTourDto,
  PtzTourStateEvent,
  PtzTourStepDto
} from '../ipc/types';
import type { Camera, ImagingSettings, IrMode } from '../types';

export interface PtzImagingHost {
  isTauri: () => boolean;
  getActiveCamera: () => Camera | null;
  getCameraById: (id: string) => Camera | undefined;
}

export class PtzImagingStore {
  ptzSpeed = $state<number>(60);
  ptzBusy = $state<boolean>(false);
  ptzError = $state<string | null>(null);
  patrolStateByCamera = $state<Record<string, PtzTourStateEvent>>({});

  deviceInfoByCamera = $state<Record<string, DeviceInformationDto>>({});
  imagingBusy = $state<boolean>(false);
  imagingError = $state<string | null>(null);
  clockSyncFeedback = $state<string | null>(null);
  rebootFeedback = $state<string | null>(null);
  rebootConfirming = $state<boolean>(false);

  private ptzKeepaliveTimer: ReturnType<typeof setInterval> | null = null;
  private movingCameraId: string | null = null;
  private mockPatrolTimers = new Map<string, ReturnType<typeof setInterval>>();
  private imagingDebounceTimers = new Map<string, ReturnType<typeof setTimeout>>();
  private imagingPendingPatches = new Map<string, ImagingPatchDto>();
  private clockFeedbackTimer: ReturnType<typeof setTimeout> | null = null;
  private rebootFeedbackTimer: ReturnType<typeof setTimeout> | null = null;

  private readonly host: PtzImagingHost;

  constructor(host: PtzImagingHost) {
    this.host = host;
  }

  get patrolActive(): boolean {
    const cam = this.host.getActiveCamera();
    if (!cam) return false;
    return this.patrolStateByCamera[cam.id]?.active ?? false;
  }

  applyTourStateEvent(ev: PtzTourStateEvent) {
    this.patrolStateByCamera = {
      ...this.patrolStateByCamera,
      [ev.cameraId]: ev
    };
    const cam = this.host.getCameraById(ev.cameraId);
    if (cam && ev.active && ev.currentPresetId) {
      cam.activePresetId = ev.currentPresetId;
    }
  }

  private mapPresetDto(dto: PtzPresetDto) {
    return {
      id: dto.id,
      onvifToken: dto.onvifToken,
      name: dto.name,
      hotkey: dto.hotkey,
      pan: 0,
      tilt: 0,
      zoom: 1
    };
  }

  async loadPtzData(cameraId: string, syncRemote = false): Promise<void> {
    if (!this.host.isTauri() || !cameraId) return;
    const cam = this.host.getCameraById(cameraId);
    if (!cam) return;
    try {
      const [presets, tours] = await Promise.all([
        ptzListPresets(cameraId, syncRemote),
        ptzListTours(cameraId)
      ]);
      const target = this.host.getCameraById(cameraId);
      if (!target) return;
      target.presets = presets.map((p) => this.mapPresetDto(p));
      target.tours = tours;
      this.ptzError = null;
    } catch (err) {
      this.ptzError = err instanceof Error ? err.message : String(err);
    }
  }

  private clearMockPatrol(cameraId: string) {
    const timer = this.mockPatrolTimers.get(cameraId);
    if (timer) {
      clearInterval(timer);
      this.mockPatrolTimers.delete(cameraId);
    }
    if (this.patrolStateByCamera[cameraId]?.active) {
      this.applyTourStateEvent({
        cameraId,
        tourId: null,
        active: false,
        currentPresetId: null
      });
    }
  }

  private clearPtzKeepalive() {
    if (this.ptzKeepaliveTimer) {
      clearInterval(this.ptzKeepaliveTimer);
      this.ptzKeepaliveTimer = null;
    }
  }

  stopMovingIfNot(cameraId: string) {
    if (this.movingCameraId && this.movingCameraId !== cameraId) {
      this.stopPtz();
    }
  }

  clearSelectionFeedback() {
    this.rebootConfirming = false;
    this.clockSyncFeedback = null;
    this.rebootFeedback = null;
    this.imagingError = null;
  }

  clearAllPatrolStates() {
    this.patrolStateByCamera = {};
  }

  cleanupCamera(cameraId: string) {
    this.clearImagingDebounce(cameraId);
    this.clearMockPatrol(cameraId);
    if (this.movingCameraId === cameraId) {
      this.clearPtzKeepalive();
      this.movingCameraId = null;
    }
    if (cameraId in this.deviceInfoByCamera) {
      const next = { ...this.deviceInfoByCamera };
      delete next[cameraId];
      this.deviceInfoByCamera = next;
    }
    if (cameraId in this.patrolStateByCamera) {
      const next = { ...this.patrolStateByCamera };
      delete next[cameraId];
      this.patrolStateByCamera = next;
    }
  }

  startPtzMove(pan: number, tilt: number, zoom = 0) {
    const cam = this.host.getActiveCamera();
    if (!cam) return;
    if (pan === 0 && tilt === 0 && zoom === 0) {
      this.stopPtz();
      return;
    }

    if (this.movingCameraId && this.movingCameraId !== cam.id) {
      this.stopPtz();
    }
    this.clearPtzKeepalive();
    this.ptzError = null;

    if (!this.host.isTauri()) {
      this.clearMockPatrol(cam.id);
      this.movingCameraId = cam.id;
      const applyMockStep = () => {
        const step = Math.max(0.5, (this.ptzSpeed / 100) * 2.5);
        cam.panOffset = Math.max(-8, Math.min(8, +(cam.panOffset - pan * step).toFixed(2)));
        cam.tiltOffset = Math.max(-6, Math.min(6, +(cam.tiltOffset + tilt * step).toFixed(2)));
        if (zoom !== 0) {
          cam.zoomFactor = Math.max(1, Math.min(4, +(cam.zoomFactor + zoom * 0.2).toFixed(2)));
        }
      };
      applyMockStep();
      this.ptzKeepaliveTimer = setInterval(applyMockStep, 160);
      return;
    }

    if (this.patrolStateByCamera[cam.id]?.active) {
      this.applyTourStateEvent({
        cameraId: cam.id,
        tourId: null,
        active: false,
        currentPresetId: null
      });
    }

    const scale = Math.max(0.1, Math.min(1, this.ptzSpeed / 100));
    const vx = +(pan * scale).toFixed(3);
    const vy = +(tilt * scale).toFixed(3);
    const vz = +(zoom * scale).toFixed(3);
    const camId = cam.id;
    this.movingCameraId = camId;

    const sendMove = () => {
      void ptzMove(camId, vx, vy, vz).catch((err) => {
        this.ptzError = err instanceof Error ? err.message : String(err);
      });
    };
    sendMove();
    // Renew before the mandatory 2.5s Rust dead-man timeout
    this.ptzKeepaliveTimer = setInterval(sendMove, 1200);
  }

  stopPtz(fallbackToActive = true) {
    this.clearPtzKeepalive();
    const targetId =
      this.movingCameraId ?? (fallbackToActive ? this.host.getActiveCamera()?.id ?? null : null);
    this.movingCameraId = null;
    if (!targetId || !this.host.isTauri()) return;

    const cam = this.host.getCameraById(targetId);
    if (!cam?.hasPtz && !cam?.xaddr) return;
    void ptzStop(targetId).catch(() => {});
  }

  async gotoPreset(hotkeyOrId: number | string): Promise<void> {
    const cam = this.host.getActiveCamera();
    if (!cam) return;
    const preset =
      typeof hotkeyOrId === 'number'
        ? cam.presets.find((p) => p.hotkey === hotkeyOrId)
        : cam.presets.find((p) => p.id === hotkeyOrId);
    if (!preset) return;

    if (!this.host.isTauri()) {
      this.clearMockPatrol(cam.id);
      cam.activePresetId = preset.id;
      cam.panOffset = preset.pan;
      cam.tiltOffset = preset.tilt;
      cam.zoomFactor = preset.zoom;
      return;
    }

    this.ptzError = null;
    const speed = Math.max(0.1, Math.min(1, this.ptzSpeed / 100));
    try {
      await ptzGotoPreset(cam.id, preset.id, speed);
      cam.activePresetId = preset.id;
    } catch (err) {
      this.ptzError = err instanceof Error ? err.message : String(err);
    }
  }

  async savePreset(name: string, hotkey: number | null): Promise<void> {
    const cam = this.host.getActiveCamera();
    if (!cam) return;
    const trimmed = name.trim();
    if (!trimmed) return;

    if (!this.host.isTauri()) {
      if (hotkey !== null) {
        for (const p of cam.presets) {
          if (p.hotkey === hotkey) p.hotkey = null;
        }
      }
      const id = `p-${Date.now()}`;
      cam.presets.push({
        id,
        name: trimmed,
        hotkey,
        pan: cam.panOffset,
        tilt: cam.tiltOffset,
        zoom: cam.zoomFactor
      });
      cam.activePresetId = id;
      return;
    }

    this.ptzBusy = true;
    this.ptzError = null;
    try {
      const saved = await ptzSavePreset({
        cameraId: cam.id,
        name: trimmed,
        hotkey
      });
      await this.loadPtzData(cam.id, false);
      cam.activePresetId = saved.id;
    } catch (err) {
      this.ptzError = err instanceof Error ? err.message : String(err);
      throw err;
    } finally {
      this.ptzBusy = false;
    }
  }

  async removePreset(presetId: string): Promise<void> {
    const cam = this.host.getActiveCamera();
    if (!cam) return;

    if (!this.host.isTauri()) {
      cam.presets = cam.presets.filter((p) => p.id !== presetId);
      if (cam.activePresetId === presetId) cam.activePresetId = null;
      return;
    }

    this.ptzError = null;
    try {
      await ptzRemovePreset(cam.id, presetId);
      cam.presets = cam.presets.filter((p) => p.id !== presetId);
      if (cam.activePresetId === presetId) cam.activePresetId = null;
    } catch (err) {
      this.ptzError = err instanceof Error ? err.message : String(err);
    }
  }

  async syncPresets(): Promise<void> {
    const cam = this.host.getActiveCamera();
    if (!cam || !this.host.isTauri()) return;
    this.ptzBusy = true;
    try {
      await this.loadPtzData(cam.id, true);
    } finally {
      this.ptzBusy = false;
    }
  }

  async saveTour(name: string, steps: PtzTourStepDto[], tourId?: string): Promise<PtzTourDto | null> {
    const cam = this.host.getActiveCamera();
    if (!cam || steps.length === 0) return null;
    const trimmed = name.trim() || 'Patrol';

    if (!this.host.isTauri()) {
      const id = tourId ?? `tour-${Date.now()}`;
      const tour: PtzTourDto = { id, cameraId: cam.id, name: trimmed, steps };
      const list = cam.tours ?? [];
      const idx = list.findIndex((t) => t.id === id);
      if (idx >= 0) {
        list[idx] = tour;
      } else {
        list.push(tour);
      }
      cam.tours = [...list];
      return tour;
    }

    const saved = await ptzSaveTour({
      id: tourId,
      cameraId: cam.id,
      name: trimmed,
      steps
    });
    await this.loadPtzData(cam.id, false);
    return saved;
  }

  async deleteTour(tourId: string): Promise<void> {
    const cam = this.host.getActiveCamera();
    if (!cam) return;
    if (!this.host.isTauri()) {
      this.clearMockPatrol(cam.id);
      cam.tours = (cam.tours ?? []).filter((t) => t.id !== tourId);
      return;
    }
    await ptzDeleteTour(cam.id, tourId);
    cam.tours = (cam.tours ?? []).filter((t) => t.id !== tourId);
  }

  async togglePatrol(tourId?: string): Promise<void> {
    const cam = this.host.getActiveCamera();
    if (!cam) return;
    const isActive = this.patrolStateByCamera[cam.id]?.active ?? false;

    if (isActive) {
      await this.stopPatrol(cam.id);
      return;
    }

    if (!this.host.isTauri()) {
      const tour = tourId
        ? (cam.tours ?? []).find((t) => t.id === tourId)
        : (cam.tours ?? [])[0];
      const steps: PtzTourStepDto[] =
        tour && tour.steps.length > 0
          ? tour.steps
          : cam.presets.map((p) => ({ presetId: p.id, dwellSecs: 3, speed: 0.6 }));
      if (steps.length === 0) return;

      let stepIdx = 0;
      const runStep = () => {
        const step = steps[stepIdx % steps.length];
        const preset = cam.presets.find((p) => p.id === step.presetId);
        if (preset) {
          cam.activePresetId = preset.id;
          cam.panOffset = preset.pan;
          cam.tiltOffset = preset.tilt;
          cam.zoomFactor = preset.zoom;
        }
        this.applyTourStateEvent({
          cameraId: cam.id,
          tourId: tour?.id ?? 'default',
          active: true,
          currentPresetId: step.presetId
        });
        stepIdx += 1;
      };
      runStep();
      const dwellMs = Math.max(1500, (steps[0]?.dwellSecs ?? 3) * 1000);
      this.mockPatrolTimers.set(cam.id, setInterval(runStep, dwellMs));
      return;
    }

    this.ptzError = null;
    try {
      let targetTour = tourId
        ? (cam.tours ?? []).find((t) => t.id === tourId)
        : (cam.tours ?? [])[0];
      if (!targetTour) {
        if (cam.presets.length === 0) {
          this.ptzError = 'Save at least one preset to run Patrol';
          return;
        }
        targetTour =
          (await this.saveTour(
            'Patrol',
            cam.presets.map((p) => ({
              presetId: p.id,
              dwellSecs: 8,
              speed: Math.max(0.1, Math.min(1, this.ptzSpeed / 100))
            }))
          )) ?? undefined;
      }
      if (!targetTour) return;
      await ptzTourStart(cam.id, targetTour.id);
    } catch (err) {
      this.ptzError = err instanceof Error ? err.message : String(err);
    }
  }

  async stopPatrol(cameraId?: string): Promise<void> {
    const camId = cameraId ?? this.host.getActiveCamera()?.id;
    if (!camId) return;
    if (!this.host.isTauri()) {
      this.clearMockPatrol(camId);
      return;
    }
    await ptzTourStop(camId).catch(() => {});
  }

  private clearImagingDebounce(cameraId: string) {
    const timer = this.imagingDebounceTimers.get(cameraId);
    if (timer) {
      clearTimeout(timer);
      this.imagingDebounceTimers.delete(cameraId);
    }
    this.imagingPendingPatches.delete(cameraId);
  }

  async loadImagingAndDeviceInfo(cameraId: string): Promise<void> {
    if (!this.host.isTauri() || !cameraId) return;
    const cam = this.host.getCameraById(cameraId);
    if (!cam?.xaddr) return;
    this.imagingError = null;
    const [imgRes, devRes] = await Promise.allSettled([
      imagingGet(cameraId),
      deviceGetInfo(cameraId)
    ]);
    const target = this.host.getCameraById(cameraId);
    if (!target) return;
    if (imgRes.status === 'fulfilled') {
      target.imaging = { ...imgRes.value.settings };
    }
    if (devRes.status === 'fulfilled') {
      this.deviceInfoByCamera = {
        ...this.deviceInfoByCamera,
        [cameraId]: devRes.value
      };
    }
  }

  setIrMode(ir: IrMode) {
    const cam = this.host.getActiveCamera();
    if (!cam) return;
    cam.imaging.ir = ir;
    if (!this.host.isTauri() || !cam.xaddr) return;

    this.imagingError = null;
    const camId = cam.id;
    void imagingSet(camId, { ir }).catch((err) => {
      this.imagingError = err instanceof Error ? err.message : String(err);
    });
  }

  updateImaging<K extends keyof ImagingSettings>(key: K, value: ImagingSettings[K]) {
    const cam = this.host.getActiveCamera();
    if (!cam) return;
    cam.imaging[key] = value;
    if (!this.host.isTauri() || !cam.xaddr) return;

    const camId = cam.id;
    const existingTimer = this.imagingDebounceTimers.get(camId);
    if (existingTimer) clearTimeout(existingTimer);

    const prevPatch = this.imagingPendingPatches.get(camId) ?? {};
    this.imagingPendingPatches.set(camId, { ...prevPatch, [key]: value });

    const timer = setTimeout(() => {
      this.imagingDebounceTimers.delete(camId);
      const patch = this.imagingPendingPatches.get(camId);
      this.imagingPendingPatches.delete(camId);
      if (!patch) return;
      this.imagingError = null;
      void imagingSet(camId, patch).catch((err) => {
        this.imagingError = err instanceof Error ? err.message : String(err);
      });
    }, 180);
    this.imagingDebounceTimers.set(camId, timer);
  }

  async resetImaging(): Promise<void> {
    const cam = this.host.getActiveCamera();
    if (!cam) return;
    this.clearImagingDebounce(cam.id);

    if (!this.host.isTauri() || !cam.xaddr) {
      cam.imaging = {
        ir: 'auto',
        brightness: 50,
        contrast: 50,
        saturation: 50,
        sharpness: 50
      };
      return;
    }

    this.imagingBusy = true;
    this.imagingError = null;
    try {
      const defaults = await imagingReset(cam.id);
      cam.imaging = { ...defaults };
    } catch (err) {
      this.imagingError = err instanceof Error ? err.message : String(err);
    } finally {
      this.imagingBusy = false;
    }
  }

  async syncCameraClock(): Promise<void> {
    const cam = this.host.getActiveCamera();
    if (!cam) return;
    this.imagingError = null;
    if (this.host.isTauri()) {
      if (!cam.xaddr) return;
      try {
        await deviceSyncTime(cam.id);
      } catch (err) {
        this.imagingError = err instanceof Error ? err.message : String(err);
        return;
      }
    }
    this.clockSyncFeedback = 'Synced';
    if (this.clockFeedbackTimer) clearTimeout(this.clockFeedbackTimer);
    this.clockFeedbackTimer = setTimeout(() => {
      this.clockSyncFeedback = null;
    }, 2500);
  }

  async rebootCamera(): Promise<void> {
    const cam = this.host.getActiveCamera();
    if (!cam) return;
    this.rebootConfirming = false;
    this.imagingError = null;
    if (this.host.isTauri()) {
      if (!cam.xaddr) return;
      try {
        await deviceReboot(cam.id);
      } catch (err) {
        this.imagingError = err instanceof Error ? err.message : String(err);
        return;
      }
    }
    this.rebootFeedback = 'Rebooting';
    if (this.rebootFeedbackTimer) clearTimeout(this.rebootFeedbackTimer);
    this.rebootFeedbackTimer = setTimeout(() => {
      this.rebootFeedback = null;
    }, 4000);
  }
}

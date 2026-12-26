import {
  replayListSegments,
  replaySeek,
  replaySetPaused,
  replaySetSpeed,
  replayStart,
  replayStop
} from '../ipc/playback';
import { isoToLocalDatePct, pctToLocalIso, pctToTimecode, todayLocalIso } from '../playbackTime';
import { MOCK_SEGMENTS } from './mockData';
import type { ReplaySessionDto } from '../ipc/types';
import type { Camera, RecordingSegment, StreamMode } from '../types';

export const PLAYBACK_SPEEDS = [0.5, 1, 2, 4] as const;

export interface PlaybackHost {
  isTauri: () => boolean;
  getActiveCamera: () => Camera | null;
  getMode: () => StreamMode;
}

export class PlaybackStore {
  playbackPlaying = $state<boolean>(true);
  playbackDate = $state<string>(todayLocalIso());
  playbackPct = $state<number>(62);
  playbackSpeedIndex = $state<number>(1);
  playbackSegments = $state<RecordingSegment[]>([]);
  playbackLoading = $state<boolean>(false);
  playbackError = $state<string | null>(null);
  playbackSession = $state<ReplaySessionDto | null>(null);
  playbackCameraId = $state<string | null>(null);
  playbackToken = $state<string | null>(null);
  playbackScrubbing = $state<boolean>(false);

  private readonly host: PlaybackHost;
  private loadNonce = 0;

  constructor(host: PlaybackHost) {
    this.host = host;
    this.playbackSegments = import.meta.env.DEV && !host.isTauri() ? MOCK_SEGMENTS : [];
  }

  get playbackSpeed(): number {
    return PLAYBACK_SPEEDS[this.playbackSpeedIndex];
  }

  get playbackTimecode(): string {
    return pctToTimecode(this.playbackPct);
  }

  private pickSegmentForPct(pct: number): RecordingSegment | null {
    if (this.playbackSegments.length === 0) return null;
    const inside = this.playbackSegments.find(
      (s) => pct >= s.startPct && pct <= s.startPct + s.widthPct
    );
    if (inside) return inside;
    return (
      this.playbackSegments.find((s) => s.startPct >= pct) ??
      this.playbackSegments[this.playbackSegments.length - 1]
    );
  }

  stopPlaybackSession() {
    this.loadNonce += 1;
    const camId = this.playbackCameraId;
    this.playbackSession = null;
    this.playbackCameraId = null;
    this.playbackToken = null;
    if (this.host.isTauri() && camId) {
      void replayStop(camId).catch(() => {});
    }
  }

  async loadPlaybackSegments(dateIso?: string): Promise<void> {
    if (dateIso) {
      this.playbackDate = dateIso;
    }
    const cam = this.host.getActiveCamera();
    if (!cam) return;

    if (!this.host.isTauri()) {
      this.playbackSegments = import.meta.env.DEV ? MOCK_SEGMENTS : [];
      this.playbackError = null;
      return;
    }

    this.stopPlaybackSession();
    const nonce = ++this.loadNonce;
    const requestedDate = this.playbackDate;
    this.playbackLoading = true;
    this.playbackError = null;
    try {
      const resp = await replayListSegments(
        cam.id,
        requestedDate,
        new Date().getTimezoneOffset()
      );
      if (
        nonce !== this.loadNonce ||
        this.host.getActiveCamera()?.id !== cam.id ||
        this.host.getMode() !== 'playback'
      ) {
        return;
      }
      this.playbackSegments = resp.segments;
      if (resp.segments.length > 0) {
        const first = resp.segments[0];
        this.playbackPct = first.startPct;
        await this.startOrSeekPlayback(cam.id, first, first.startPct, nonce);
      }
    } catch (err) {
      if (nonce !== this.loadNonce) return;
      this.playbackSegments = [];
      this.playbackError = err instanceof Error ? err.message : String(err);
    } finally {
      if (nonce === this.loadNonce) {
        this.playbackLoading = false;
      }
    }
  }

  private async startOrSeekPlayback(
    cameraId: string,
    segment: RecordingSegment,
    targetPct: number,
    nonce = this.loadNonce
  ): Promise<void> {
    if (!this.host.isTauri() || !segment.recordingToken) return;
    const clampedPct = Math.max(
      segment.startPct,
      Math.min(segment.startPct + segment.widthPct, targetPct)
    );
    const startIso = pctToLocalIso(this.playbackDate, clampedPct);
    this.playbackError = null;

    try {
      if (
        this.playbackSession &&
        this.playbackCameraId === cameraId &&
        this.playbackToken === segment.recordingToken
      ) {
        await replaySeek(cameraId, startIso, this.playbackSpeed);
      } else {
        const session = await replayStart(
          cameraId,
          segment.recordingToken,
          startIso,
          this.playbackSpeed
        );
        if (
          nonce !== this.loadNonce ||
          this.host.getActiveCamera()?.id !== cameraId ||
          this.host.getMode() !== 'playback'
        ) {
          await replayStop(cameraId).catch(() => {});
          return;
        }
        this.playbackSession = session;
        this.playbackCameraId = cameraId;
        this.playbackToken = segment.recordingToken;
      }
      this.playbackPlaying = true;
    } catch (err) {
      if (nonce === this.loadNonce) {
        this.playbackError = err instanceof Error ? err.message : String(err);
      }
    }
  }

  updatePlaybackTimeFromStream(currentIso: string) {
    if (this.playbackScrubbing) return;
    const pct = isoToLocalDatePct(this.playbackDate, currentIso);
    if (pct !== null) {
      this.playbackPct = pct;
    }
  }

  scrubTimeline(pct: number, commit = true) {
    const clamped = Math.max(0, Math.min(100, pct));
    this.playbackPct = clamped;
    if (!commit || !this.host.isTauri()) return;
    const cam = this.host.getActiveCamera();
    if (!cam) return;
    const seg = this.pickSegmentForPct(clamped);
    if (seg) {
      void this.startOrSeekPlayback(cam.id, seg, clamped);
    }
  }

  stepPlaybackSeconds(deltaSeconds: number) {
    const deltaPct = (deltaSeconds / 86_400) * 100;
    this.scrubTimeline(this.playbackPct + deltaPct, true);
  }

  cyclePlaybackSpeed() {
    this.playbackSpeedIndex = (this.playbackSpeedIndex + 1) % PLAYBACK_SPEEDS.length;
    if (this.host.isTauri() && this.playbackSession && this.playbackCameraId) {
      void replaySetSpeed(this.playbackCameraId, this.playbackSpeed).catch((err) => {
        this.playbackError = err instanceof Error ? err.message : String(err);
      });
    }
  }

  togglePlaybackPlay() {
    this.playbackPlaying = !this.playbackPlaying;
    if (this.host.isTauri() && this.playbackSession && this.playbackCameraId) {
      void replaySetPaused(this.playbackCameraId, !this.playbackPlaying).catch((err) => {
        this.playbackError = err instanceof Error ? err.message : String(err);
      });
    }
  }
}

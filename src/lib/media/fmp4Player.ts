export interface Fmp4PlayerCallbacks {
  onTime?: (currentIso: string) => void;
  onError?: (message: string) => void;
}

type ControlMessage =
  | { type: 'init'; mimeCodec: string }
  | { type: 'reset'; startIso: string; speed: number }
  | { type: 'time'; currentIso: string }
  | { type: 'error'; message: string };

const MAX_BUFFER_BEHIND_SECS = 30;
const EVICT_MARGIN_SECS = 10;

export class Fmp4ReplayPlayer {
  private ws: WebSocket | null = null;
  private mediaSource: MediaSource | null = null;
  private sourceBuffer: SourceBuffer | null = null;
  private objectUrl: string | null = null;
  private videoEl: HTMLVideoElement;
  private callbacks: Fmp4PlayerCallbacks;
  private queue: ArrayBuffer[] = [];
  private pendingMime: string | null = null;
  private mediaSourceOpen = false;
  private shouldPlay = true;
  private destroyed = false;

  constructor(
    videoEl: HTMLVideoElement,
    wsUrl: string,
    bearerToken: string,
    callbacks: Fmp4PlayerCallbacks = {}
  ) {
    this.videoEl = videoEl;
    this.callbacks = callbacks;
    this.setupMediaSource();
    this.connectWs(wsUrl, bearerToken);
  }

  private setupMediaSource() {
    if (this.destroyed) return;
    this.cleanupMediaSource();

    const ms = new MediaSource();
    this.mediaSource = ms;
    this.mediaSourceOpen = false;
    this.sourceBuffer = null;
    this.queue = [];

    const url = URL.createObjectURL(ms);
    this.objectUrl = url;
    this.videoEl.src = url;

    ms.addEventListener('sourceopen', () => {
      if (this.destroyed || this.mediaSource !== ms) return;
      this.mediaSourceOpen = true;
      if (this.pendingMime) {
        this.ensureSourceBuffer(this.pendingMime);
      }
      this.pumpQueue();
    });
  }

  private ensureSourceBuffer(mimeCodec: string) {
    if (!this.mediaSource || !this.mediaSourceOpen || this.mediaSource.readyState !== 'open') {
      this.pendingMime = mimeCodec;
      return;
    }
    if (this.sourceBuffer) return;

    const mime = MediaSource.isTypeSupported(mimeCodec)
      ? mimeCodec
      : 'video/mp4; codecs="avc1.4D401F"';
    try {
      const sb = this.mediaSource.addSourceBuffer(mime);
      sb.mode = 'segments';
      sb.addEventListener('updateend', () => {
        if (this.destroyed) return;
        this.evictOldBuffer();
        this.pumpQueue();
      });
      this.sourceBuffer = sb;
    } catch (err) {
      this.callbacks.onError?.(err instanceof Error ? err.message : 'MSE codec unsupported');
    }
  }

  private evictOldBuffer() {
    const sb = this.sourceBuffer;
    if (!sb || sb.updating || sb.buffered.length === 0) return;
    const start = sb.buffered.start(0);
    const current = this.videoEl.currentTime;
    if (current - start > MAX_BUFFER_BEHIND_SECS) {
      const removeEnd = Math.max(start, current - EVICT_MARGIN_SECS);
      if (removeEnd > start) {
        try {
          sb.remove(start, removeEnd);
        } catch {
          // ignore range eviction races
        }
      }
    }
  }

  setPlaying(playing: boolean) {
    this.shouldPlay = playing;
  }

  private pumpQueue() {
    if (this.destroyed) return;
    const sb = this.sourceBuffer;
    if (!sb || sb.updating || this.queue.length === 0) return;
    if (this.mediaSource?.readyState !== 'open') return;

    const next = this.queue.shift();
    if (!next) return;
    try {
      sb.appendBuffer(next);
      if (this.shouldPlay && this.videoEl.paused && this.videoEl.readyState >= 2) {
        void this.videoEl.play().catch(() => {});
      }
    } catch {
      this.queue.length = 0;
    }
  }

  private handleReset() {
    this.queue = [];
    this.pendingMime = null;
    this.setupMediaSource();
  }

  private connectWs(wsUrl: string, bearerToken: string) {
    const ws = new WebSocket(wsUrl, [`bearer.${bearerToken}`]);
    ws.binaryType = 'arraybuffer';
    this.ws = ws;

    ws.onmessage = (ev) => {
      if (this.destroyed) return;
      if (typeof ev.data === 'string') {
        try {
          const msg = JSON.parse(ev.data) as ControlMessage;
          if (msg.type === 'init') {
            this.ensureSourceBuffer(msg.mimeCodec);
            this.pumpQueue();
          } else if (msg.type === 'reset') {
            this.handleReset();
          } else if (msg.type === 'time') {
            this.callbacks.onTime?.(msg.currentIso);
          } else if (msg.type === 'error') {
            this.callbacks.onError?.(msg.message);
          }
        } catch {
          // ignore malformed JSON
        }
      } else if (ev.data instanceof ArrayBuffer) {
        if (this.queue.length > 64) {
          this.queue.shift();
        }
        this.queue.push(ev.data);
        this.pumpQueue();
      }
    };

    ws.onerror = () => {
      if (!this.destroyed) {
        this.callbacks.onError?.('Replay stream connection error');
      }
    };
  }

  private cleanupMediaSource() {
    this.sourceBuffer = null;
    this.mediaSourceOpen = false;
    if (this.mediaSource) {
      if (this.mediaSource.readyState === 'open') {
        try {
          this.mediaSource.endOfStream();
        } catch {
          // ignore
        }
      }
      this.mediaSource = null;
    }
    if (this.objectUrl) {
      URL.revokeObjectURL(this.objectUrl);
      this.objectUrl = null;
    }
    this.videoEl.removeAttribute('src');
    this.videoEl.load();
  }

  destroy() {
    if (this.destroyed) return;
    this.destroyed = true;
    this.queue = [];
    if (this.ws) {
      this.ws.onmessage = null;
      this.ws.onerror = null;
      try {
        this.ws.close();
      } catch {
        // ignore
      }
      this.ws = null;
    }
    this.cleanupMediaSource();
  }
}

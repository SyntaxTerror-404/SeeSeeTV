export interface AudioInputDevice {
  deviceId: string;
  label: string;
}

export async function listAudioInputs(): Promise<AudioInputDevice[]> {
  if (!navigator.mediaDevices?.enumerateDevices) return [];
  const devices = await navigator.mediaDevices.enumerateDevices();
  const mics = devices.filter((d) => d.kind === 'audioinput');
  return mics.map((d, idx) => ({
    deviceId: d.deviceId,
    label: d.label.trim() || (d.deviceId === 'default' ? 'Default Microphone' : `Microphone ${idx + 1}`)
  }));
}

function downsampleAndEncodeI16(
  input: Float32Array,
  fromRate: number,
  toRate: number
): { pcmBytes: Uint8Array; rms: number } {
  let sumSq = 0;
  for (let i = 0; i < input.length; i += 1) {
    sumSq += input[i] * input[i];
  }
  const rms = input.length > 0 ? Math.min(1, Math.sqrt(sumSq / input.length) * 3.2) : 0;

  const outLen = Math.max(1, Math.floor((input.length * toRate) / fromRate));
  const i16 = new Int16Array(outLen);
  const ratio = fromRate / toRate;
  for (let i = 0; i < outLen; i += 1) {
    const pos = i * ratio;
    const idx0 = Math.min(input.length - 1, Math.floor(pos));
    const idx1 = Math.min(input.length - 1, idx0 + 1);
    const frac = pos - idx0;
    const sample = input[idx0] + (input[idx1] - input[idx0]) * frac;
    const clamped = Math.max(-1, Math.min(1, sample));
    i16[i] = clamped < 0 ? Math.round(clamped * 32768) : Math.round(clamped * 32767);
  }

  return {
    pcmBytes: new Uint8Array(i16.buffer),
    rms
  };
}

const WORKLET_CODE = `
class PcmCaptureProcessor extends AudioWorkletProcessor {
  process(inputs) {
    const ch = inputs[0]?.[0];
    if (ch && ch.length > 0) {
      this.port.postMessage(new Float32Array(ch));
    }
    return true;
  }
}
registerProcessor('seeseetv-pcm-capture', PcmCaptureProcessor);
`;

export class MicCapture {
  private stream: MediaStream | null = null;
  private ctx: AudioContext | null = null;
  private source: MediaStreamAudioSourceNode | null = null;
  private processorNode: AudioNode | null = null;
  private silentGain: GainNode | null = null;
  private workletUrl: string | null = null;
  private active = false;

  async start(
    deviceId: string | null,
    targetSampleRate: number,
    onPcmChunk: (pcmI16Le: Uint8Array) => void,
    onLevel?: (level: number) => void
  ): Promise<void> {
    this.stop();
    if (!navigator.mediaDevices?.getUserMedia) {
      throw new Error('Microphone capture is unavailable in this runtime');
    }

    const constraints: MediaStreamConstraints = {
      audio: deviceId
        ? {
            deviceId: { exact: deviceId },
            echoCancellation: true,
            noiseSuppression: true,
            autoGainControl: true
          }
        : {
            echoCancellation: true,
            noiseSuppression: true,
            autoGainControl: true
          },
      video: false
    };

    this.active = true;
    const stream = await navigator.mediaDevices.getUserMedia(constraints);
    if (!this.active) {
      for (const track of stream.getTracks()) {
        track.stop();
      }
      return;
    }
    this.stream = stream;

    const ctx = new AudioContext();
    this.ctx = ctx;
    if (ctx.state === 'suspended') {
      await ctx.resume();
    }
    const source = ctx.createMediaStreamSource(stream);
    this.source = source;

    const silentGain = ctx.createGain();
    silentGain.gain.value = 0;
    silentGain.connect(ctx.destination);
    this.silentGain = silentGain;

    let pending: number[] = [];
    const targetChunkSamples = Math.max(160, Math.round((ctx.sampleRate * 40) / 1000));

    const pushFloatSamples = (samples: Float32Array) => {
      if (!this.active) return;
      for (let i = 0; i < samples.length; i += 1) {
        pending.push(samples[i]);
      }
      if (pending.length >= targetChunkSamples) {
        const block = new Float32Array(pending);
        pending = [];
        const { pcmBytes, rms } = downsampleAndEncodeI16(block, ctx.sampleRate, targetSampleRate);
        onLevel?.(rms);
        onPcmChunk(pcmBytes);
      }
    };

    if (ctx.audioWorklet && typeof AudioWorkletNode !== 'undefined') {
      try {
        const blob = new Blob([WORKLET_CODE], { type: 'application/javascript' });
        const url = URL.createObjectURL(blob);
        this.workletUrl = url;
        await ctx.audioWorklet.addModule(url);
        if (!this.active) {
          this.stop();
          return;
        }
        const worklet = new AudioWorkletNode(ctx, 'seeseetv-pcm-capture');
        worklet.port.onmessage = (ev: MessageEvent<Float32Array>) => {
          pushFloatSamples(ev.data);
        };
        source.connect(worklet);
        worklet.connect(silentGain);
        this.processorNode = worklet;
        return;
      } catch {
        // Fall through to ScriptProcessorNode fallback
      }
    }

    const scriptNode = ctx.createScriptProcessor(1024, 1, 1);
    scriptNode.onaudioprocess = (ev) => {
      const ch = ev.inputBuffer.getChannelData(0);
      pushFloatSamples(ch);
    };
    source.connect(scriptNode);
    scriptNode.connect(silentGain);
    this.processorNode = scriptNode;
  }

  stop(): void {
    this.active = false;
    try {
      this.processorNode?.disconnect();
    } catch {
      // ignore
    }
    try {
      this.source?.disconnect();
    } catch {
      // ignore
    }
    try {
      this.silentGain?.disconnect();
    } catch {
      // ignore
    }
    this.processorNode = null;
    this.source = null;
    this.silentGain = null;

    if (this.stream) {
      for (const track of this.stream.getTracks()) {
        track.stop();
      }
      this.stream = null;
    }

    if (this.ctx) {
      void this.ctx.close().catch(() => {});
      this.ctx = null;
    }

    if (this.workletUrl) {
      URL.revokeObjectURL(this.workletUrl);
      this.workletUrl = null;
    }
  }
}

export class MicLevelMonitor {
  private stream: MediaStream | null = null;
  private ctx: AudioContext | null = null;
  private analyser: AnalyserNode | null = null;
  private source: MediaStreamAudioSourceNode | null = null;
  private rafId: number | null = null;
  private active = false;

  async start(deviceId: string | null, onLevel: (level: number) => void): Promise<void> {
    this.stop();
    if (!navigator.mediaDevices?.getUserMedia) return;

    const stream = await navigator.mediaDevices.getUserMedia({
      audio: deviceId ? { deviceId: { exact: deviceId } } : true,
      video: false
    });
    this.stream = stream;
    this.active = true;

    const ctx = new AudioContext();
    this.ctx = ctx;
    if (ctx.state === 'suspended') {
      await ctx.resume();
    }
    const source = ctx.createMediaStreamSource(stream);
    const analyser = ctx.createAnalyser();
    analyser.fftSize = 256;
    source.connect(analyser);
    this.source = source;
    this.analyser = analyser;

    const data = new Float32Array(analyser.fftSize);
    const tick = () => {
      if (!this.active || !this.analyser) return;
      this.analyser.getFloatTimeDomainData(data);
      let sumSq = 0;
      for (let i = 0; i < data.length; i += 1) {
        sumSq += data[i] * data[i];
      }
      const rms = Math.min(1, Math.sqrt(sumSq / data.length) * 3.5);
      onLevel(rms);
      this.rafId = requestAnimationFrame(tick);
    };
    this.rafId = requestAnimationFrame(tick);
  }

  stop(): void {
    this.active = false;
    if (this.rafId !== null) {
      cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
    try {
      this.source?.disconnect();
    } catch {
      // ignore
    }
    this.source = null;
    this.analyser = null;
    if (this.stream) {
      for (const track of this.stream.getTracks()) {
        track.stop();
      }
      this.stream = null;
    }
    if (this.ctx) {
      void this.ctx.close().catch(() => {});
      this.ctx = null;
    }
  }
}

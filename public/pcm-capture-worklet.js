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

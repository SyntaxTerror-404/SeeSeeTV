import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { downsampleAndEncodeI16 } from '../src/lib/media/microphone.ts';

describe('microphone PCM encoding', () => {
  it('downsamples 48 kHz frames to 8 kHz Int16LE bytes', () => {
    const silence = new Float32Array(480); // 10 ms at 48 kHz -> 80 samples at 8 kHz
    const { pcmBytes, rms } = downsampleAndEncodeI16(silence, 48000, 8000);
    assert.equal(pcmBytes.byteLength, 160);
    assert.equal(rms, 0);
  });

  it('clamps out-of-range float samples to signed 16-bit bounds and caps RMS at 1', () => {
    const hot = new Float32Array([2.5, -2.5, 2.5, -2.5, 2.5, -2.5]);
    const { pcmBytes, rms } = downsampleAndEncodeI16(hot, 8000, 8000);
    const view = new DataView(pcmBytes.buffer, pcmBytes.byteOffset, pcmBytes.byteLength);
    assert.equal(view.getInt16(0, true), 32767);
    assert.equal(view.getInt16(2, true), -32768);
    assert.equal(rms, 1);
  });

  it('handles empty input without throwing or returning NaN RMS', () => {
    const { pcmBytes, rms } = downsampleAndEncodeI16(new Float32Array(0), 48000, 8000);
    assert.equal(pcmBytes.byteLength, 2);
    assert.equal(rms, 0);
  });
});

import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { resolveTargetProfileToken, selectVisibleCameras } from '../src/lib/cameraLayout.ts';

describe('cameraLayout', () => {
  it('selects main or substream profile tokens based on focus and overrides', () => {
    const dual = {
      preferredProfileToken: 'main',
      substreamProfileToken: 'sub',
      profiles: []
    };
    assert.equal(resolveTargetProfileToken(dual, true), 'main');
    assert.equal(resolveTargetProfileToken(dual, false), 'sub');
    assert.equal(resolveTargetProfileToken(dual, false, 'HD'), 'main');
    assert.equal(resolveTargetProfileToken(dual, true, 'SD'), 'sub');

    const single = {
      preferredProfileToken: null,
      substreamProfileToken: null,
      profiles: [{ token: 'only', name: 'Only', codec: 'H264', width: 1920, height: 1080, fps: 30, rtspUri: '' }]
    };
    assert.equal(resolveTargetProfileToken(single, false), 'only');
    assert.equal(resolveTargetProfileToken(single, true, 'SD'), 'only');
  });

  it('selects visible cameras per layout and keeps active camera on screen', () => {
    const cams = Array.from({ length: 6 }, (_, i) => ({ id: `c${i + 1}` }));

    assert.deepEqual(selectVisibleCameras(cams, cams[2], '1x1').map((c) => c.id), ['c3']);
    assert.deepEqual(selectVisibleCameras(cams, cams[4], '1x2').map((c) => c.id), ['c1', 'c5']);
    assert.deepEqual(selectVisibleCameras(cams, cams[5], '2x2').map((c) => c.id), ['c1', 'c2', 'c3', 'c6']);
    assert.deepEqual(selectVisibleCameras(cams, cams[2], 'focus').map((c) => c.id), ['c3', 'c1', 'c2', 'c4']);
    assert.deepEqual(selectVisibleCameras(cams, cams[0], '3x3').map((c) => c.id), ['c1', 'c2', 'c3', 'c4', 'c5', 'c6']);
    assert.deepEqual(selectVisibleCameras([], null, '1x1'), []);
  });
});

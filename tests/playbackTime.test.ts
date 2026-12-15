import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { formatDuration } from '../src/lib/format.ts';
import {
  isoToLocalDatePct,
  pctToLocalIso,
  pctToTimecode,
  todayLocalIso
} from '../src/lib/playbackTime.ts';

describe('playbackTime & formatDuration', () => {
  it('formats local YYYY-MM-DD date', () => {
    const sample = new Date(2026, 2, 5, 23, 59, 0);
    assert.equal(todayLocalIso(sample), '2026-03-05');
  });

  it('round-trips local percentage through ISO timestamps and clamps bounds', () => {
    const midnightIso = pctToLocalIso('2026-06-15', -10);
    const noonIso = pctToLocalIso('2026-06-15', 50);
    assert.equal(isoToLocalDatePct('2026-06-15', midnightIso), 0);
    const roundTrip = isoToLocalDatePct('2026-06-15', noonIso);
    assert.ok(roundTrip !== null && Math.abs(roundTrip - 50) < 0.001);

    assert.equal(isoToLocalDatePct('2026-06-15', 'not-a-date'), null);
    assert.equal(isoToLocalDatePct('2026-06-15', '2026-06-10T12:00:00Z'), 0);
    assert.equal(isoToLocalDatePct('2026-06-15', '2026-06-20T12:00:00Z'), 100);
  });

  it('formats timecodes with 23:59:59 upper clamp', () => {
    assert.equal(pctToTimecode(0), '00:00:00');
    assert.equal(pctToTimecode(50), '12:00:00');
    assert.equal(pctToTimecode(150), '23:59:59');
    assert.equal(pctToTimecode(-5), '00:00:00');
  });

  it('formats recording durations as MM:SS and clamps negatives', () => {
    assert.equal(formatDuration(-3), '00:00');
    assert.equal(formatDuration(5.9), '00:05');
    assert.equal(formatDuration(125), '02:05');
  });
});

<script lang="ts">
  import { app } from '../../stores/app.svelte';
  import Icon from '../icons/Icon.svelte';

  let dragging = $state(false);
  let dragPointerId: number | null = null;

  function pctFromPointer(el: HTMLDivElement, clientX: number): number {
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0) return 0;
    return Math.max(0, Math.min(100, ((clientX - rect.left) / rect.width) * 100));
  }

  function onScrubPointerDown(e: PointerEvent & { currentTarget: HTMLDivElement }) {
    if (e.button !== 0) return;
    dragPointerId = e.pointerId;
    dragging = true;
    app.playback.playbackScrubbing = true;
    e.currentTarget.setPointerCapture(e.pointerId);
    app.playback.scrubTimeline(pctFromPointer(e.currentTarget, e.clientX), false);
  }

  function onScrubPointerMove(e: PointerEvent & { currentTarget: HTMLDivElement }) {
    if (!dragging || e.pointerId !== dragPointerId) return;
    app.playback.scrubTimeline(pctFromPointer(e.currentTarget, e.clientX), false);
  }

  function onScrubPointerUp(e: PointerEvent & { currentTarget: HTMLDivElement }) {
    if (!dragging || e.pointerId !== dragPointerId) return;
    dragging = false;
    dragPointerId = null;
    app.playback.playbackScrubbing = false;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    app.playback.scrubTimeline(pctFromPointer(e.currentTarget, e.clientX), true);
  }

  function onScrubKeydown(e: KeyboardEvent) {
    if (e.key === 'ArrowLeft') {
      e.preventDefault();
      e.stopPropagation();
      app.playback.stepPlaybackSeconds(-10);
    } else if (e.key === 'ArrowRight') {
      e.preventDefault();
      e.stopPropagation();
      app.playback.stepPlaybackSeconds(10);
    }
  }
</script>

{#if app.mode === 'playback'}
  <footer
    class="flex min-h-[54px] shrink-0 items-center gap-3 border-t border-[var(--border-subtle)] bg-[var(--bg-shell)] px-3.5 py-2"
  >
    <div class="flex shrink-0 items-center gap-1.5">
      <button
        type="button"
        onclick={() => app.playback.togglePlaybackPlay()}
        aria-label={app.playback.playbackPlaying ? 'Pause' : 'Play'}
        class="inline-flex h-[28px] items-center justify-center rounded-[var(--r-ctrl)] bg-[var(--invert-bg)] px-2.5 text-[var(--invert-ink)] transition-opacity duration-150 hover:opacity-90 active:opacity-80"
      >
        <Icon name={app.playback.playbackPlaying ? 'pause' : 'play'} size={12} />
      </button>

      <button
        type="button"
        onclick={() => app.playback.stepPlaybackSeconds(-10)}
        class="inline-flex h-[28px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 text-[12px] font-medium text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
      >
        −10s
      </button>

      <button
        type="button"
        onclick={() => app.playback.stepPlaybackSeconds(10)}
        class="inline-flex h-[28px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 text-[12px] font-medium text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
      >
        +10s
      </button>

      <button
        type="button"
        onclick={() => app.playback.cyclePlaybackSpeed()}
        class="tabular inline-flex h-[28px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 text-[12px] font-medium text-[var(--ink-primary)] transition-colors duration-150 hover:bg-[var(--bg-hover)]"
      >
        {app.playback.playbackSpeed}×
      </button>

      <input
        type="date"
        value={app.playback.playbackDate}
        onchange={(e) => void app.playback.loadPlaybackSegments((e.currentTarget as HTMLInputElement).value)}
        aria-label="Recording date"
        class="tabular h-[28px] rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 text-[12px] text-[var(--ink-primary)]"
      />

      <button
        type="button"
        onclick={() => void app.capture.captureSnapshot(true)}
        aria-label="Snapshot playback frame"
        title="Snapshot (Ctrl+S)"
        class="inline-flex h-[28px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
      >
        <Icon name="camera" size={13} />
      </button>
    </div>

    <div
      role="slider"
      tabindex="0"
      aria-label="Recording timeline"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(app.playback.playbackPct)}
      onpointerdown={onScrubPointerDown}
      onpointermove={onScrubPointerMove}
      onpointerup={onScrubPointerUp}
      onpointercancel={onScrubPointerUp}
      onkeydown={onScrubKeydown}
      class="relative h-[28px] flex-1 cursor-pointer touch-none overflow-hidden rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] select-none"
    >
      <svg
        class="pointer-events-none absolute inset-0 h-full w-full"
        viewBox="0 0 400 28"
        preserveAspectRatio="none"
        aria-hidden="true"
      >
        <g stroke="currentColor" stroke-width="1" opacity="0.22">
          <line x1="25" y1="18" x2="25" y2="28" />
          <line x1="50" y1="14" x2="50" y2="28" />
          <line x1="75" y1="18" x2="75" y2="28" />
          <line x1="100" y1="14" x2="100" y2="28" />
          <line x1="125" y1="18" x2="125" y2="28" />
          <line x1="150" y1="14" x2="150" y2="28" />
          <line x1="175" y1="18" x2="175" y2="28" />
          <line x1="200" y1="14" x2="200" y2="28" />
          <line x1="225" y1="18" x2="225" y2="28" />
          <line x1="250" y1="14" x2="250" y2="28" />
          <line x1="275" y1="18" x2="275" y2="28" />
          <line x1="300" y1="14" x2="300" y2="28" />
          <line x1="325" y1="18" x2="325" y2="28" />
          <line x1="350" y1="14" x2="350" y2="28" />
          <line x1="375" y1="18" x2="375" y2="28" />
        </g>
      </svg>

      {#each app.playback.playbackSegments as seg, idx (`${seg.recordingToken ?? idx}-${seg.startPct}`)}
        <div
          class="pointer-events-none absolute top-1.5 bottom-1.5 rounded-[1px] border {seg.kind === 'motion'
            ? 'border-[var(--status-warn)] bg-[var(--status-warn)]/35'
            : seg.kind === 'manual'
              ? 'border-[var(--ink-primary)] bg-[var(--ink-primary)]/25'
              : 'border-[var(--border-strong)] bg-[var(--ink-secondary)]/30'}"
          style:left="{seg.startPct}%"
          style:width="{seg.widthPct}%"
        ></div>
      {/each}

      <div
        class="pointer-events-none absolute top-0 bottom-0 w-0.5 bg-[var(--ink-primary)]"
        style:left="{app.playback.playbackPct}%"
      ></div>
    </div>

    <div class="tabular shrink-0 text-[12px] font-medium text-[var(--ink-primary)]">
      {app.playback.playbackTimecode}
    </div>
  </footer>
{/if}

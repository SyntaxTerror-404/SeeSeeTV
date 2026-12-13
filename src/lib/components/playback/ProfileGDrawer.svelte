<script lang="ts">
  import { app, MOCK_SEGMENTS } from '../../stores/app.svelte';
  import Icon from '../icons/Icon.svelte';

  function onScrubClick(e: MouseEvent & { currentTarget: HTMLDivElement }) {
    const rect = e.currentTarget.getBoundingClientRect();
    const pct = ((e.clientX - rect.left) / rect.width) * 100;
    app.scrubTimeline(pct);
  }
</script>

{#if app.mode === 'playback'}
  <footer
    class="flex min-h-[54px] shrink-0 items-center gap-3 border-t border-[var(--border-subtle)] bg-[var(--bg-shell)] px-3.5 py-2"
  >
    <div class="flex shrink-0 items-center gap-1.5">
      <button
        type="button"
        onclick={() => app.togglePlaybackPlay()}
        aria-label={app.playbackPlaying ? 'Pause' : 'Play'}
        class="inline-flex h-[28px] items-center justify-center rounded-[var(--r-ctrl)] bg-[var(--invert-bg)] px-2.5 text-[var(--invert-ink)] transition-opacity duration-150 hover:opacity-90 active:opacity-80"
      >
        <Icon name={app.playbackPlaying ? 'pause' : 'play'} size={12} />
      </button>

      <button
        type="button"
        onclick={() => app.stepPlayback(-3)}
        class="inline-flex h-[28px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 text-[12px] font-medium text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
      >
        −10s
      </button>

      <button
        type="button"
        onclick={() => app.stepPlayback(3)}
        class="inline-flex h-[28px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 text-[12px] font-medium text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
      >
        +10s
      </button>

      <button
        type="button"
        onclick={() => app.cyclePlaybackSpeed()}
        class="tabular inline-flex h-[28px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 text-[12px] font-medium text-[var(--ink-primary)] transition-colors duration-150 hover:bg-[var(--bg-hover)]"
      >
        {app.playbackSpeed}×
      </button>

      <input
        type="date"
        bind:value={app.playbackDate}
        aria-label="Recording date"
        class="tabular h-[28px] rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 text-[12px] text-[var(--ink-primary)]"
      />
    </div>

    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div
      role="slider"
      tabindex="0"
      aria-label="Recording timeline"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(app.playbackPct)}
      onclick={onScrubClick}
      class="relative h-[28px] flex-1 cursor-pointer overflow-hidden rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)]"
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

      {#each MOCK_SEGMENTS as seg (seg.startPct)}
        <div
          class="pointer-events-none absolute top-1.5 bottom-1.5 rounded-[1px] border border-[var(--border-strong)] bg-[var(--ink-secondary)]/30"
          style:left="{seg.startPct}%"
          style:width="{seg.widthPct}%"
        ></div>
      {/each}

      <div
        class="pointer-events-none absolute top-0 bottom-0 w-0.5 bg-[var(--ink-primary)]"
        style:left="{app.playbackPct}%"
      ></div>
    </div>

    <div class="tabular shrink-0 text-[12px] font-medium text-[var(--ink-primary)]">
      {app.playbackTimecode}
    </div>
  </footer>
{/if}

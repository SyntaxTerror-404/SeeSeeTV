<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../../stores/app.svelte';
  import Icon from '../icons/Icon.svelte';
  import VideoTile from './VideoTile.svelte';

  let nowText = $state('');

  function updateClock() {
    const d = new Date();
    const p = (n: number) => String(n).padStart(2, '0');
    nowText = `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
  }

  function formatDuration(sec: number): string {
    const m = String(Math.floor(sec / 60)).padStart(2, '0');
    const s = String(sec % 60).padStart(2, '0');
    return `${m}:${s}`;
  }

  function stepCamera(delta: number) {
    if (app.cameras.length < 2) return;
    const idx = app.cameras.findIndex((c) => c.id === app.activeCameraId);
    const nextIdx =
      ((idx < 0 ? 0 : idx) + delta + app.cameras.length) % app.cameras.length;
    app.selectCamera(app.cameras[nextIdx].id);
  }

  onMount(() => {
    updateClock();
    const id = setInterval(updateClock, 1000);
    return () => clearInterval(id);
  });
</script>

<div class="group relative h-screen w-screen overflow-hidden bg-black text-white">
  {#if app.activeCamera}
    <VideoTile camera={app.activeCamera} compact={true} hideOsd={true} {nowText} />

    <!-- Top drag region + exit PiP -->
    <div
      data-tauri-drag-region
      class="pointer-events-auto absolute inset-x-0 top-0 z-20 flex items-center justify-between gap-2 bg-gradient-to-b from-black/75 to-transparent px-2.5 py-2 transition-opacity duration-150 {app.talkActive ||
      app.recording
        ? 'opacity-100'
        : 'opacity-0 group-hover:opacity-100 group-focus-within:opacity-100'}"
    >
      <div data-tauri-drag-region class="flex min-w-0 flex-1 items-center gap-1.5">
        <span
          class="h-[7px] w-[7px] shrink-0 rounded-full"
          style:background={app.activeCamera.status === 'live'
            ? 'var(--status-live)'
            : app.activeCamera.status === 'connecting' ||
                app.activeCamera.status === 'reconnecting'
              ? 'var(--status-warn)'
              : 'var(--status-offline)'}
        ></span>
        <span
          data-tauri-drag-region
          class="min-w-0 truncate text-[12px] font-medium text-white"
          title={app.activeCamera.name}
        >
          {app.activeCamera.name}
        </span>
      </div>

      <button
        type="button"
        onclick={() => app.togglePip()}
        aria-label="Exit Mini-Player"
        title="Exit Mini-Player (Esc)"
        class="flex h-6 w-6 shrink-0 items-center justify-center rounded-[var(--r-ctrl)] border border-white/20 bg-black/80 text-white transition-colors duration-150 hover:bg-white hover:text-black"
      >
        <Icon name="close" size={12} />
      </button>
    </div>

    <!-- Hover-only bottom controls -->
    <div
      class="absolute bottom-2 left-1/2 z-20 flex max-w-[calc(100%-16px)] -translate-x-1/2 items-center gap-1 rounded-[var(--r-hud)] border border-white/20 bg-black/80 p-1 shadow-[var(--hud-shadow)] backdrop-blur-md transition-opacity duration-150 {app.talkActive ||
      app.recording
        ? 'opacity-100'
        : 'opacity-0 group-hover:opacity-100 group-focus-within:opacity-100'}"
    >
      {#if app.cameras.length > 1}
        <button
          type="button"
          onclick={() => stepCamera(-1)}
          aria-label="Previous Camera"
          title="Previous Camera"
          class="flex h-6 w-6 shrink-0 items-center justify-center rounded-[var(--r-ctrl)] text-white/80 transition-colors duration-150 hover:bg-white/15 hover:text-white"
        >
          <Icon name="left" size={12} />
        </button>
        <button
          type="button"
          onclick={() => stepCamera(1)}
          aria-label="Next Camera"
          title="Next Camera"
          class="flex h-6 w-6 shrink-0 items-center justify-center rounded-[var(--r-ctrl)] text-white/80 transition-colors duration-150 hover:bg-white/15 hover:text-white"
        >
          <Icon name="right" size={12} />
        </button>
      {/if}

      <button
        type="button"
        aria-pressed={app.muted}
        onclick={() => app.toggleMute()}
        aria-label={app.muted ? 'Unmute' : 'Mute'}
        title={app.muted ? 'Unmute' : 'Mute'}
        class="flex h-6 w-6 shrink-0 items-center justify-center rounded-[var(--r-ctrl)] transition-colors duration-150 {app.muted
          ? 'bg-white text-black'
          : 'text-white/80 hover:bg-white/15 hover:text-white'}"
      >
        <Icon name={app.muted ? 'mute' : 'volume'} size={12} />
      </button>

      <button
        type="button"
        aria-pressed={app.talkActive}
        onclick={() => app.toggleTalk()}
        aria-label={app.talkActive ? 'Stop Talk' : 'Talk'}
        title="Talk"
        class="flex h-6 shrink-0 items-center justify-center gap-1 rounded-[var(--r-ctrl)] px-1.5 text-[11px] font-medium transition-colors duration-150 {app.talkActive
          ? 'bg-[var(--status-rec)] text-white'
          : 'text-white/80 hover:bg-white/15 hover:text-white'}"
      >
        <Icon name="mic" size={12} />
      </button>

      <button
        type="button"
        onclick={() => void app.captureSnapshot()}
        aria-label="Snapshot"
        title="Snapshot (Ctrl+S)"
        class="flex h-6 w-6 shrink-0 items-center justify-center rounded-[var(--r-ctrl)] text-white/80 transition-colors duration-150 hover:bg-white/15 hover:text-white"
      >
        <Icon name="camera" size={12} />
      </button>

      <button
        type="button"
        aria-pressed={app.recording}
        onclick={() => app.toggleRecord()}
        aria-label={app.recording ? 'Stop Recording' : 'Record'}
        title="Record Clip (Ctrl+R)"
        class="tabular flex h-6 shrink-0 items-center justify-center gap-1 rounded-[var(--r-ctrl)] px-1.5 text-[11px] font-medium transition-colors duration-150 {app.recording
          ? 'bg-[var(--status-rec)] text-white'
          : 'text-white/80 hover:bg-white/15 hover:text-white'}"
      >
        <Icon name="record" size={11} />
        {#if app.recording}
          <span>{formatDuration(app.recordingSeconds)}</span>
        {/if}
      </button>
    </div>
  {:else}
    <div data-tauri-drag-region class="flex h-full w-full items-center justify-center">
      <button
        type="button"
        onclick={() => app.togglePip()}
        class="rounded-[var(--r-ctrl)] border border-white/25 bg-black px-3 py-1.5 text-[12px] font-medium text-white hover:bg-white hover:text-black"
      >
        Exit Mini-Player
      </button>
    </div>
  {/if}
</div>

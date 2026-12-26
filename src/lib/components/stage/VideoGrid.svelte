<script lang="ts">
  import { onMount } from 'svelte';
  import { formatDuration } from '../../format';
  import { isTauri } from '../../ipc/client';
  import { Fmp4ReplayPlayer } from '../../media/fmp4Player';
  import { app } from '../../stores/app.svelte';
  import Icon from '../icons/Icon.svelte';
  import VideoTile from './VideoTile.svelte';

  const runningInTauri = isTauri();
  let nowText = $state('');
  let replayVideoEl: HTMLVideoElement | undefined = $state();
  let replayStreamError = $state<string | null>(null);
  let activePlayer: Fmp4ReplayPlayer | null = null;

  function updateClock() {
    const d = new Date();
    const p = (n: number) => String(n).padStart(2, '0');
    nowText = `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
  }

  onMount(() => {
    if (runningInTauri) return;
    updateClock();
    const id = setInterval(updateClock, 1000);
    return () => clearInterval(id);
  });

  let stripCameras = $derived(app.cameras.filter((c) => c.id !== app.activeCameraId).slice(0, 3));

  $effect(() => {
    if (!runningInTauri || app.mode !== 'playback' || !replayVideoEl || !app.playback.playbackSession) {
      return;
    }
    replayStreamError = null;
    const session = app.playback.playbackSession;
    const player = new Fmp4ReplayPlayer(replayVideoEl, session.wsUrl, session.bearerToken, {
      onTime: (iso) => app.playback.updatePlaybackTimeFromStream(iso),
      onError: (msg) => {
        replayStreamError = msg;
      }
    });
    player.setPlaying(app.playback.playbackPlaying);
    activePlayer = player;
    return () => {
      if (activePlayer === player) {
        activePlayer = null;
      }
      player.destroy();
    };
  });

  $effect(() => {
    if (!runningInTauri || app.mode !== 'playback' || !replayVideoEl) return;
    activePlayer?.setPlaying(app.playback.playbackPlaying);
    if (app.playback.playbackPlaying) {
      void replayVideoEl.play().catch(() => {});
    } else {
      replayVideoEl.pause();
    }
  });
</script>

<div class="group relative flex min-w-0 flex-1 flex-col bg-[var(--bg-stage)]">
  {#if app.cameras.length === 0}
    <div class="flex h-full w-full items-center justify-center bg-[var(--bg-stage)]">
      <button
        type="button"
        onclick={() => (app.addCameraOpen = true)}
        class="inline-flex items-center gap-2 rounded-[var(--r-ctrl)] bg-[var(--invert-bg)] px-3.5 py-2 text-[13px] font-semibold text-[var(--invert-ink)] transition-opacity duration-150 hover:opacity-90 active:opacity-80"
      >
        <Icon name="plus" size={14} />
        <span>Add Camera</span>
      </button>
    </div>
  {:else if app.mode === 'playback' && app.activeCamera}
    <div class="relative h-full min-h-0 w-full min-w-0 bg-black">
      {#if runningInTauri}
        <video
          bind:this={replayVideoEl}
          data-replay-video="true"
          autoplay
          playsinline
          class="absolute inset-0 block h-full w-full bg-black object-contain"
        ></video>
      {:else}
        <VideoTile camera={app.activeCamera} {nowText} />
      {/if}

      <div class="pointer-events-none absolute top-3 right-3 flex items-center gap-2">
        <span
          class="tabular inline-flex items-center gap-2 rounded-[var(--r-ctrl)] border border-white/15 bg-black/75 px-2.5 py-1 text-[11px] text-white backdrop-blur-md"
        >
          <span>PLAYBACK</span>
          <span>·</span>
          <span>{app.activeCamera.name}</span>
          <span>·</span>
          <span>{app.playback.playbackSpeed}×</span>
        </span>
      </div>

      {#if runningInTauri && (app.playback.playbackError || replayStreamError || (!app.playback.playbackLoading && app.playback.playbackSegments.length === 0))}
        <div class="pointer-events-none absolute inset-0 flex items-center justify-center bg-black/60">
          <span class="rounded-[var(--r-ctrl)] border border-white/15 bg-black/80 px-3 py-1.5 text-[12px] text-white">
            {app.playback.playbackError ?? replayStreamError ?? 'No recordings on selected date'}
          </span>
        </div>
      {/if}
    </div>
  {:else if app.layout === 'focus' && app.activeCamera}
    <div
      class="grid h-full min-h-0 w-full min-w-0 gap-0.5 bg-black {stripCameras.length > 0
        ? 'grid-cols-[1fr_220px]'
        : 'grid-cols-1'}"
    >
      <div class="min-h-0 min-w-0">
        <VideoTile camera={app.activeCamera} {nowText} />
      </div>
      {#if stripCameras.length > 0}
        <div class="grid min-h-0 min-w-0 grid-rows-3 gap-0.5 bg-black">
          {#each stripCameras as cam (cam.id)}
            <div class="min-h-0 min-w-0">
              <VideoTile camera={cam} compact={true} {nowText} />
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {:else}
    <div
      class="grid h-full min-h-0 w-full min-w-0 gap-0.5 bg-black {app.layout === '1x2'
        ? 'grid-cols-2 grid-rows-1'
        : app.layout === '2x2'
          ? 'grid-cols-2 grid-rows-2'
          : app.layout === '3x3'
            ? 'grid-cols-3 grid-rows-3'
            : 'grid-cols-1 grid-rows-1'}"
    >
      {#each app.visibleCameras as cam (cam.id)}
        <div class="min-h-0 min-w-0">
          <VideoTile
            camera={cam}
            selected={app.layout !== '1x1' && cam.id === app.activeCameraId}
            {nowText}
          />
        </div>
      {/each}
    </div>
  {/if}

  <!-- Snapshot & Capture Error Toasts -->
  {#if app.capture.snapshotToastVisible}
    <div
      class="absolute top-3 right-3 z-20 flex items-center gap-2.5 rounded-[var(--r-panel)] border border-[var(--border-strong)] bg-[var(--hud-bg)] px-3 py-2 text-[12px] text-[var(--ink-primary)] shadow-[var(--hud-shadow)] backdrop-blur-md"
    >
      <span class="tabular">Saved {app.capture.snapshotFilename}</span>
      <button
        type="button"
        onclick={() => void app.capture.copyLastSnapshot()}
        class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 text-[11px] font-medium transition-colors duration-150 hover:bg-[var(--bg-hover)]"
      >
        {app.capture.snapshotCopied ? 'Copied' : 'Copy'}
      </button>
      <button
        type="button"
        onclick={() => void app.capture.openLastSnapshotFolder()}
        class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 text-[11px] font-medium transition-colors duration-150 hover:bg-[var(--bg-hover)]"
      >
        Folder
      </button>
    </div>
  {/if}

  {#if app.capture.captureError}
    <div
      role="alert"
      class="absolute right-3 z-20 flex max-w-[360px] items-center gap-2.5 rounded-[var(--r-panel)] border border-[var(--border-strong)] bg-[var(--hud-bg)] px-3 py-2 text-[12px] text-[var(--ink-primary)] shadow-[var(--hud-shadow)] backdrop-blur-md {app.capture.snapshotToastVisible
        ? 'top-14'
        : 'top-3'}"
    >
      <span class="h-[7px] w-[7px] shrink-0 rounded-full bg-[var(--status-warn)]"></span>
      <span class="min-w-0 flex-1 truncate" title={app.capture.captureError}>{app.capture.captureError}</span>
      <button
        type="button"
        aria-label="Dismiss error"
        onclick={() => (app.capture.captureError = null)}
        class="flex h-5 w-5 shrink-0 items-center justify-center rounded-[var(--r-ctrl)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
      >
        <Icon name="close" size={11} />
      </button>
    </div>
  {/if}

  <!-- Auto-Hiding Hover HUD -->
  {#if app.mode === 'live' && app.activeCamera}
    <div
      class="absolute bottom-3.5 left-1/2 z-10 flex -translate-x-1/2 items-center gap-1 rounded-[var(--r-hud)] border border-[var(--border-strong)] bg-[var(--hud-bg)] p-1.5 shadow-[var(--hud-shadow)] backdrop-blur-md transition-opacity duration-150 group-hover:opacity-100 {app.capture.talkActive || app.capture.activeCameraRecording
        ? 'opacity-100'
        : 'opacity-90 group-hover:opacity-100'}"
    >
      <button
        type="button"
        aria-pressed={app.inspectorOpen}
        onclick={() => app.toggleInspector()}
        class="inline-flex h-[30px] items-center gap-1.5 rounded-[var(--r-ctrl)] px-2.5 text-[12px] font-medium transition-colors duration-150 {app.inspectorOpen
          ? 'bg-[var(--invert-bg)] text-[var(--invert-ink)] hover:opacity-90 active:opacity-80'
          : 'text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
      >
        <Icon name="ptz" size={13} />
        <span>PTZ</span>
      </button>

      <button
        type="button"
        aria-pressed={app.capture.talkActive}
        title={app.capture.talkError ?? 'Talk (Space)'}
        onclick={() => app.capture.toggleTalk()}
        class="inline-flex h-[30px] items-center gap-1.5 rounded-[var(--r-ctrl)] px-2.5 text-[12px] font-medium transition-colors duration-150 {app.capture.talkActive
          ? 'bg-[var(--status-rec)] text-white'
          : 'text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
      >
        <Icon name="mic" size={13} />
        <span>{app.capture.talkActive ? 'LIVE' : 'Talk'}</span>
      </button>

      <div class="flex items-center gap-1.5 pr-1">
        <button
          type="button"
          aria-pressed={app.capture.muted}
          onclick={() => app.capture.toggleMute()}
          aria-label={app.capture.muted ? 'Unmute' : 'Mute'}
          class="inline-flex h-[30px] items-center justify-center rounded-[var(--r-ctrl)] px-2 transition-colors duration-150 {app.capture.muted
            ? 'bg-[var(--invert-bg)] text-[var(--invert-ink)] hover:opacity-90 active:opacity-80'
            : 'text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
        >
          <Icon name={app.capture.muted ? 'mute' : 'volume'} size={13} />
        </button>

        <input
          type="range"
          min="0"
          max="100"
          value={app.capture.volume}
          aria-label="Volume"
          oninput={(e) =>
            app.activeCamera &&
            app.capture.setCameraVolume(app.activeCamera.id, Number((e.currentTarget as HTMLInputElement).value))}
          class="h-1 w-14 cursor-pointer accent-[var(--ink-primary)]"
        />
      </div>

      <div class="mx-0.5 h-[18px] w-px bg-[var(--border-subtle)]"></div>

      <button
        type="button"
        onclick={() => app.capture.captureSnapshot()}
        aria-label="Snapshot"
        title="Snapshot (Ctrl+S)"
        class="inline-flex h-[30px] items-center justify-center rounded-[var(--r-ctrl)] px-2 text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
      >
        <Icon name="camera" size={13} />
      </button>

      <button
        type="button"
        aria-pressed={app.capture.activeCameraRecording}
        onclick={() => app.capture.toggleRecord()}
        title="Record Clip (Ctrl+R)"
        class="tabular inline-flex h-[30px] items-center gap-1.5 rounded-[var(--r-ctrl)] px-2.5 text-[12px] font-medium transition-colors duration-150 {app.capture.activeCameraRecording
          ? 'bg-[var(--status-rec)] text-white'
          : 'text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
      >
        <Icon name="record" size={12} />
        <span>{app.capture.activeCameraRecording ? formatDuration(app.capture.activeCameraRecordingSeconds) : 'Rec'}</span>
      </button>

      <div class="mx-0.5 h-[18px] w-px bg-[var(--border-subtle)]"></div>

      <button
        type="button"
        onclick={() => app.toggleQuality()}
        class="tabular inline-flex h-[26px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 text-[11px] font-medium text-[var(--ink-primary)] transition-colors duration-150 hover:bg-[var(--bg-hover)]"
      >
        {app.activeCamera.quality}
      </button>

      <button
        type="button"
        onclick={() => app.toggleFullscreen()}
        aria-label="Fullscreen"
        class="inline-flex h-[30px] items-center justify-center rounded-[var(--r-ctrl)] px-2 text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
      >
        <Icon name="fullscreen" size={13} />
      </button>
    </div>
  {/if}
</div>

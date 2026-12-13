<script lang="ts">
  import { untrack } from 'svelte';
  import { isTauri } from '../../ipc/client';
  import { acquireWebRtcStream } from '../../media/webrtc';
  import { app } from '../../stores/app.svelte';
  import type { Camera } from '../../types';

  let {
    camera,
    selected = false,
    compact = false,
    nowText
  }: {
    camera: Camera;
    selected?: boolean;
    compact?: boolean;
    nowText: string;
  } = $props();

  const runningInTauri = isTauri();
  let canvasEl: HTMLCanvasElement | undefined = $state();
  let videoEl: HTMLVideoElement | undefined = $state();
  let hevcAlert = $derived(app.hevcAlerts[camera.id]);

  let videoFilter = $derived.by(() => {
    const bright = 0.65 + (camera.imaging.brightness / 100) * 0.7;
    const contrast = 0.7 + (camera.imaging.contrast / 100) * 0.6;
    const sat = camera.imaging.ir === 'night' ? 0.08 : camera.imaging.saturation / 50;
    return `brightness(${bright.toFixed(2)}) contrast(${contrast.toFixed(2)}) saturate(${sat.toFixed(2)})`;
  });

  let videoTransform = $derived.by(() => {
    if (camera.zoomFactor === 1 && camera.panOffset === 0 && camera.tiltOffset === 0) {
      return 'none';
    }
    const tx = camera.panOffset * 8;
    const ty = camera.tiltOffset * 6;
    return `scale(${camera.zoomFactor}) translate(${tx}px, ${ty}px)`;
  });

  function formatDuration(sec: number): string {
    const m = String(Math.floor(sec / 60)).padStart(2, '0');
    const s = String(sec % 60).padStart(2, '0');
    return `${m}:${s}`;
  }

  function drawScene() {
    if (runningInTauri || !canvasEl) return;
    const rect = canvasEl.getBoundingClientRect();
    if (rect.width === 0 || rect.height === 0) return;

    const dpr = window.devicePixelRatio || 1;
    const w = Math.max(200, Math.floor(rect.width * dpr));
    const h = Math.max(112, Math.floor(rect.height * dpr));
    if (canvasEl.width !== w || canvasEl.height !== h) {
      canvasEl.width = w;
      canvasEl.height = h;
    }

    const ctx = canvasEl.getContext('2d');
    if (!ctx) return;

    ctx.save();
    const brightFactor = 0.65 + (camera.imaging.brightness / 100) * 0.7;
    const contrastFactor = 0.7 + (camera.imaging.contrast / 100) * 0.6;
    const satFactor =
      camera.scene === 'garage' || camera.imaging.ir === 'night'
        ? 0.08
        : camera.imaging.saturation / 50;

    ctx.filter = `brightness(${brightFactor.toFixed(2)}) contrast(${contrastFactor.toFixed(2)}) saturate(${satFactor.toFixed(2)})`;

    if (camera.zoomFactor !== 1) {
      ctx.translate(w / 2, h / 2);
      ctx.scale(camera.zoomFactor, camera.zoomFactor);
      ctx.translate(-w / 2 + camera.panOffset * 8, -h / 2 + camera.tiltOffset * 6);
    } else {
      ctx.translate(camera.panOffset * 4, camera.tiltOffset * 3);
    }

    if (camera.scene === 'living') {
      const bg = ctx.createLinearGradient(0, 0, w, h);
      bg.addColorStop(0, '#1e1c1a');
      bg.addColorStop(0.6, '#141312');
      bg.addColorStop(1, '#0b0a09');
      ctx.fillStyle = bg;
      ctx.fillRect(0, 0, w, h);

      ctx.fillStyle = '#141210';
      ctx.fillRect(0, h * 0.62, w, h * 0.38);

      const winGrad = ctx.createLinearGradient(w * 0.08, h * 0.14, w * 0.28, h * 0.56);
      winGrad.addColorStop(0, '#303b4f');
      winGrad.addColorStop(1, '#18202c');
      ctx.fillStyle = winGrad;
      ctx.fillRect(w * 0.08, h * 0.14, w * 0.24, h * 0.42);
      ctx.strokeStyle = 'rgba(255,255,255,0.08)';
      ctx.lineWidth = Math.max(1, w * 0.002);
      ctx.strokeRect(w * 0.08, h * 0.14, w * 0.24, h * 0.42);

      const lampGlow = ctx.createRadialGradient(w * 0.78, h * 0.34, 2, w * 0.78, h * 0.42, w * 0.34);
      lampGlow.addColorStop(0, 'rgba(235, 168, 76, 0.36)');
      lampGlow.addColorStop(0.45, 'rgba(204, 128, 42, 0.11)');
      lampGlow.addColorStop(1, 'rgba(0, 0, 0, 0)');
      ctx.fillStyle = lampGlow;
      ctx.fillRect(0, 0, w, h);

      ctx.fillStyle = '#25211e';
      ctx.fillRect(w * 0.34, h * 0.50, w * 0.36, h * 0.19);
      ctx.fillStyle = '#2d2824';
      ctx.fillRect(w * 0.33, h * 0.57, w * 0.38, h * 0.14);

      ctx.fillStyle = '#403932';
      ctx.fillRect(w * 0.775, h * 0.36, w * 0.008, h * 0.34);
      ctx.fillStyle = '#e7b56b';
      ctx.beginPath();
      ctx.moveTo(w * 0.75, h * 0.36);
      ctx.lineTo(w * 0.81, h * 0.36);
      ctx.lineTo(w * 0.795, h * 0.29);
      ctx.lineTo(w * 0.765, h * 0.29);
      ctx.closePath();
      ctx.fill();
    } else if (camera.scene === 'porch') {
      const sky = ctx.createLinearGradient(0, 0, 0, h * 0.65);
      sky.addColorStop(0, '#0f1624');
      sky.addColorStop(1, '#1a2434');
      ctx.fillStyle = sky;
      ctx.fillRect(0, 0, w, h);

      ctx.fillStyle = '#191b1f';
      ctx.fillRect(0, h * 0.56, w, h * 0.44);
      ctx.fillStyle = '#22252b';
      ctx.fillRect(w * 0.12, h * 0.18, w * 0.36, h * 0.50);

      const sconce = ctx.createRadialGradient(w * 0.56, h * 0.35, 2, w * 0.56, h * 0.38, w * 0.28);
      sconce.addColorStop(0, 'rgba(245, 178, 88, 0.42)');
      sconce.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.fillStyle = sconce;
      ctx.fillRect(0, 0, w, h);

      ctx.fillStyle = '#f3be72';
      ctx.fillRect(w * 0.55, h * 0.33, w * 0.022, h * 0.05);
    } else if (camera.scene === 'garage') {
      const irBg = ctx.createLinearGradient(0, 0, 0, h);
      irBg.addColorStop(0, '#16181a');
      irBg.addColorStop(1, '#0c0d0e');
      ctx.fillStyle = irBg;
      ctx.fillRect(0, 0, w, h);

      const irCone = ctx.createRadialGradient(w * 0.5, h * 0.2, 4, w * 0.5, h * 0.45, w * 0.55);
      irCone.addColorStop(0, 'rgba(215, 224, 232, 0.20)');
      irCone.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.fillStyle = irCone;
      ctx.fillRect(0, 0, w, h);

      ctx.fillStyle = '#26292c';
      ctx.beginPath();
      ctx.roundRect(w * 0.24, h * 0.46, w * 0.52, h * 0.28, 12);
      ctx.fill();
      ctx.fillStyle = '#33373b';
      ctx.beginPath();
      ctx.roundRect(w * 0.32, h * 0.34, w * 0.36, h * 0.16, 10);
      ctx.fill();
    } else {
      ctx.fillStyle = '#070707';
      ctx.fillRect(0, 0, w, h);
    }

    ctx.restore();
  }

  $effect(() => {
    if (runningInTauri) return;
    void camera.scene;
    void camera.panOffset;
    void camera.tiltOffset;
    void camera.zoomFactor;
    void camera.imaging.brightness;
    void camera.imaging.contrast;
    void camera.imaging.saturation;
    void camera.imaging.ir;
    void app.layout;
    void app.sidebarOpen;
    void app.inspectorOpen;
    drawScene();
  });

  let lastReconnectNonce = 0;

  $effect(() => {
    if (!runningInTauri || !videoEl) return;
    const camId = camera.id;
    const nonce = app.reconnectNonce[camId] ?? 0;
    const forceRestart = nonce !== lastReconnectNonce;
    lastReconnectNonce = nonce;
    const profileToken = untrack(
      () => camera.activeProfileToken ?? camera.preferredProfileToken ?? null
    );
    const el = videoEl;

    return acquireWebRtcStream(
      camId,
      profileToken,
      el,
      (err) => {
        if (camera.id === camId) {
          camera.status = 'offline';
          camera.lastError = err instanceof Error ? err.message : String(err);
        }
      },
      forceRestart
    );
  });
</script>

<svelte:window onresize={drawScene} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
  role="button"
  tabindex="0"
  onclick={() => app.selectCamera(camera.id)}
  ondblclick={() => app.toggleGridFocus(camera.id)}
  class="relative h-full w-full cursor-pointer overflow-hidden bg-black {selected
    ? 'outline-2 -outline-offset-2 outline-[var(--ink-primary)]'
    : ''}"
>
  {#if runningInTauri}
    <video
      bind:this={videoEl}
      autoplay
      playsinline
      muted={app.muted || camera.id !== app.activeCameraId}
      class="absolute inset-0 block h-full w-full bg-black object-contain"
      style:transform={videoTransform}
      style:filter={videoFilter}
    ></video>
  {:else}
    <canvas bind:this={canvasEl} class="absolute inset-0 block h-full w-full"></canvas>
  {/if}

  <div class="pointer-events-none absolute top-3 right-3 left-3 flex items-center justify-between gap-2">
    <span
      class="tabular inline-flex items-center gap-2 rounded-[var(--r-ctrl)] border border-white/15 bg-black/75 px-2.5 py-1 text-[11px] text-white backdrop-blur-md"
    >
      <span
        class="h-[7px] w-[7px] shrink-0 rounded-full"
        style:background={camera.status === 'live'
          ? 'var(--status-live)'
          : camera.status === 'connecting' || camera.status === 'reconnecting'
            ? 'var(--status-warn)'
            : 'var(--status-offline)'}
      ></span>
      <span>
        {camera.name}{camera.status === 'connecting'
          ? ' · Connecting'
          : camera.status === 'reconnecting'
            ? ' · Reconnecting'
            : ''}
      </span>
      {#if !compact}
        {#if runningInTauri && camera.status === 'live'}
          <span class="opacity-80">
            {camera.resolution} · {Math.round(camera.fps ?? 0)}fps · {camera.bitrateKbps ?? 0} kbps
          </span>
        {:else if !runningInTauri}
          <span class="opacity-80">{nowText}</span>
        {/if}
      {/if}
    </span>

    {#if app.recording && camera.id === app.activeCameraId}
      <span
        class="tabular inline-flex items-center gap-1.5 rounded-[var(--r-ctrl)] bg-[var(--status-rec)] px-2.5 py-1 text-[11px] font-medium text-white"
      >
        <span class="h-[7px] w-[7px] rounded-full bg-white"></span>
        <span>REC {formatDuration(app.recordingSeconds)}</span>
      </span>
    {/if}
  </div>

  {#if hevcAlert}
    <div
      class="absolute top-12 left-3 z-20 flex items-center gap-2.5 rounded-[var(--r-panel)] border border-[var(--border-strong)] bg-[var(--hud-bg)] px-2.5 py-1.5 text-[12px] text-[var(--ink-primary)] shadow-[var(--hud-shadow)] backdrop-blur-md"
    >
      <span class="h-[7px] w-[7px] shrink-0 rounded-full bg-[var(--status-warn)]"></span>
      <span class="font-medium">H.265 unsupported</span>
      {#if hevcAlert.suggestedH264Profile}
        {@const h264 = hevcAlert.suggestedH264Profile}
        <button
          type="button"
          onclick={(e) => {
            e.stopPropagation();
            void app.switchCameraProfile(camera.id, h264.token);
          }}
          class="rounded-[var(--r-ctrl)] bg-[var(--invert-bg)] px-2.5 py-0.5 text-[11px] font-semibold text-[var(--invert-ink)] transition-opacity duration-150 hover:opacity-90 active:opacity-80"
        >
          Switch to H.264
        </button>
      {/if}
    </div>
  {/if}

  {#if camera.status === 'offline' || camera.status === 'auth_error'}
    <div class="absolute inset-0 flex flex-col items-center justify-center gap-2.5 bg-black/80 text-white">
      <span class="text-[13px] font-medium">
        {camera.status === 'auth_error' ? `${camera.name} · Authentication failed` : `${camera.name} Offline`}
      </span>
      <button
        type="button"
        onclick={(e) => {
          e.stopPropagation();
          app.reconnectCamera(camera.id);
        }}
        class="rounded-[var(--r-ctrl)] bg-[var(--invert-bg)] px-3 py-1.5 text-[12px] font-semibold text-[var(--invert-ink)] transition-opacity duration-150 hover:opacity-90 active:opacity-80"
      >
        Reconnect
      </button>
    </div>
  {/if}
</div>

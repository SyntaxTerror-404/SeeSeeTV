<script lang="ts">
  import { onMount } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { isTauri } from '../../ipc/client';
  import { windowSetMaxButtonRect } from '../../ipc/window';
  import { app } from '../../stores/app.svelte';
  import Icon from '../icons/Icon.svelte';

  let headerEl: HTMLElement | undefined = $state();
  let maxBtnEl: HTMLButtonElement | undefined = $state();
  let maximized = $state(false);

  function syncMaxButtonRect() {
    if (!isTauri() || !maxBtnEl) return;
    const r = maxBtnEl.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    void windowSetMaxButtonRect(
      Math.round(r.left * dpr),
      Math.round(r.top * dpr),
      Math.round(r.width * dpr),
      Math.round(r.height * dpr)
    ).catch(() => {});
  }

  async function refreshMaximizedState() {
    if (!isTauri()) return;
    try {
      maximized = await getCurrentWindow().isMaximized();
    } catch {
      // ignore outside native window
    }
  }

  onMount(() => {
    if (!isTauri()) return;
    syncMaxButtonRect();
    void refreshMaximizedState();

    const ro = new ResizeObserver(() => {
      syncMaxButtonRect();
      void refreshMaximizedState();
    });
    if (headerEl) ro.observe(headerEl);
    if (maxBtnEl) ro.observe(maxBtnEl);

    const onResize = () => {
      syncMaxButtonRect();
      void refreshMaximizedState();
    };
    window.addEventListener('resize', onResize);

    return () => {
      ro.disconnect();
      window.removeEventListener('resize', onResize);
      void windowSetMaxButtonRect(0, 0, 0, 0).catch(() => {});
    };
  });

  function handleMinimize() {
    if (!isTauri()) return;
    void getCurrentWindow().minimize();
  }

  function handleMaximize() {
    if (!isTauri()) return;
    void getCurrentWindow()
      .toggleMaximize()
      .then(() => refreshMaximizedState());
  }

  function handleClose() {
    if (!isTauri()) return;
    void getCurrentWindow().close();
  }
</script>

<header
  bind:this={headerEl}
  data-tauri-drag-region
  class="flex min-h-[42px] shrink-0 items-center justify-between gap-3 border-b border-[var(--border-subtle)] bg-[var(--bg-shell)] py-2 pl-3.5 pr-2.5"
>
  <div data-tauri-drag-region class="flex items-center gap-2">
    <div
      data-tauri-drag-region
      class="flex items-center gap-2 text-[13px] font-semibold tracking-[-0.01em] text-[var(--ink-primary)]"
    >
      <Icon name="aperture" size={14} />
      <span>SeeSeeTV</span>
    </div>
  </div>

  <div class="flex items-center">
    <div
      class="inline-flex items-center gap-0.5 rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-1"
      role="group"
      aria-label="Stream mode"
    >
      <button
        type="button"
        aria-pressed={app.mode === 'live'}
        onclick={() => app.setMode('live')}
        class="rounded-[var(--r-ctrl)] px-2.5 py-1 text-[12px] font-medium transition-colors duration-150 {app.mode === 'live'
          ? 'bg-[var(--invert-bg)] text-[var(--invert-ink)] hover:opacity-90 active:opacity-80'
          : 'text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
      >
        Live
      </button>
      <button
        type="button"
        aria-pressed={app.mode === 'playback'}
        onclick={() => app.setMode('playback')}
        class="rounded-[var(--r-ctrl)] px-2.5 py-1 text-[12px] font-medium transition-colors duration-150 {app.mode === 'playback'
          ? 'bg-[var(--invert-bg)] text-[var(--invert-ink)] hover:opacity-90 active:opacity-80'
          : 'text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
      >
        Playback
      </button>
    </div>
  </div>

  <div class="flex items-center gap-1">
    <button
      type="button"
      aria-pressed={app.pipOpen}
      onclick={() => app.togglePip()}
      title="Mini-Player"
      class="inline-flex h-[26px] items-center gap-1.5 rounded-[var(--r-ctrl)] px-2 text-[12px] font-medium transition-colors duration-150 {app.pipOpen
        ? 'bg-[var(--invert-bg)] text-[var(--invert-ink)] hover:opacity-90 active:opacity-80'
        : 'text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
    >
      <Icon name="pip" size={13} />
      <span>PiP</span>
    </button>

    <button
      type="button"
      aria-pressed={app.sidebarOpen}
      onclick={() => app.toggleSidebar()}
      title="Toggle Sidebar"
      aria-label="Toggle Sidebar"
      class="inline-flex h-[26px] items-center justify-center rounded-[var(--r-ctrl)] px-2 transition-colors duration-150 {app.sidebarOpen
        ? 'bg-[var(--invert-bg)] text-[var(--invert-ink)] hover:opacity-90 active:opacity-80'
        : 'text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
    >
      <Icon name="sidebar" size={13} />
    </button>

    <button
      type="button"
      aria-pressed={app.inspectorOpen}
      onclick={() => app.toggleInspector()}
      title="Toggle Inspector"
      aria-label="Toggle Inspector"
      class="inline-flex h-[26px] items-center justify-center rounded-[var(--r-ctrl)] px-2 transition-colors duration-150 {app.inspectorOpen
        ? 'bg-[var(--invert-bg)] text-[var(--invert-ink)] hover:opacity-90 active:opacity-80'
        : 'text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
    >
      <Icon name="inspector" size={13} />
    </button>

    <div class="ml-1 flex items-center gap-0.5">
      <button
        type="button"
        onclick={handleMinimize}
        aria-label="Minimize"
        class="flex h-[26px] w-[32px] items-center justify-center rounded-[var(--r-ctrl)] text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
      >
        <Icon name="minimize" size={12} />
      </button>
      <button
        bind:this={maxBtnEl}
        type="button"
        onclick={handleMaximize}
        aria-label={maximized ? 'Restore' : 'Maximize'}
        class="flex h-[26px] w-[32px] items-center justify-center rounded-[var(--r-ctrl)] text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
      >
        <Icon name="maximize" size={12} />
      </button>
      <button
        type="button"
        onclick={handleClose}
        aria-label="Close"
        class="flex h-[26px] w-[32px] items-center justify-center rounded-[var(--r-ctrl)] text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[#C42B1C] hover:text-white"
      >
        <Icon name="close" size={12} />
      </button>
    </div>
  </div>
</header>

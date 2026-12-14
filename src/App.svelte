<script lang="ts">
  import { onMount } from 'svelte';
  import CustomTitlebar from './lib/components/shell/CustomTitlebar.svelte';
  import Sidebar from './lib/components/shell/Sidebar.svelte';
  import VideoGrid from './lib/components/stage/VideoGrid.svelte';
  import InspectorDrawer from './lib/components/controls/InspectorDrawer.svelte';
  import ProfileGDrawer from './lib/components/playback/ProfileGDrawer.svelte';
  import AddCameraModal from './lib/components/modals/AddCameraModal.svelte';
  import SettingsModal from './lib/components/modals/SettingsModal.svelte';
  import { app } from './lib/stores/app.svelte';

  const heldPtzKeys = new Set<string>();

  function isEditableTarget(target: EventTarget | null): boolean {
    const el = target as HTMLElement | null;
    if (!el) return false;
    const tag = el.tagName;
    return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable;
  }

  function ptzKeyId(e: KeyboardEvent): string | null {
    const k = e.key.toLowerCase();
    if (k === 'w' || k === 'arrowup') return 'up';
    if (k === 's' || k === 'arrowdown') return 'down';
    if (k === 'a' || k === 'arrowleft') return 'left';
    if (k === 'd' || k === 'arrowright') return 'right';
    if (e.key === '+' || e.key === '=') return 'zoom_in';
    if (e.key === '-' || e.key === '_') return 'zoom_out';
    return null;
  }

  function syncPtzFromHeldKeys() {
    if (heldPtzKeys.size === 0) {
      app.stopPtz();
      return;
    }
    let pan = 0;
    let tilt = 0;
    let zoom = 0;
    if (heldPtzKeys.has('left')) pan -= 1;
    if (heldPtzKeys.has('right')) pan += 1;
    if (heldPtzKeys.has('up')) tilt += 1;
    if (heldPtzKeys.has('down')) tilt -= 1;
    if (heldPtzKeys.has('zoom_in')) zoom += 1;
    if (heldPtzKeys.has('zoom_out')) zoom -= 1;
    app.startPtzMove(pan, tilt, zoom);
  }

  function releaseAllActiveControls() {
    if (heldPtzKeys.size > 0) {
      heldPtzKeys.clear();
    }
    app.stopPtz();
    app.stopTalk();
  }

  onMount(() => {
    let cleanup: (() => void) | undefined;
    void app.init().then((fn) => {
      cleanup = fn;
    });
    const onVisibilityChange = () => {
      if (document.hidden) {
        releaseAllActiveControls();
      }
    };
    document.addEventListener('visibilitychange', onVisibilityChange);
    return () => {
      document.removeEventListener('visibilitychange', onVisibilityChange);
      releaseAllActiveControls();
      cleanup?.();
    };
  });

  function handleKeydown(e: KeyboardEvent) {
    if (isEditableTarget(e.target)) return;

    if (e.key === 'Escape') {
      if (app.rebootConfirming) {
        app.rebootConfirming = false;
        return;
      }
      if (app.addCameraOpen) {
        app.addCameraOpen = false;
        return;
      }
      if (app.settingsOpen) {
        app.settingsOpen = false;
        return;
      }
      if (app.fullscreen) {
        app.fullscreen = false;
        return;
      }
      app.exitFocusToGrid();
      return;
    }

    if (e.ctrlKey && e.key.toLowerCase() === 's') {
      e.preventDefault();
      app.captureSnapshot();
      return;
    }

    if (e.ctrlKey && e.key.toLowerCase() === 'r') {
      e.preventDefault();
      app.toggleRecord();
      return;
    }

    if (e.ctrlKey || e.metaKey || e.altKey) return;

    if (e.key === '[') app.toggleSidebar();
    if (e.key === ']') app.toggleInspector();

    if (e.key === ' ') {
      e.preventDefault();
      if (!e.repeat && app.mode === 'live') {
        void app.startTalk('ptt');
      }
      return;
    }

    if (e.key >= '1' && e.key <= '9') {
      void app.gotoPreset(Number(e.key));
      return;
    }

    const ptzKey = ptzKeyId(e);
    if (ptzKey) {
      e.preventDefault();
      if (!heldPtzKeys.has(ptzKey)) {
        heldPtzKeys.add(ptzKey);
        syncPtzFromHeldKeys();
      }
    }
  }

  function handleKeyup(e: KeyboardEvent) {
    if (e.key === ' ' && app.talkMode === 'ptt') {
      app.stopTalk();
    }
    const ptzKey = ptzKeyId(e);
    if (ptzKey && heldPtzKeys.has(ptzKey)) {
      heldPtzKeys.delete(ptzKey);
      syncPtzFromHeldKeys();
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} onkeyup={handleKeyup} onblur={releaseAllActiveControls} />

<div class="flex h-screen w-screen flex-col overflow-hidden bg-[var(--bg-stage)] text-[var(--ink-primary)]">
  {#if !app.fullscreen}
    <CustomTitlebar />
  {/if}

  <main class="flex min-h-0 flex-1 overflow-hidden">
    {#if !app.fullscreen}
      <Sidebar />
    {/if}

    <VideoGrid />

    {#if !app.fullscreen}
      <InspectorDrawer />
    {/if}
  </main>

  {#if !app.fullscreen}
    <ProfileGDrawer />
  {/if}

  <AddCameraModal />
  <SettingsModal />
</div>

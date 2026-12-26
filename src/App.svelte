<script lang="ts">
  import { onMount } from 'svelte';
  import CustomTitlebar from './lib/components/shell/CustomTitlebar.svelte';
  import Sidebar from './lib/components/shell/Sidebar.svelte';
  import MiniPlayer from './lib/components/stage/MiniPlayer.svelte';
  import VideoGrid from './lib/components/stage/VideoGrid.svelte';
  import InspectorDrawer from './lib/components/controls/InspectorDrawer.svelte';
  import ProfileGDrawer from './lib/components/playback/ProfileGDrawer.svelte';
  import AddCameraModal from './lib/components/modals/AddCameraModal.svelte';
  import SettingsModal from './lib/components/modals/SettingsModal.svelte';
  import {
    bindingUsesModifier,
    matchesBinding,
    matchesBindingCode
  } from './lib/keybindings';
  import { app } from './lib/stores/app.svelte';

  const heldPtzKeys = new Set<string>();

  function isEditableTarget(target: EventTarget | null): boolean {
    const el = target as HTMLElement | null;
    if (!el) return false;
    const tag = el.tagName;
    return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable;
  }

  function ptzKeyId(e: KeyboardEvent): string | null {
    if (e.key === 'ArrowUp' || matchesBinding(e, app.settings.keybindings.ptzUp)) return 'up';
    if (e.key === 'ArrowDown' || matchesBinding(e, app.settings.keybindings.ptzDown)) return 'down';
    if (e.key === 'ArrowLeft' || matchesBinding(e, app.settings.keybindings.ptzLeft)) return 'left';
    if (e.key === 'ArrowRight' || matchesBinding(e, app.settings.keybindings.ptzRight)) return 'right';
    if (matchesBinding(e, app.settings.keybindings.zoomIn)) return 'zoom_in';
    if (matchesBinding(e, app.settings.keybindings.zoomOut)) return 'zoom_out';
    return null;
  }

  function ptzKeysForKeyup(e: KeyboardEvent): string[] {
    const checks: [string, string, string][] = [
      ['up', 'ArrowUp', app.settings.keybindings.ptzUp],
      ['down', 'ArrowDown', app.settings.keybindings.ptzDown],
      ['left', 'ArrowLeft', app.settings.keybindings.ptzLeft],
      ['right', 'ArrowRight', app.settings.keybindings.ptzRight],
      ['zoom_in', '', app.settings.keybindings.zoomIn],
      ['zoom_out', '', app.settings.keybindings.zoomOut]
    ];
    const released: string[] = [];
    for (const [id, arrow, binding] of checks) {
      if ((arrow && e.key === arrow) || matchesBindingCode(e, binding) || bindingUsesModifier(e, binding)) {
        released.push(id);
      }
    }
    return released;
  }

  function syncPtzFromHeldKeys() {
    if (heldPtzKeys.size === 0) {
      app.ptz.stopPtz();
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
    app.ptz.startPtzMove(pan, tilt, zoom);
  }

  function releaseAllActiveControls() {
    if (heldPtzKeys.size > 0) {
      heldPtzKeys.clear();
    }
    app.ptz.stopPtz(false);
    app.capture.stopTalk();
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
    // Hardening: block browser reload, print, and release DevTools shortcuts
    if (
      e.key === 'F5' ||
      (e.ctrlKey && e.key.toLowerCase() === 'p') ||
      (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'r') ||
      (import.meta.env.PROD &&
        (e.key === 'F12' || (e.ctrlKey && e.shiftKey && ['i', 'j', 'c'].includes(e.key.toLowerCase()))))
    ) {
      e.preventDefault();
      return;
    }

    if (e.key === 'Escape') {
      if (app.ptz.rebootConfirming) {
        app.ptz.rebootConfirming = false;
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
      if (app.pipOpen) {
        void app.togglePip(false);
        return;
      }
      if (app.fullscreen) {
        app.toggleFullscreen();
        return;
      }
      app.exitFocusToGrid();
      return;
    }

    if (app.addCameraOpen || app.settingsOpen || isEditableTarget(e.target)) return;

    if (matchesBinding(e, app.settings.keybindings.snapshot)) {
      e.preventDefault();
      void app.capture.captureSnapshot();
      return;
    }

    if (matchesBinding(e, app.settings.keybindings.record)) {
      e.preventDefault();
      app.capture.toggleRecord();
      return;
    }

    if (matchesBinding(e, app.settings.keybindings.toggleSidebar)) {
      e.preventDefault();
      app.toggleSidebar();
      return;
    }

    if (matchesBinding(e, app.settings.keybindings.toggleInspector)) {
      e.preventDefault();
      app.toggleInspector();
      return;
    }

    if (matchesBinding(e, app.settings.keybindings.togglePip)) {
      e.preventDefault();
      void app.togglePip();
      return;
    }

    if (matchesBinding(e, app.settings.keybindings.talk)) {
      e.preventDefault();
      if (!e.repeat && app.mode === 'live') {
        void app.capture.startTalk('ptt');
      }
      return;
    }

    if (app.mode !== 'live') return;

    const ptzKey = ptzKeyId(e);
    if (ptzKey) {
      e.preventDefault();
      if (!heldPtzKeys.has(ptzKey)) {
        heldPtzKeys.add(ptzKey);
        syncPtzFromHeldKeys();
      }
      return;
    }

    if (e.ctrlKey || e.metaKey || e.altKey) return;

    if (e.key >= '1' && e.key <= '9') {
      void app.ptz.gotoPreset(Number(e.key));
    }
  }

  function handleKeyup(e: KeyboardEvent) {
    if (app.capture.talkMode === 'ptt') {
      if (
        matchesBindingCode(e, app.settings.keybindings.talk) ||
        bindingUsesModifier(e, app.settings.keybindings.talk)
      ) {
        app.capture.stopTalk();
      }
    }
    const released = ptzKeysForKeyup(e);
    let changed = false;
    for (const id of released) {
      if (heldPtzKeys.delete(id)) {
        changed = true;
      }
    }
    if (changed) {
      syncPtzFromHeldKeys();
    }
  }
</script>

<svelte:window
  onkeydown={handleKeydown}
  onkeyup={handleKeyup}
  onblur={releaseAllActiveControls}
  oncontextmenu={(e) => {
    if (!isEditableTarget(e.target)) {
      e.preventDefault();
    }
  }}
/>

{#if app.trayHidden}
  <div class="h-screen w-screen bg-[var(--bg-stage)]" aria-hidden="true"></div>
{:else if app.pipOpen}
  <MiniPlayer />
{:else}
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
{/if}

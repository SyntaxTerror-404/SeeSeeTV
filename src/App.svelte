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

  onMount(() => {
    let cleanup: (() => void) | undefined;
    void app.init().then((fn) => {
      cleanup = fn;
    });
    return () => {
      cleanup?.();
    };
  });

  function handleKeydown(e: KeyboardEvent) {
    const tag = (e.target as HTMLElement | null)?.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA') return;

    if (e.key === 'Escape') {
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

    if (e.key === '[') app.toggleSidebar();
    if (e.key === ']') app.toggleInspector();

    if (e.key === ' ') {
      e.preventDefault();
      if (!e.repeat) app.setTalk(true);
      return;
    }

    if (e.key >= '1' && e.key <= '9') {
      app.gotoPreset(Number(e.key));
      return;
    }

    const k = e.key.toLowerCase();
    if (k === 'w' || e.key === 'ArrowUp') app.nudgePtz(0, 1);
    if (k === 's' || e.key === 'ArrowDown') app.nudgePtz(0, -1);
    if (k === 'a' || e.key === 'ArrowLeft') app.nudgePtz(1, 0);
    if (k === 'd' || e.key === 'ArrowRight') app.nudgePtz(-1, 0);
    if (e.key === '+' || e.key === '=') app.nudgePtz(0, 0, 1);
    if (e.key === '-' || e.key === '_') app.nudgePtz(0, 0, -1);
  }

  function handleKeyup(e: KeyboardEvent) {
    if (e.key === ' ') {
      app.setTalk(false);
    }
    const k = e.key.toLowerCase();
    if (['w', 'a', 's', 'd', 'arrowup', 'arrowdown', 'arrowleft', 'arrowright'].includes(k)) {
      app.stopPtz();
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} onkeyup={handleKeyup} />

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

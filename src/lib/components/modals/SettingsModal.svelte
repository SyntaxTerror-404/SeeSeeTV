<script lang="ts">
  import { focusTrap } from '../../actions/focusTrap';
  import {
    formatBinding,
    serializeEventToBinding,
    SHORTCUT_LABELS,
    type ShortcutAction
  } from '../../keybindings';
  import { MicLevelMonitor } from '../../media/microphone';
  import { app } from '../../stores/app.svelte';
  import type { ThemeMode } from '../../types';
  import Icon from '../icons/Icon.svelte';

  const THEMES: { id: ThemeMode; label: string }[] = [
    { id: 'dark', label: 'Dark' },
    { id: 'light', label: 'Light' },
    { id: 'system', label: 'System' }
  ];

  const METER_SEGMENTS = 16;
  let micLevel = $state(0);
  let capturingAction = $state<ShortcutAction | null>(null);
  let pathError = $state<string | null>(null);
  const monitor = new MicLevelMonitor();

  function isValidAbsoluteOrEmpty(path: string): boolean {
    const trimmed = path.trim();
    if (trimmed === '') return true;
    if (/(^|[\\/])\.\.([\\/]|$)/.test(trimmed)) return false;
    return /^([A-Za-z]:[\\/]|\\\\[^\\]+\\[^\\]+)/.test(trimmed);
  }

  function updateStorageDir(kind: 'snapshot' | 'recording', raw: string) {
    if (!isValidAbsoluteOrEmpty(raw)) {
      pathError = 'Storage path must be an absolute path (e.g. C:\\Captures)';
      return;
    }
    pathError = null;
    if (kind === 'snapshot') {
      app.settings.setSnapshotDir(raw);
    } else {
      app.settings.setRecordingDir(raw);
    }
  }

  function closeSettings() {
    capturingAction = null;
    pathError = null;
    app.settingsOpen = false;
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (!app.settingsOpen || !capturingAction) return;
    e.preventDefault();
    e.stopPropagation();

    if (e.key === 'Escape') {
      capturingAction = null;
      return;
    }

    const binding = serializeEventToBinding(e);
    if (binding) {
      app.settings.setKeybinding(capturingAction, binding);
      capturingAction = null;
    }
  }

  $effect(() => {
    if (!app.settingsOpen) {
      capturingAction = null;
      monitor.stop();
      micLevel = 0;
      return;
    }

    const selectedDevice = app.settings.micDeviceId || null;
    void app.settings.refreshMicDevices();
    void monitor
      .start(selectedDevice, (lvl) => {
        micLevel = lvl;
      })
      .catch(() => {
        micLevel = 0;
      });

    return () => {
      monitor.stop();
      micLevel = 0;
    };
  });
</script>

<svelte:window onkeydowncapture={handleWindowKeydown} />

{#if app.settingsOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    role="dialog"
    aria-modal="true"
    aria-label="Settings"
    tabindex="-1"
    onclick={(e) => {
      if (e.target === e.currentTarget) closeSettings();
    }}
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-xs"
  >
    <div
      use:focusTrap
      class="flex max-h-[calc(100vh-2rem)] w-full max-w-[440px] flex-col overflow-y-auto rounded-[var(--r-panel)] border border-[var(--border-strong)] bg-[var(--bg-shell)] p-4"
    >
      <div class="mb-3 flex shrink-0 items-center justify-between gap-2">
        <h2 class="text-[14px] font-semibold text-[var(--ink-primary)]">Settings</h2>
        <button
          type="button"
          onclick={closeSettings}
          aria-label="Close"
          class="flex h-7 w-7 shrink-0 items-center justify-center rounded-[var(--r-ctrl)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
        >
          <Icon name="close" size={14} />
        </button>
      </div>

      <!-- Theme -->
      <div class="mb-3.5 flex flex-col gap-2">
        <div class="text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
          Theme
        </div>
        <div class="grid grid-cols-3 gap-1.5">
          {#each THEMES as t (t.id)}
            {@const active = app.settings.theme === t.id}
            <button
              type="button"
              aria-pressed={active}
              onclick={() => app.settings.setTheme(t.id)}
              class="rounded-[var(--r-ctrl)] border py-1.5 text-[12px] font-medium transition-colors duration-150 {active
                ? 'border-[var(--invert-bg)] bg-[var(--invert-bg)] text-[var(--invert-ink)]'
                : 'border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
            >
              {t.label}
            </button>
          {/each}
        </div>
      </div>

      <!-- Window & Updates -->
      <div class="mb-3.5 flex flex-col gap-2 border-t border-[var(--border-subtle)] pt-3">
        <div class="text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
          Desktop
        </div>

        <div class="flex items-center justify-between gap-3">
          <span class="min-w-0 truncate text-[12px] text-[var(--ink-secondary)]">Close to Tray</span>
          <button
            type="button"
            role="switch"
            aria-checked={app.settings.closeToTray}
            aria-label="Close to Tray"
            onclick={() => app.settings.setCloseToTray(!app.settings.closeToTray)}
            class="tabular shrink-0 rounded-[var(--r-ctrl)] border px-2.5 py-1 text-[11px] font-medium transition-colors duration-150 {app.settings.closeToTray
              ? 'border-[var(--invert-bg)] bg-[var(--invert-bg)] text-[var(--invert-ink)]'
              : 'border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
          >
            {app.settings.closeToTray ? 'On' : 'Off'}
          </button>
        </div>

        <div class="flex items-center justify-between gap-3">
          <span class="min-w-0 truncate text-[12px] text-[var(--ink-secondary)]">Auto-Update</span>
          <div class="flex shrink-0 items-center gap-1.5">
            <button
              type="button"
              onclick={() => void app.settings.checkForUpdates(false)}
              disabled={app.settings.updateChecking || app.settings.updateInstalling}
              class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 text-[11px] font-medium text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] disabled:opacity-50"
            >
              {app.settings.updateChecking ? 'Checking…' : 'Check Now'}
            </button>
            <button
              type="button"
              role="switch"
              aria-checked={app.settings.autoUpdate}
              aria-label="Auto-Update"
              onclick={() => app.settings.setAutoUpdate(!app.settings.autoUpdate)}
              class="tabular rounded-[var(--r-ctrl)] border px-2.5 py-1 text-[11px] font-medium transition-colors duration-150 {app.settings.autoUpdate
                ? 'border-[var(--invert-bg)] bg-[var(--invert-bg)] text-[var(--invert-ink)]'
                : 'border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
            >
              {app.settings.autoUpdate ? 'On' : 'Off'}
            </button>
          </div>
        </div>

        {#if app.settings.updateCheck}
          <div class="flex items-center justify-between gap-2 rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-[11px]">
            <span
              class="tabular min-w-0 truncate text-[var(--ink-secondary)]"
              title={app.settings.updateCheck.message ?? ''}
            >
              {#if app.settings.updateCheck.status === 'available'}
                v{app.settings.updateCheck.availableVersion}
              {:else if app.settings.updateCheck.status === 'up_to_date'}
                v{app.settings.updateCheck.currentVersion} · Current
              {:else if app.settings.updateCheck.status === 'unconfigured'}
                v{app.settings.updateCheck.currentVersion} · Unsigned build
              {:else if app.settings.updateCheck.status === 'offline'}
                Offline
              {:else}
                {app.settings.updateCheck.message ?? 'Error'}
              {/if}
            </span>
            {#if app.settings.updateCheck.status === 'available'}
              <button
                type="button"
                disabled={app.settings.updateInstalling}
                onclick={() => void app.settings.installUpdate()}
                class="shrink-0 rounded-[var(--r-ctrl)] bg-[var(--invert-bg)] px-2 py-0.5 text-[11px] font-semibold text-[var(--invert-ink)] hover:opacity-90 disabled:opacity-50"
              >
                {app.settings.updateInstalling ? 'Installing…' : 'Install'}
              </button>
            {/if}
          </div>
        {/if}
      </div>

      <!-- Microphone -->
      <div class="mb-3.5 flex flex-col gap-2 border-t border-[var(--border-subtle)] pt-3">
        <div class="flex items-center justify-between gap-2">
          <div class="text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
            Microphone
          </div>
          <button
            type="button"
            onclick={() => void app.settings.refreshMicDevices()}
            aria-label="Refresh microphones"
            class="flex h-6 w-6 shrink-0 items-center justify-center rounded-[var(--r-ctrl)] text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
          >
            <Icon name="refresh" size={12} />
          </button>
        </div>

        <select
          aria-label="Microphone device"
          value={app.settings.micDeviceId}
          onchange={(e) => app.settings.setMicDeviceId((e.currentTarget as HTMLSelectElement).value)}
          class="h-[30px] w-full min-w-0 truncate rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 text-[12px] text-[var(--ink-primary)]"
        >
          <option value="">System Default</option>
          {#each app.settings.micDevices as mic (mic.deviceId)}
            <option value={mic.deviceId}>{mic.label}</option>
          {/each}
        </select>

        <div class="grid grid-cols-16 gap-1 pt-0.5" aria-label="Microphone level">
          {#each Array.from({ length: METER_SEGMENTS }, (_, i) => i) as idx (idx)}
            {@const lit = micLevel * METER_SEGMENTS > idx}
            <div
              class="h-1.5 rounded-[1px] transition-colors duration-75 {lit
                ? 'bg-[var(--ink-primary)]'
                : 'border border-[var(--border-subtle)] bg-[var(--bg-surface)]'}"
            ></div>
          {/each}
        </div>
      </div>

      <!-- Storage -->
      <div class="mb-3.5 flex flex-col gap-2 border-t border-[var(--border-subtle)] pt-3">
        <div class="text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
          Storage
        </div>
        <label class="grid grid-cols-[76px_minmax(0,1fr)] items-center gap-2 text-[12px]">
          <span class="truncate text-[var(--ink-secondary)]">Snapshots</span>
          <input
            type="text"
            value={app.settings.snapshotDir}
            placeholder="Default (Pictures\SeeSeeTV)"
            onchange={(e) => updateStorageDir('snapshot', (e.currentTarget as HTMLInputElement).value)}
            class="h-[28px] min-w-0 w-full rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 text-[12px] text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)]"
          />
        </label>
        <label class="grid grid-cols-[76px_minmax(0,1fr)] items-center gap-2 text-[12px]">
          <span class="truncate text-[var(--ink-secondary)]">Recordings</span>
          <input
            type="text"
            value={app.settings.recordingDir}
            placeholder="Default (Videos\SeeSeeTV)"
            onchange={(e) => updateStorageDir('recording', (e.currentTarget as HTMLInputElement).value)}
            class="h-[28px] min-w-0 w-full rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 text-[12px] text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)]"
          />
        </label>
        {#if pathError}
          <div role="alert" class="text-[11px] text-[var(--status-warn)]">{pathError}</div>
        {/if}
        <label class="grid grid-cols-[76px_minmax(0,1fr)] items-center gap-2 text-[12px]">
          <span class="truncate text-[var(--ink-secondary)]">Template</span>
          <input
            type="text"
            value={app.settings.filenameTemplate}
            placeholder={'{camera}_{YYYY-MM-DD}_{HH-mm-ss}'}
            onchange={(e) => app.settings.setFilenameTemplate((e.currentTarget as HTMLInputElement).value)}
            class="tabular h-[28px] min-w-0 w-full rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 text-[12px] text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)]"
          />
        </label>
      </div>

      <!-- Shortcuts -->
      <div class="flex flex-col gap-2 border-t border-[var(--border-subtle)] pt-3">
        <div class="flex items-center justify-between gap-2">
          <div class="text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
            Shortcuts
          </div>
          <button
            type="button"
            onclick={() => {
              capturingAction = null;
              app.settings.resetKeybindings();
            }}
            class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 text-[11px] font-medium text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
          >
            Reset
          </button>
        </div>

        <div class="grid grid-cols-1 gap-x-3 gap-y-1.5 sm:grid-cols-2">
          {#each SHORTCUT_LABELS as item (item.action)}
            {@const capturing = capturingAction === item.action}
            <div class="flex min-w-0 items-center justify-between gap-1.5 text-[12px]">
              <span class="min-w-0 truncate text-[var(--ink-secondary)]" title={item.label}>
                {item.label}
              </span>
              <button
                type="button"
                aria-pressed={capturing}
                onclick={() => (capturingAction = capturing ? null : item.action)}
                class="tabular shrink-0 rounded-[var(--r-ctrl)] border px-1.5 py-0.5 text-[11px] transition-colors duration-150 {capturing
                  ? 'border-[var(--invert-bg)] bg-[var(--invert-bg)] text-[var(--invert-ink)]'
                  : 'border-[var(--border-strong)] bg-[var(--bg-surface)] text-[var(--ink-primary)] hover:bg-[var(--bg-hover)]'}"
              >
                {capturing ? 'Key…' : formatBinding(app.settings.keybindings[item.action])}
              </button>
            </div>
          {/each}
        </div>
      </div>
    </div>
  </div>
{/if}

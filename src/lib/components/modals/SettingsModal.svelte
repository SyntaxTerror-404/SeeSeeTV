<script lang="ts">
  import { app } from '../../stores/app.svelte';
  import type { ThemeMode } from '../../types';
  import Icon from '../icons/Icon.svelte';

  const THEMES: { id: ThemeMode; label: string }[] = [
    { id: 'dark', label: 'Dark' },
    { id: 'light', label: 'Light' },
    { id: 'system', label: 'System' }
  ];

  const SHORTCUTS: [string, string][] = [
    ['WASD / Arrows', 'PTZ Pan & Tilt'],
    ['+ / −', 'Optical / Digital Zoom'],
    ['1 – 4', 'Jump to Preset'],
    ['Space', 'Push-to-Talk'],
    ['Ctrl + S', 'Snapshot'],
    ['Ctrl + R', 'Record Clip'],
    ['[ / ]', 'Toggle Sidebar / Inspector'],
    ['Esc', 'Exit Focus / Modal']
  ];
</script>

{#if app.settingsOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    role="dialog"
    aria-modal="true"
    aria-label="Settings"
    tabindex="-1"
    onclick={(e) => {
      if (e.target === e.currentTarget) app.settingsOpen = false;
    }}
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-xs"
  >
    <div class="w-full max-w-[400px] rounded-[var(--r-panel)] border border-[var(--border-strong)] bg-[var(--bg-shell)] p-4">
      <div class="mb-3 flex items-center justify-between">
        <h2 class="text-[14px] font-semibold text-[var(--ink-primary)]">Settings</h2>
        <button
          type="button"
          onclick={() => (app.settingsOpen = false)}
          aria-label="Close"
          class="flex h-7 w-7 items-center justify-center rounded-[var(--r-ctrl)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
        >
          <Icon name="close" size={14} />
        </button>
      </div>

      <div class="mb-4 flex flex-col gap-2">
        <div class="text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
          Theme
        </div>
        <div class="grid grid-cols-3 gap-1.5">
          {#each THEMES as t (t.id)}
            {@const active = app.theme === t.id}
            <button
              type="button"
              aria-pressed={active}
              onclick={() => app.setTheme(t.id)}
              class="rounded-[var(--r-ctrl)] border py-1.5 text-[12px] font-medium transition-colors duration-150 {active
                ? 'border-[var(--invert-bg)] bg-[var(--invert-bg)] text-[var(--invert-ink)]'
                : 'border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
            >
              {t.label}
            </button>
          {/each}
        </div>
      </div>

      <div class="flex flex-col gap-2 border-t border-[var(--border-subtle)] pt-3">
        <div class="text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
          Shortcuts
        </div>
        <div class="flex flex-col gap-1.5">
          {#each SHORTCUTS as [key, action] (key)}
            <div class="flex items-center justify-between text-[12px]">
              <span class="text-[var(--ink-secondary)]">{action}</span>
              <kbd
                class="tabular rounded-[var(--r-ctrl)] border border-[var(--border-strong)] bg-[var(--bg-surface)] px-1.5 py-0.5 text-[11px] text-[var(--ink-primary)]"
              >
                {key}
              </kbd>
            </div>
          {/each}
        </div>
      </div>
    </div>
  </div>
{/if}

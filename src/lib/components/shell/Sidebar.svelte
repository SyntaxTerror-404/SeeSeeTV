<script lang="ts">
  import { app } from '../../stores/app.svelte';
  import type { LayoutMode } from '../../types';
  import Icon from '../icons/Icon.svelte';

  const LAYOUTS: { id: LayoutMode; label: string }[] = [
    { id: '1x1', label: '1×1' },
    { id: '1x2', label: '1×2' },
    { id: '2x2', label: '2×2' },
    { id: '3x3', label: '3×3' },
    { id: 'focus', label: 'Focus' }
  ];
</script>

{#if app.sidebarOpen}
  <aside
    class="flex w-[212px] shrink-0 flex-col justify-between border-r border-[var(--border-subtle)] bg-[var(--bg-shell)] p-2.5"
  >
    <div class="flex flex-col gap-1.5 overflow-y-auto">
      <div class="px-2 py-1 text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
        Cameras
      </div>

      <div class="flex flex-col gap-0.5">
        {#each app.cameras as cam (cam.id)}
          {@const active = cam.id === app.activeCameraId}
          <div
            class="group/row flex w-full items-center gap-1 rounded-[var(--r-ctrl)] transition-colors duration-150 {active
              ? 'bg-[var(--invert-bg)] text-[var(--invert-ink)]'
              : 'text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
          >
            <button
              type="button"
              onclick={() => app.selectCamera(cam.id)}
              class="flex min-w-0 flex-1 items-center justify-between gap-2 px-2 py-1.5 text-left text-[13px] font-medium"
            >
              <span class="flex min-w-0 items-center gap-2">
                <span
                  class="h-[7px] w-[7px] shrink-0 rounded-full"
                  style:background={cam.status === 'live'
                    ? 'var(--status-live)'
                    : cam.status === 'connecting' || cam.status === 'reconnecting'
                      ? 'var(--status-warn)'
                      : 'var(--status-offline)'}
                ></span>
                <span class="truncate">{cam.name}</span>
              </span>
              <span
                class="tabular shrink-0 text-[11px] {active
                  ? 'text-[var(--invert-ink)] opacity-80'
                  : 'text-[var(--ink-muted)]'}"
              >
                {cam.status === 'offline' || cam.status === 'auth_error' ? 'OFF' : cam.quality}
              </span>
            </button>

            <button
              type="button"
              onclick={() => void app.deleteCamera(cam.id)}
              aria-label="Delete {cam.name}"
              title="Delete {cam.name}"
              class="mr-1 flex h-5 w-5 shrink-0 items-center justify-center rounded-[var(--r-ctrl)] opacity-0 transition-opacity duration-150 group-hover/row:opacity-100 focus-visible:opacity-100 {active
                ? 'text-[var(--invert-ink)] hover:bg-current/15'
                : 'text-[var(--ink-muted)] hover:bg-[var(--bg-surface)] hover:text-[var(--ink-primary)]'}"
            >
              <Icon name="close" size={11} />
            </button>
          </div>
        {/each}
      </div>

      <button
        type="button"
        onclick={() => (app.addCameraOpen = true)}
        class="mt-1 flex items-center gap-2 rounded-[var(--r-ctrl)] border border-dashed border-[var(--border-strong)] px-2 py-1.5 text-[12px] font-medium text-[var(--ink-secondary)] transition-colors duration-150 hover:border-[var(--ink-primary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
      >
        <Icon name="plus" size={13} />
        <span>Add Camera</span>
      </button>
    </div>

    <div class="flex flex-col gap-2 border-t border-[var(--border-subtle)] pt-2.5">
      <div class="px-2 text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
        Layout
      </div>

      <div class="grid grid-cols-3 gap-1">
        {#each LAYOUTS as item (item.id)}
          {@const active = app.layout === item.id}
          <button
            type="button"
            aria-pressed={active}
            onclick={() => app.setLayout(item.id)}
            class="rounded-[var(--r-ctrl)] border px-1.5 py-1.5 text-center text-[12px] font-medium transition-colors duration-150 {active
              ? 'border-[var(--invert-bg)] bg-[var(--invert-bg)] text-[var(--invert-ink)]'
              : 'border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
          >
            {item.label}
          </button>
        {/each}
      </div>

      <button
        type="button"
        onclick={() => (app.settingsOpen = true)}
        class="flex items-center gap-2 rounded-[var(--r-ctrl)] px-2 py-1.5 text-[13px] font-medium text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
      >
        <Icon name="settings" size={13} />
        <span>Settings</span>
      </button>
    </div>
  </aside>
{/if}

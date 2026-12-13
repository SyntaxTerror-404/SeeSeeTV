<script lang="ts">
  import { app } from '../../stores/app.svelte';
  import type { IrMode } from '../../types';
  import Icon from '../icons/Icon.svelte';

  const IR_MODES: { id: IrMode; label: string }[] = [
    { id: 'auto', label: 'Auto' },
    { id: 'day', label: 'Day' },
    { id: 'night', label: 'Night' }
  ];
</script>

{#if app.inspectorOpen && app.activeCamera}
  {@const activeCamera = app.activeCamera}
  <aside
    class="flex w-[248px] shrink-0 flex-col gap-3 overflow-y-auto border-l border-[var(--border-subtle)] bg-[var(--bg-shell)] p-2.5"
  >
    <div class="grid grid-cols-2 gap-1" role="tablist" aria-label="Inspector sections">
      <button
        type="button"
        role="tab"
        aria-selected={app.inspectorTab === 'ptz'}
        onclick={() => (app.inspectorTab = 'ptz')}
        class="rounded-[var(--r-ctrl)] border px-2 py-1.5 text-[12px] font-medium transition-colors duration-150 {app.inspectorTab === 'ptz'
          ? 'border-[var(--invert-bg)] bg-[var(--invert-bg)] text-[var(--invert-ink)]'
          : 'border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
      >
        PTZ
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={app.inspectorTab === 'imaging'}
        onclick={() => (app.inspectorTab = 'imaging')}
        class="rounded-[var(--r-ctrl)] border px-2 py-1.5 text-[12px] font-medium transition-colors duration-150 {app.inspectorTab === 'imaging'
          ? 'border-[var(--invert-bg)] bg-[var(--invert-bg)] text-[var(--invert-ink)]'
          : 'border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
      >
        Imaging
      </button>
    </div>

    {#if app.inspectorTab === 'ptz'}
      <div class="flex flex-col gap-3">
        <div class="flex items-center justify-between gap-2.5 py-0.5">
          <div class="grid grid-cols-3 grid-rows-3 gap-1">
            <span></span>
            <button
              type="button"
              aria-label="Tilt Up"
              onpointerdown={() => app.nudgePtz(0, 1)}
              onpointerup={() => app.stopPtz()}
              class="flex h-[34px] w-[34px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] active:bg-[var(--invert-bg)] active:text-[var(--invert-ink)]"
            >
              <Icon name="up" size={13} />
            </button>
            <span></span>

            <button
              type="button"
              aria-label="Pan Left"
              onpointerdown={() => app.nudgePtz(1, 0)}
              onpointerup={() => app.stopPtz()}
              class="flex h-[34px] w-[34px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] active:bg-[var(--invert-bg)] active:text-[var(--invert-ink)]"
            >
              <Icon name="left" size={13} />
            </button>

            <button
              type="button"
              aria-label="Stop PTZ"
              onclick={() => app.stopPtz()}
              class="flex h-[34px] w-[34px] items-center justify-center rounded-full border border-[var(--border-strong)] bg-[var(--bg-shell)] text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] active:bg-[var(--invert-bg)] active:text-[var(--invert-ink)]"
            >
              <Icon name="stop" size={11} />
            </button>

            <button
              type="button"
              aria-label="Pan Right"
              onpointerdown={() => app.nudgePtz(-1, 0)}
              onpointerup={() => app.stopPtz()}
              class="flex h-[34px] w-[34px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] active:bg-[var(--invert-bg)] active:text-[var(--invert-ink)]"
            >
              <Icon name="right" size={13} />
            </button>

            <span></span>
            <button
              type="button"
              aria-label="Tilt Down"
              onpointerdown={() => app.nudgePtz(0, -1)}
              onpointerup={() => app.stopPtz()}
              class="flex h-[34px] w-[34px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] active:bg-[var(--invert-bg)] active:text-[var(--invert-ink)]"
            >
              <Icon name="down" size={13} />
            </button>
            <span></span>
          </div>

          <div class="flex flex-1 flex-col gap-1.5">
            <button
              type="button"
              aria-label="Zoom In"
              onclick={() => app.nudgePtz(0, 0, 1)}
              class="flex h-[36px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[14px] font-semibold text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] active:bg-[var(--invert-bg)] active:text-[var(--invert-ink)]"
            >
              +
            </button>
            <button
              type="button"
              aria-label="Zoom Out"
              onclick={() => app.nudgePtz(0, 0, -1)}
              class="flex h-[36px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[14px] font-semibold text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] active:bg-[var(--invert-bg)] active:text-[var(--invert-ink)]"
            >
              −
            </button>
          </div>
        </div>

        <label class="flex flex-col gap-1.5">
          <span class="flex items-center justify-between text-[12px] text-[var(--ink-secondary)]">
            <span>Speed</span>
            <span class="tabular text-[11px] text-[var(--ink-muted)]">{app.ptzSpeed}%</span>
          </span>
          <input
            type="range"
            min="10"
            max="100"
            bind:value={app.ptzSpeed}
            class="noir-range"
          />
        </label>

        <div class="text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
          Presets
        </div>

        <div class="grid grid-cols-2 gap-1.5">
          {#each activeCamera.presets as preset (preset.id)}
            {@const active = activeCamera.activePresetId === preset.id}
            <button
              type="button"
              aria-pressed={active}
              onclick={() => app.gotoPreset(preset.id)}
              class="flex items-center justify-between rounded-[var(--r-ctrl)] border px-2 py-1.5 text-[12px] font-medium transition-colors duration-150 {active
                ? 'border-[var(--invert-bg)] bg-[var(--invert-bg)] text-[var(--invert-ink)]'
                : 'border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
            >
              <span class="truncate">{preset.name}</span>
              <span
                class="tabular rounded-[var(--r-ctrl)] border px-1.5 py-0.5 text-[11px] {active
                  ? 'border-current text-[var(--invert-ink)] opacity-80'
                  : 'border-[var(--border-strong)] text-[var(--ink-muted)]'}"
              >
                {preset.hotkey}
              </span>
            </button>
          {/each}
        </div>

        <button
          type="button"
          aria-pressed={app.patrolActive}
          onclick={() => app.togglePatrol()}
          class="flex w-full items-center justify-between rounded-[var(--r-ctrl)] border px-2.5 py-2 text-[12px] font-medium transition-colors duration-150 {app.patrolActive
            ? 'border-[var(--invert-bg)] bg-[var(--invert-bg)] text-[var(--invert-ink)]'
            : 'border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-primary)] hover:bg-[var(--bg-hover)]'}"
        >
          <span>Patrol Tour</span>
          <span
            class="tabular text-[11px] {app.patrolActive
              ? 'text-[var(--invert-ink)] opacity-80'
              : 'text-[var(--ink-muted)]'}"
          >
            {app.patrolActive ? 'Running' : 'Off'}
          </span>
        </button>
      </div>
    {:else}
      <div class="flex flex-col gap-3">
        <div class="text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
          IR Cut Filter
        </div>

        <div class="grid grid-cols-3 gap-1">
          {#each IR_MODES as ir (ir.id)}
            {@const active = activeCamera.imaging.ir === ir.id}
            <button
              type="button"
              aria-pressed={active}
              onclick={() => app.setIrMode(ir.id)}
              class="rounded-[var(--r-ctrl)] border py-1.5 text-[12px] font-medium transition-colors duration-150 {active
                ? 'border-[var(--invert-bg)] bg-[var(--invert-bg)] text-[var(--invert-ink)]'
                : 'border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
            >
              {ir.label}
            </button>
          {/each}
        </div>

        <label class="flex flex-col gap-1.5">
          <span class="flex items-center justify-between text-[12px] text-[var(--ink-secondary)]">
            <span>Brightness</span>
            <span class="tabular text-[11px] text-[var(--ink-muted)]">{activeCamera.imaging.brightness}</span>
          </span>
          <input
            type="range"
            min="0"
            max="100"
            value={activeCamera.imaging.brightness}
            oninput={(e) => app.updateImaging('brightness', Number(e.currentTarget.value))}
            class="noir-range"
          />
        </label>

        <label class="flex flex-col gap-1.5">
          <span class="flex items-center justify-between text-[12px] text-[var(--ink-secondary)]">
            <span>Contrast</span>
            <span class="tabular text-[11px] text-[var(--ink-muted)]">{activeCamera.imaging.contrast}</span>
          </span>
          <input
            type="range"
            min="0"
            max="100"
            value={activeCamera.imaging.contrast}
            oninput={(e) => app.updateImaging('contrast', Number(e.currentTarget.value))}
            class="noir-range"
          />
        </label>

        <label class="flex flex-col gap-1.5">
          <span class="flex items-center justify-between text-[12px] text-[var(--ink-secondary)]">
            <span>Saturation</span>
            <span class="tabular text-[11px] text-[var(--ink-muted)]">{activeCamera.imaging.saturation}</span>
          </span>
          <input
            type="range"
            min="0"
            max="100"
            value={activeCamera.imaging.saturation}
            oninput={(e) => app.updateImaging('saturation', Number(e.currentTarget.value))}
            class="noir-range"
          />
        </label>

        <label class="flex flex-col gap-1.5">
          <span class="flex items-center justify-between text-[12px] text-[var(--ink-secondary)]">
            <span>Sharpness</span>
            <span class="tabular text-[11px] text-[var(--ink-muted)]">{activeCamera.imaging.sharpness}</span>
          </span>
          <input
            type="range"
            min="0"
            max="100"
            value={activeCamera.imaging.sharpness}
            oninput={(e) => app.updateImaging('sharpness', Number(e.currentTarget.value))}
            class="noir-range"
          />
        </label>

        <button
          type="button"
          onclick={() => app.resetImaging()}
          class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-[12px] font-medium text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
        >
          Reset Defaults
        </button>

        <div class="grid grid-cols-2 gap-1.5 border-t border-[var(--border-subtle)] pt-2">
          <button
            type="button"
            class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1.5 text-[12px] font-medium text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
          >
            Sync Clock
          </button>
          <button
            type="button"
            class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1.5 text-[12px] font-medium text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
          >
            Reboot
          </button>
        </div>
      </div>
    {/if}
  </aside>
{/if}

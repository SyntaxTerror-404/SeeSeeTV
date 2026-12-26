<script lang="ts">
  import { isTauri } from '../../ipc/client';
  import type { PtzTourStepDto } from '../../ipc/types';
  import { app } from '../../stores/app.svelte';
  import type { IrMode } from '../../types';
  import Icon from '../icons/Icon.svelte';

  const runningInTauri = isTauri();

  const IR_MODES: { id: IrMode; label: string }[] = [
    { id: 'auto', label: 'Auto' },
    { id: 'day', label: 'Day' },
    { id: 'night', label: 'Night' }
  ];

  // Pointer PTZ hold tracking (NO setPointerCapture so pointerleave stops immediately)
  let pointerMoving = $state<boolean>(false);

  function handlePtzPointerDown(e: PointerEvent, pan: number, tilt: number, zoom = 0) {
    if (e.button !== 0) return;
    pointerMoving = true;
    app.ptz.startPtzMove(pan, tilt, zoom);
  }

  function handlePtzPointerStop() {
    if (!pointerMoving) return;
    pointerMoving = false;
    app.ptz.stopPtz();
  }

  // Inline Preset Save state
  let presetFormOpen = $state<boolean>(false);
  let newPresetName = $state<string>('');
  let newPresetHotkey = $state<string>('');

  function openPresetForm() {
    const cam = app.activeCamera;
    if (!cam) return;
    const used = new Set(cam.presets.map((p) => p.hotkey).filter((h): h is number => h !== null));
    const free = [1, 2, 3, 4, 5, 6, 7, 8, 9].find((n) => !used.has(n));
    newPresetName = `Preset ${cam.presets.length + 1}`;
    newPresetHotkey = free ? String(free) : '';
    presetFormOpen = true;
  }

  async function submitPresetForm(e: SubmitEvent) {
    e.preventDefault();
    const trimmed = newPresetName.trim();
    if (!trimmed) return;
    const hotkey = newPresetHotkey ? Number(newPresetHotkey) : null;
    try {
      await app.ptz.savePreset(trimmed, hotkey);
      presetFormOpen = false;
    } catch {
      // Error surfaced on app.ptz.ptzError
    }
  }

  // Inline Patrol Tour Builder state
  let tourBuilderOpen = $state<boolean>(false);
  let draftSteps = $state<PtzTourStepDto[]>([]);
  let draftPresetId = $state<string>('');
  let draftDwellSecs = $state<number>(8);

  let lastDrawerCamId = '';
  $effect(() => {
    const camId = app.activeCamera?.id ?? '';
    if (camId !== lastDrawerCamId) {
      lastDrawerCamId = camId;
      presetFormOpen = false;
      tourBuilderOpen = false;
    }
  });

  function toggleTourBuilder() {
    if (tourBuilderOpen) {
      tourBuilderOpen = false;
      return;
    }
    const cam = app.activeCamera;
    if (!cam) return;
    const existing = cam.tours?.[0];
    draftSteps = existing?.steps?.length
      ? existing.steps.map((s) => ({ ...s }))
      : cam.presets.map((p) => ({ presetId: p.id, dwellSecs: 8, speed: 0.6 }));
    draftPresetId = cam.presets[0]?.id ?? '';
    draftDwellSecs = 8;
    tourBuilderOpen = true;
  }

  function addDraftStep() {
    if (!draftPresetId) return;
    const dwell = Math.max(3, Math.min(300, Math.round(draftDwellSecs) || 8));
    draftSteps = [...draftSteps, { presetId: draftPresetId, dwellSecs: dwell, speed: 0.6 }];
  }

  function removeDraftStep(index: number) {
    draftSteps = draftSteps.filter((_, i) => i !== index);
  }

  async function saveDraftTour() {
    if (draftSteps.length === 0) return;
    const existing = app.activeCamera?.tours?.[0];
    app.ptz.ptzError = null;
    try {
      await app.ptz.saveTour(existing?.name ?? 'Patrol', draftSteps, existing?.id);
      tourBuilderOpen = false;
    } catch (err) {
      app.ptz.ptzError = err instanceof Error ? err.message : String(err);
    }
  }

  function presetNameById(presetId: string): string {
    return app.activeCamera?.presets.find((p) => p.id === presetId)?.name ?? presetId;
  }
</script>

<svelte:window onpointerup={handlePtzPointerStop} onpointercancel={handlePtzPointerStop} />

{#if app.inspectorOpen && app.activeCamera}
  {@const activeCamera = app.activeCamera}
  {@const ptzDisabled = runningInTauri && !activeCamera.hasPtz}
  <aside
    class="flex w-[248px] shrink-0 flex-col gap-3 overflow-y-auto border-l border-[var(--border-subtle)] bg-[var(--bg-shell)] p-2.5"
  >
    <div class="grid grid-cols-2 gap-1" role="tablist" aria-label="Inspector sections">
      <button
        type="button"
        role="tab"
        aria-selected={app.inspectorTab === 'ptz'}
        onclick={() => app.setInspectorTab('ptz')}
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
        onclick={() => app.setInspectorTab('imaging')}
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
              disabled={ptzDisabled}
              aria-label="Tilt Up"
              onpointerdown={(e) => handlePtzPointerDown(e, 0, 1)}
              onpointerup={handlePtzPointerStop}
              onpointerleave={handlePtzPointerStop}
              onpointercancel={handlePtzPointerStop}
              class="flex h-[34px] w-[34px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] active:bg-[var(--invert-bg)] active:text-[var(--invert-ink)] disabled:opacity-40"
            >
              <Icon name="up" size={13} />
            </button>
            <span></span>

            <button
              type="button"
              disabled={ptzDisabled}
              aria-label="Pan Left"
              onpointerdown={(e) => handlePtzPointerDown(e, -1, 0)}
              onpointerup={handlePtzPointerStop}
              onpointerleave={handlePtzPointerStop}
              onpointercancel={handlePtzPointerStop}
              class="flex h-[34px] w-[34px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] active:bg-[var(--invert-bg)] active:text-[var(--invert-ink)] disabled:opacity-40"
            >
              <Icon name="left" size={13} />
            </button>

            <button
              type="button"
              disabled={ptzDisabled}
              aria-label="Stop PTZ"
              onclick={() => app.ptz.stopPtz()}
              class="flex h-[34px] w-[34px] items-center justify-center rounded-full border border-[var(--border-strong)] bg-[var(--bg-shell)] text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] active:bg-[var(--invert-bg)] active:text-[var(--invert-ink)] disabled:opacity-40"
            >
              <Icon name="stop" size={11} />
            </button>

            <button
              type="button"
              disabled={ptzDisabled}
              aria-label="Pan Right"
              onpointerdown={(e) => handlePtzPointerDown(e, 1, 0)}
              onpointerup={handlePtzPointerStop}
              onpointerleave={handlePtzPointerStop}
              onpointercancel={handlePtzPointerStop}
              class="flex h-[34px] w-[34px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] active:bg-[var(--invert-bg)] active:text-[var(--invert-ink)] disabled:opacity-40"
            >
              <Icon name="right" size={13} />
            </button>

            <span></span>
            <button
              type="button"
              disabled={ptzDisabled}
              aria-label="Tilt Down"
              onpointerdown={(e) => handlePtzPointerDown(e, 0, -1)}
              onpointerup={handlePtzPointerStop}
              onpointerleave={handlePtzPointerStop}
              onpointercancel={handlePtzPointerStop}
              class="flex h-[34px] w-[34px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] active:bg-[var(--invert-bg)] active:text-[var(--invert-ink)] disabled:opacity-40"
            >
              <Icon name="down" size={13} />
            </button>
            <span></span>
          </div>

          <div class="flex flex-1 flex-col gap-1.5">
            <button
              type="button"
              disabled={ptzDisabled}
              aria-label="Zoom In"
              onpointerdown={(e) => handlePtzPointerDown(e, 0, 0, 1)}
              onpointerup={handlePtzPointerStop}
              onpointerleave={handlePtzPointerStop}
              onpointercancel={handlePtzPointerStop}
              class="flex h-[36px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[14px] font-semibold text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] active:bg-[var(--invert-bg)] active:text-[var(--invert-ink)] disabled:opacity-40"
            >
              +
            </button>
            <button
              type="button"
              disabled={ptzDisabled}
              aria-label="Zoom Out"
              onpointerdown={(e) => handlePtzPointerDown(e, 0, 0, -1)}
              onpointerup={handlePtzPointerStop}
              onpointerleave={handlePtzPointerStop}
              onpointercancel={handlePtzPointerStop}
              class="flex h-[36px] items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[14px] font-semibold text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] active:bg-[var(--invert-bg)] active:text-[var(--invert-ink)] disabled:opacity-40"
            >
              −
            </button>
          </div>
        </div>

        <label class="flex flex-col gap-1.5">
          <span class="flex items-center justify-between text-[12px] text-[var(--ink-secondary)]">
            <span>Speed</span>
            <span class="tabular text-[11px] text-[var(--ink-muted)]">{app.ptz.ptzSpeed}%</span>
          </span>
          <input
            type="range"
            min="10"
            max="100"
            bind:value={app.ptz.ptzSpeed}
            class="noir-range"
          />
        </label>

        <div class="flex items-center justify-between">
          <span class="text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
            Presets
          </span>
          <div class="flex items-center gap-1">
            {#if runningInTauri}
              <button
                type="button"
                disabled={ptzDisabled || app.ptz.ptzBusy}
                onclick={() => void app.ptz.syncPresets()}
                aria-label="Sync Presets"
                title="Sync Presets"
                class="flex h-6 w-6 items-center justify-center rounded-[var(--r-ctrl)] text-[var(--ink-muted)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] disabled:opacity-40"
              >
                <Icon name="refresh" size={11} />
              </button>
            {/if}
            <button
              type="button"
              disabled={ptzDisabled}
              onclick={openPresetForm}
              aria-label="Add Preset"
              title="Add Preset"
              class="flex h-6 w-6 items-center justify-center rounded-[var(--r-ctrl)] text-[var(--ink-muted)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] disabled:opacity-40"
            >
              <Icon name="plus" size={12} />
            </button>
          </div>
        </div>

        {#if presetFormOpen}
          <form
            onsubmit={(e) => void submitPresetForm(e)}
            class="flex flex-col gap-1.5 rounded-[var(--r-panel)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-2"
          >
            <input
              type="text"
              bind:value={newPresetName}
              placeholder="Preset name"
              aria-label="Preset name"
              class="w-full rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-shell)] px-2 py-1 text-[12px] text-[var(--ink-primary)] outline-none focus:border-[var(--ink-primary)]"
            />
            <div class="flex items-center gap-1.5">
              <select
                bind:value={newPresetHotkey}
                aria-label="Preset hotkey"
                class="tabular rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-shell)] px-1.5 py-1 text-[11px] text-[var(--ink-primary)]"
              >
                <option value="">—</option>
                {#each [1, 2, 3, 4, 5, 6, 7, 8, 9] as num (num)}
                  <option value={String(num)}>{num}</option>
                {/each}
              </select>
              <button
                type="submit"
                disabled={app.ptz.ptzBusy}
                class="flex-1 rounded-[var(--r-ctrl)] bg-[var(--invert-bg)] px-2 py-1 text-[11px] font-semibold text-[var(--invert-ink)] hover:opacity-90 disabled:opacity-40"
              >
                Save
              </button>
              <button
                type="button"
                onclick={() => (presetFormOpen = false)}
                class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] px-2 py-1 text-[11px] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)]"
              >
                Cancel
              </button>
            </div>
          </form>
        {/if}

        <div class="grid grid-cols-2 gap-1.5">
          {#each activeCamera.presets as preset (preset.id)}
            {@const active = activeCamera.activePresetId === preset.id}
            <div
              class="group/preset flex min-w-0 items-center rounded-[var(--r-ctrl)] border transition-colors duration-150 {active
                ? 'border-[var(--invert-bg)] bg-[var(--invert-bg)] text-[var(--invert-ink)]'
                : 'border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'}"
            >
              <button
                type="button"
                onclick={() => void app.ptz.gotoPreset(preset.id)}
                class="flex min-w-0 flex-1 items-center justify-between gap-1.5 px-2 py-1.5 text-left text-[12px] font-medium"
              >
                <span class="min-w-0 truncate" title={preset.name}>{preset.name}</span>
                {#if preset.hotkey !== null}
                  <span
                    class="tabular shrink-0 rounded-[var(--r-ctrl)] border px-1.5 py-0.5 text-[11px] {active
                      ? 'border-current text-[var(--invert-ink)] opacity-80'
                      : 'border-[var(--border-strong)] text-[var(--ink-muted)]'}"
                  >
                    {preset.hotkey}
                  </span>
                {/if}
              </button>
              <button
                type="button"
                onclick={() => void app.ptz.removePreset(preset.id)}
                aria-label="Remove preset {preset.name}"
                title="Remove preset {preset.name}"
                class="mr-1 flex h-6 w-6 shrink-0 items-center justify-center rounded-[var(--r-ctrl)] opacity-0 transition-opacity duration-150 group-hover/preset:opacity-100 focus-visible:opacity-100 {active
                  ? 'text-[var(--invert-ink)] hover:bg-current/15'
                  : 'text-[var(--ink-muted)] hover:bg-[var(--bg-shell)] hover:text-[var(--ink-primary)]'}"
              >
                <Icon name="close" size={11} />
              </button>
            </div>
          {/each}
        </div>

        <div class="flex items-center gap-1.5">
          <button
            type="button"
            disabled={ptzDisabled || activeCamera.presets.length === 0}
            aria-pressed={app.ptz.patrolActive}
            onclick={() => void app.ptz.togglePatrol()}
            class="flex flex-1 items-center justify-between rounded-[var(--r-ctrl)] border px-2.5 py-2 text-[12px] font-medium transition-colors duration-150 disabled:opacity-40 {app.ptz.patrolActive
              ? 'border-[var(--invert-bg)] bg-[var(--invert-bg)] text-[var(--invert-ink)]'
              : 'border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-primary)] hover:bg-[var(--bg-hover)]'}"
          >
            <span>Patrol Tour</span>
            <span
              class="tabular text-[11px] {app.ptz.patrolActive
                ? 'text-[var(--invert-ink)] opacity-80'
                : 'text-[var(--ink-muted)]'}"
            >
              {app.ptz.patrolActive ? 'Running' : 'Off'}
            </span>
          </button>
          <button
            type="button"
            disabled={ptzDisabled || activeCamera.presets.length === 0}
            aria-label="Configure Patrol Tour"
            title="Configure Patrol Tour"
            onclick={toggleTourBuilder}
            class="flex h-[34px] w-[34px] shrink-0 items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] disabled:opacity-40"
          >
            <Icon name="sliders" size={13} />
          </button>
        </div>

        {#if tourBuilderOpen}
          <div class="flex flex-col gap-2 rounded-[var(--r-panel)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-2">
            <div class="flex flex-col gap-1">
              {#each draftSteps as step, idx (idx)}
                <div class="flex items-center justify-between gap-1.5 rounded-[var(--r-ctrl)] bg-[var(--bg-shell)] px-2 py-1 text-[11px]">
                  <span class="min-w-0 flex-1 truncate text-[var(--ink-primary)]">
                    {presetNameById(step.presetId)}
                  </span>
                  <span class="tabular shrink-0 text-[var(--ink-muted)]">{step.dwellSecs}s</span>
                  <button
                    type="button"
                    aria-label="Remove tour step"
                    onclick={() => removeDraftStep(idx)}
                    class="flex h-6 w-6 shrink-0 items-center justify-center text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
                  >
                    <Icon name="close" size={11} />
                  </button>
                </div>
              {/each}
            </div>

            <div class="flex items-center gap-1">
              <select
                bind:value={draftPresetId}
                aria-label="Tour preset"
                class="min-w-0 flex-1 rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-shell)] px-1.5 py-1 text-[11px] text-[var(--ink-primary)]"
              >
                {#each activeCamera.presets as preset (preset.id)}
                  <option value={preset.id}>{preset.name}</option>
                {/each}
              </select>
              <input
                type="number"
                min="3"
                max="300"
                bind:value={draftDwellSecs}
                aria-label="Dwell seconds"
                class="tabular w-12 rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-shell)] px-1.5 py-1 text-[11px] text-[var(--ink-primary)]"
              />
              <button
                type="button"
                aria-label="Add tour step"
                onclick={addDraftStep}
                class="flex h-6 w-6 shrink-0 items-center justify-center rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-shell)] text-[var(--ink-primary)] hover:bg-[var(--bg-hover)]"
              >
                <Icon name="plus" size={11} />
              </button>
            </div>

            <div class="flex items-center gap-1.5">
              <button
                type="button"
                disabled={draftSteps.length === 0}
                onclick={() => void saveDraftTour()}
                class="flex-1 rounded-[var(--r-ctrl)] bg-[var(--invert-bg)] px-2 py-1 text-[11px] font-semibold text-[var(--invert-ink)] hover:opacity-90 disabled:opacity-40"
              >
                Save Tour
              </button>
              {#if activeCamera.tours && activeCamera.tours.length > 0}
                {@const existingTourId = activeCamera.tours[0].id}
                <button
                  type="button"
                  onclick={() => {
                    app.ptz.ptzError = null;
                    void app.ptz
                      .deleteTour(existingTourId)
                      .then(() => {
                        tourBuilderOpen = false;
                      })
                      .catch((err) => {
                        app.ptz.ptzError = err instanceof Error ? err.message : String(err);
                      });
                  }}
                  class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] px-2 py-1 text-[11px] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
                >
                  Delete
                </button>
              {/if}
              <button
                type="button"
                onclick={() => (tourBuilderOpen = false)}
                class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] px-2 py-1 text-[11px] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)]"
              >
                Cancel
              </button>
            </div>
          </div>
        {/if}

        {#if app.ptz.ptzError}
          <div class="truncate text-[11px] text-[var(--status-warn)]" title={app.ptz.ptzError}>
            {app.ptz.ptzError}
          </div>
        {/if}
      </div>
    {:else}
      {@const onvifUnavailable = runningInTauri && !activeCamera.xaddr}
      {@const devInfo = app.ptz.deviceInfoByCamera[activeCamera.id]}
      <div class="flex flex-col gap-3">
        <div class="text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
          IR Cut Filter
        </div>

        <div class="grid grid-cols-3 gap-1">
          {#each IR_MODES as ir (ir.id)}
            {@const active = activeCamera.imaging.ir === ir.id}
            <button
              type="button"
              disabled={onvifUnavailable}
              aria-pressed={active}
              onclick={() => app.ptz.setIrMode(ir.id)}
              class="rounded-[var(--r-ctrl)] border py-1.5 text-[12px] font-medium transition-colors duration-150 disabled:opacity-40 {active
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
            disabled={onvifUnavailable}
            value={activeCamera.imaging.brightness}
            oninput={(e) => app.ptz.updateImaging('brightness', Number(e.currentTarget.value))}
            class="noir-range disabled:opacity-40"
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
            disabled={onvifUnavailable}
            value={activeCamera.imaging.contrast}
            oninput={(e) => app.ptz.updateImaging('contrast', Number(e.currentTarget.value))}
            class="noir-range disabled:opacity-40"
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
            disabled={onvifUnavailable}
            value={activeCamera.imaging.saturation}
            oninput={(e) => app.ptz.updateImaging('saturation', Number(e.currentTarget.value))}
            class="noir-range disabled:opacity-40"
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
            disabled={onvifUnavailable}
            value={activeCamera.imaging.sharpness}
            oninput={(e) => app.ptz.updateImaging('sharpness', Number(e.currentTarget.value))}
            class="noir-range disabled:opacity-40"
          />
        </label>

        <button
          type="button"
          disabled={onvifUnavailable || app.ptz.imagingBusy}
          onclick={() => void app.ptz.resetImaging()}
          class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-[12px] font-medium text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] disabled:opacity-40"
        >
          Reset Defaults
        </button>

        <div class="flex flex-col gap-1.5 border-t border-[var(--border-subtle)] pt-2.5">
          <div class="text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
            Device
          </div>
          <div class="grid grid-cols-[64px_1fr] gap-x-2 gap-y-1 text-[11px]">
            <span class="text-[var(--ink-muted)]">Model</span>
            <span class="tabular min-w-0 truncate text-right text-[var(--ink-primary)]" title={devInfo?.model || '—'}>
              {devInfo?.model || (runningInTauri || !import.meta.env.DEV ? '—' : 'Mock Cam')}
            </span>
            <span class="text-[var(--ink-muted)]">Firmware</span>
            <span class="tabular min-w-0 truncate text-right text-[var(--ink-primary)]" title={devInfo?.firmwareVersion || '—'}>
              {devInfo?.firmwareVersion || '—'}
            </span>
            <span class="text-[var(--ink-muted)]">Serial</span>
            <span class="tabular min-w-0 truncate text-right text-[var(--ink-primary)]" title={devInfo?.serialNumber || '—'}>
              {devInfo?.serialNumber || '—'}
            </span>
            <span class="text-[var(--ink-muted)]">IP</span>
            <span class="tabular min-w-0 truncate text-right text-[var(--ink-primary)]" title={activeCamera.ip}>
              {activeCamera.ip}
            </span>
          </div>
        </div>

        {#if app.ptz.rebootConfirming}
          <div class="grid grid-cols-2 gap-1.5 border-t border-[var(--border-subtle)] pt-2">
            <button
              type="button"
              onclick={() => void app.ptz.rebootCamera()}
              class="rounded-[var(--r-ctrl)] bg-[var(--status-rec)] px-2 py-1.5 text-[12px] font-semibold text-white transition-opacity duration-150 hover:opacity-90"
            >
              Confirm
            </button>
            <button
              type="button"
              onclick={() => (app.ptz.rebootConfirming = false)}
              class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1.5 text-[12px] font-medium text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
            >
              Cancel
            </button>
          </div>
        {:else}
          <div class="grid grid-cols-2 gap-1.5 border-t border-[var(--border-subtle)] pt-2">
            <button
              type="button"
              disabled={onvifUnavailable}
              onclick={() => void app.ptz.syncCameraClock()}
              class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1.5 text-[12px] font-medium text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] disabled:opacity-40"
            >
              {app.ptz.clockSyncFeedback ?? 'Sync Clock'}
            </button>
            <button
              type="button"
              disabled={onvifUnavailable}
              onclick={() => (app.ptz.rebootConfirming = true)}
              class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1.5 text-[12px] font-medium text-[var(--ink-secondary)] transition-colors duration-150 hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] disabled:opacity-40"
            >
              {app.ptz.rebootFeedback ?? 'Reboot'}
            </button>
          </div>
        {/if}

        {#if app.ptz.imagingError}
          <div class="truncate text-[11px] text-[var(--status-warn)]" title={app.ptz.imagingError}>
            {app.ptz.imagingError}
          </div>
        {/if}
      </div>
    {/if}
  </aside>
{/if}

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

  let listEl: HTMLDivElement | undefined = $state();
  let dragSourceId = $state<string | null>(null);
  let dragOverIdx = $state<number | null>(null);
  let dragActive = $state<boolean>(false);
  let dragPointerId: number | null = null;
  let dragStartY = 0;
  let suppressNextClick = false;

  function computeDropIndex(clientY: number): number | null {
    if (!listEl) return null;
    const rows = Array.from(listEl.querySelectorAll<HTMLElement>('[data-cam-row]'));
    for (let i = 0; i < rows.length; i += 1) {
      const rect = rows[i].getBoundingClientRect();
      if (clientY < rect.top + rect.height / 2) {
        return i;
      }
    }
    return rows.length;
  }

  function handleRowPointerDown(e: PointerEvent, camId: string) {
    if (e.button !== 0 || app.cameras.length < 2) return;
    if ((e.target as HTMLElement | null)?.closest('[data-delete-btn]')) return;
    dragSourceId = camId;
    dragPointerId = e.pointerId;
    dragStartY = e.clientY;
    dragActive = false;
    dragOverIdx = null;
  }

  function handleWindowPointerMove(e: PointerEvent) {
    if (!dragSourceId || e.pointerId !== dragPointerId) return;
    if (!dragActive && Math.abs(e.clientY - dragStartY) > 5) {
      dragActive = true;
    }
    if (dragActive) {
      dragOverIdx = computeDropIndex(e.clientY);
    }
  }

  function resetPointerDrag() {
    dragSourceId = null;
    dragPointerId = null;
    dragActive = false;
    dragOverIdx = null;
  }

  function finishPointerDrag(e: PointerEvent) {
    if (!dragSourceId || e.pointerId !== dragPointerId) return;
    const sourceId = dragSourceId;
    const targetIdx = dragOverIdx;
    const wasActive = dragActive;

    resetPointerDrag();

    if (!wasActive || targetIdx === null) return;
    suppressNextClick = true;

    const currentIds = app.cameras.map((c) => c.id);
    const fromIdx = currentIds.indexOf(sourceId);
    if (fromIdx < 0) return;
    const nextIds = currentIds.filter((id) => id !== sourceId);
    const insertAt = targetIdx > fromIdx ? targetIdx - 1 : targetIdx;
    nextIds.splice(Math.max(0, Math.min(nextIds.length, insertAt)), 0, sourceId);

    if (nextIds.some((id, idx) => id !== currentIds[idx])) {
      void app.reorderCameras(nextIds).catch((err) => {
        app.capture.captureError = err instanceof Error ? err.message : String(err);
      });
    }
  }

  function handleRowKeydown(e: KeyboardEvent, index: number) {
    if (!e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return;
    e.preventDefault();
    e.stopPropagation();
    const targetIdx = e.key === 'ArrowUp' ? index - 1 : index + 1;
    if (targetIdx < 0 || targetIdx >= app.cameras.length) return;
    const nextIds = app.cameras.map((c) => c.id);
    const [moved] = nextIds.splice(index, 1);
    nextIds.splice(targetIdx, 0, moved);
    void app.reorderCameras(nextIds).catch((err) => {
      app.capture.captureError = err instanceof Error ? err.message : String(err);
    });
  }
</script>

<svelte:window
  onpointermove={handleWindowPointerMove}
  onpointerup={finishPointerDrag}
  onpointercancel={finishPointerDrag}
  onblur={resetPointerDrag}
/>

{#if app.sidebarOpen}
  <aside
    class="flex w-[212px] min-h-0 shrink-0 flex-col justify-between gap-2 border-r border-[var(--border-subtle)] bg-[var(--bg-shell)] p-2.5"
  >
    <div class="flex min-h-0 flex-1 flex-col gap-1.5 overflow-y-auto">
      <div class="px-2 py-1 text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
        Cameras
      </div>

      <div bind:this={listEl} class="flex flex-col gap-0.5">
        {#each app.cameras as cam, idx (cam.id)}
          {@const active = cam.id === app.activeCameraId}
          {@const isDraggingThis = dragActive && dragSourceId === cam.id}
          {#if dragActive && dragOverIdx === idx}
            <div class="h-0.5 w-full bg-[var(--ink-primary)]"></div>
          {/if}
          <div
            data-cam-row
            class="group/row flex w-full items-center gap-1 rounded-[var(--r-ctrl)] transition-colors duration-150 {active
              ? 'bg-[var(--invert-bg)] text-[var(--invert-ink)]'
              : 'text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]'} {isDraggingThis
              ? 'opacity-50'
              : ''}"
          >
            <button
              type="button"
              onpointerdown={(e) => handleRowPointerDown(e, cam.id)}
              onclick={() => {
                if (suppressNextClick) {
                  suppressNextClick = false;
                  return;
                }
                app.selectCamera(cam.id);
              }}
              onkeydown={(e) => handleRowKeydown(e, idx)}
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
                <span class="truncate" title={cam.name}>{cam.name}</span>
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
              data-delete-btn
              onclick={() =>
                void app.deleteCamera(cam.id).catch((err) => {
                  app.capture.captureError = err instanceof Error ? err.message : String(err);
                })}
              aria-label="Delete {cam.name}"
              title="Delete {cam.name}"
              class="mr-1 flex h-6 w-6 shrink-0 items-center justify-center rounded-[var(--r-ctrl)] opacity-0 transition-opacity duration-150 group-hover/row:opacity-100 focus-visible:opacity-100 {active
                ? 'text-[var(--invert-ink)] hover:bg-current/15'
                : 'text-[var(--ink-muted)] hover:bg-[var(--bg-surface)] hover:text-[var(--ink-primary)]'}"
            >
              <Icon name="close" size={11} />
            </button>
          </div>
        {/each}
        {#if dragActive && dragOverIdx === app.cameras.length}
          <div class="h-0.5 w-full bg-[var(--ink-primary)]"></div>
        {/if}
      </div>

      <button
        type="button"
        onclick={() => (app.addCameraOpen = true)}
        class="mt-1 flex shrink-0 items-center gap-2 rounded-[var(--r-ctrl)] border border-dashed border-[var(--border-strong)] px-2 py-1.5 text-[12px] font-medium text-[var(--ink-secondary)] transition-colors duration-150 hover:border-[var(--ink-primary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
      >
        <Icon name="plus" size={13} />
        <span>Add Camera</span>
      </button>
    </div>

    <div class="flex shrink-0 flex-col gap-2 border-t border-[var(--border-subtle)] pt-2.5">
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

<script lang="ts">
  import { app, MOCK_DISCOVERED } from '../../stores/app.svelte';
  import Icon from '../icons/Icon.svelte';

  let name = $state('');
  let ip = $state('');

  function submitManual(e: SubmitEvent) {
    e.preventDefault();
    if (!ip.trim()) return;
    app.addCamera(name || ip, ip);
    name = '';
    ip = '';
  }
</script>

{#if app.addCameraOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    role="dialog"
    aria-modal="true"
    aria-label="Add Camera"
    tabindex="-1"
    onclick={(e) => {
      if (e.target === e.currentTarget) app.addCameraOpen = false;
    }}
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-xs"
  >
    <div class="w-full max-w-[400px] rounded-[var(--r-panel)] border border-[var(--border-strong)] bg-[var(--bg-shell)] p-4">
      <div class="mb-3 flex items-center justify-between">
        <h2 class="text-[14px] font-semibold text-[var(--ink-primary)]">Add Camera</h2>
        <button
          type="button"
          onclick={() => (app.addCameraOpen = false)}
          aria-label="Close"
          class="flex h-7 w-7 items-center justify-center rounded-[var(--r-ctrl)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
        >
          <Icon name="close" size={14} />
        </button>
      </div>

      <div class="mb-4 flex flex-col gap-1.5">
        <div class="text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
          LAN Discovery
        </div>
        {#each MOCK_DISCOVERED as dev (dev.id)}
          <div
            class="flex items-center justify-between rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2"
          >
            <div class="flex flex-col">
              <span class="text-[13px] font-medium text-[var(--ink-primary)]">{dev.name}</span>
              <span class="tabular text-[11px] text-[var(--ink-secondary)]">{dev.ip} · {dev.model}</span>
            </div>
            <button
              type="button"
              onclick={() => app.addCamera(dev.name, dev.ip)}
              class="rounded-[var(--r-ctrl)] bg-[var(--invert-bg)] px-2.5 py-1 text-[12px] font-medium text-[var(--invert-ink)]"
            >
              Add
            </button>
          </div>
        {/each}
      </div>

      <form onsubmit={submitManual} class="flex flex-col gap-2.5 border-t border-[var(--border-subtle)] pt-3">
        <div class="text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
          Manual IP / RTSP
        </div>
        <input
          type="text"
          bind:value={name}
          placeholder="Name"
          class="h-8 rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 text-[13px] text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)]"
        />
        <input
          type="text"
          bind:value={ip}
          placeholder="192.168.1.50 or rtsp://..."
          class="tabular h-8 rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 text-[13px] text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)]"
        />
        <div class="mt-1 flex justify-end gap-2">
          <button
            type="button"
            onclick={() => (app.addCameraOpen = false)}
            class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-[12px] font-medium text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
          >
            Cancel
          </button>
          <button
            type="submit"
            class="rounded-[var(--r-ctrl)] bg-[var(--invert-bg)] px-3 py-1.5 text-[12px] font-semibold text-[var(--invert-ink)]"
          >
            Connect
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}

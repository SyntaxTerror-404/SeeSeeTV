<script lang="ts">
  import { focusTrap } from '../../actions/focusTrap';
  import { isTauri, normalizeIpcError } from '../../ipc/client';
  import { discoverOnvifCameras, probeCameraConnection } from '../../ipc/discovery';
  import type { DiscoveredCameraDto, TransportProtocol } from '../../ipc/types';
  import { app, MOCK_DISCOVERED } from '../../stores/app.svelte';
  import Icon from '../icons/Icon.svelte';

  let name = $state('');
  let target = $state('');
  let onvifPort = $state(80);
  let selectedXaddr = $state<string | null>(null);
  let username = $state('');
  let password = $state('');
  let transport = $state<TransportProtocol>('tcp');

  let scanning = $state(false);
  let connecting = $state(false);
  let errorMsg = $state<string | null>(null);
  let discovered = $state<DiscoveredCameraDto[]>([]);
  let usernameInputEl: HTMLInputElement | undefined = $state();

  const runningInTauri = isTauri();
  let isDirectRtsp = $derived(
    target.trim().toLowerCase().startsWith('rtsp://') ||
      target.trim().toLowerCase().startsWith('rtsps://')
  );

  function resetForm() {
    name = '';
    target = '';
    onvifPort = 80;
    selectedXaddr = null;
    username = '';
    password = '';
    transport = 'tcp';
    errorMsg = null;
  }

  function closeModal() {
    resetForm();
    app.addCameraOpen = false;
  }

  async function scanNetwork() {
    if (!runningInTauri || scanning) return;
    scanning = true;
    errorMsg = null;
    try {
      discovered = await discoverOnvifCameras(2500);
    } catch (err) {
      errorMsg = normalizeIpcError(err).message;
    } finally {
      scanning = false;
    }
  }

  function selectDiscovered(dev: DiscoveredCameraDto) {
    name = dev.name;
    target = dev.ip;
    onvifPort = dev.port;
    selectedXaddr = dev.xaddr;
    errorMsg = null;
    usernameInputEl?.focus();
  }

  $effect(() => {
    if (app.addCameraOpen) {
      if (runningInTauri) {
        void scanNetwork();
      }
    } else {
      resetForm();
    }
  });

  async function submitForm(e: SubmitEvent) {
    e.preventDefault();
    const trimmedTarget = target.trim();
    if (!trimmedTarget || connecting) return;

    if (!runningInTauri) {
      app.addCamera(name || trimmedTarget, trimmedTarget);
      resetForm();
      return;
    }

    connecting = true;
    errorMsg = null;
    try {
      const probeTarget = !isDirectRtsp && selectedXaddr ? selectedXaddr : trimmedTarget;

      const probed = await probeCameraConnection({
        target: probeTarget,
        onvifPort: isDirectRtsp ? undefined : onvifPort,
        username: username.trim() || undefined,
        password: password || undefined
      });

      const rtspToSave =
        isDirectRtsp && !username.trim() && !password ? trimmedTarget : probed.rtspUrl;

      await app.saveRealCamera({
        name: name.trim() || probed.name,
        ip: probed.ip,
        onvifPort: probed.onvifPort,
        xaddr: probed.xaddr,
        rtspUrl: rtspToSave,
        username: username.trim(),
        password: password || undefined,
        transport,
        preferredProfileToken: probed.preferredProfileToken,
        substreamProfileToken: probed.substreamProfileToken,
        capabilities: probed.capabilities,
        profiles: probed.profiles
      });

      resetForm();
    } catch (err) {
      errorMsg = normalizeIpcError(err).message;
    } finally {
      connecting = false;
    }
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
      if (e.target === e.currentTarget) closeModal();
    }}
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-xs"
  >
    <div
      use:focusTrap
      class="max-h-[calc(100vh-2rem)] w-full max-w-[420px] overflow-y-auto rounded-[var(--r-panel)] border border-[var(--border-strong)] bg-[var(--bg-shell)] p-4"
    >
      <div class="mb-3 flex items-center justify-between">
        <h2 class="text-[14px] font-semibold text-[var(--ink-primary)]">Add Camera</h2>
        <button
          type="button"
          onclick={closeModal}
          aria-label="Close"
          class="flex h-7 w-7 items-center justify-center rounded-[var(--r-ctrl)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
        >
          <Icon name="close" size={14} />
        </button>
      </div>

      <div class="mb-4 flex flex-col gap-1.5">
        <div class="flex items-center justify-between">
          <div class="text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
            LAN Discovery
          </div>
          {#if runningInTauri}
            <button
              type="button"
              onclick={() => void scanNetwork()}
              disabled={scanning}
              class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 text-[11px] font-medium text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)] disabled:opacity-50"
            >
              {scanning ? 'Scanning…' : 'Scan'}
            </button>
          {/if}
        </div>

        {#if runningInTauri}
          {#if discovered.length === 0}
            <div
              class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-[12px] text-[var(--ink-muted)]"
            >
              {scanning ? 'Probing LAN…' : 'No ONVIF devices found'}
            </div>
          {:else}
            <div class="flex max-h-[140px] flex-col gap-1.5 overflow-y-auto">
              {#each discovered as dev (dev.id)}
                <div
                  class="flex items-center justify-between rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2"
                >
                  <div class="flex min-w-0 flex-col">
                    <span class="truncate text-[13px] font-medium text-[var(--ink-primary)]">{dev.name}</span>
                    <span class="tabular truncate text-[11px] text-[var(--ink-secondary)]">
                      {dev.ip}:{dev.port} · {dev.model}
                    </span>
                  </div>
                  <button
                    type="button"
                    onclick={() => selectDiscovered(dev)}
                    class="shrink-0 rounded-[var(--r-ctrl)] bg-[var(--invert-bg)] px-2.5 py-1 text-[12px] font-medium text-[var(--invert-ink)] transition-opacity duration-150 hover:opacity-90 active:opacity-80"
                  >
                    Select
                  </button>
                </div>
              {/each}
            </div>
          {/if}
        {:else if import.meta.env.DEV}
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
                class="rounded-[var(--r-ctrl)] bg-[var(--invert-bg)] px-2.5 py-1 text-[12px] font-medium text-[var(--invert-ink)] transition-opacity duration-150 hover:opacity-90 active:opacity-80"
              >
                Add
              </button>
            </div>
          {/each}
        {/if}
      </div>

      <form onsubmit={submitForm} class="flex flex-col gap-2 border-t border-[var(--border-subtle)] pt-3">
        <div class="text-[11px] font-semibold tracking-[0.04em] text-[var(--ink-muted)] uppercase">
          ONVIF / RTSP
        </div>

        <input
          type="text"
          bind:value={name}
          placeholder="Name"
          class="h-8 rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 text-[13px] text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)]"
        />

        <div class="flex gap-2">
          <input
            type="text"
            bind:value={target}
            oninput={() => {
              selectedXaddr = null;
            }}
            placeholder="192.168.1.50 or rtsp://..."
            class="tabular h-8 min-w-0 flex-1 rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 text-[13px] text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)]"
          />
          {#if !isDirectRtsp}
            <input
              type="number"
              min="1"
              max="65535"
              bind:value={onvifPort}
              oninput={() => {
                selectedXaddr = null;
              }}
              aria-label="ONVIF Port"
              class="tabular h-8 w-[76px] rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 text-[13px] text-[var(--ink-primary)]"
            />
          {/if}
        </div>

        <div class="grid grid-cols-2 gap-2">
          <input
            bind:this={usernameInputEl}
            type="text"
            bind:value={username}
            placeholder="Username"
            autocomplete="off"
            class="h-8 rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 text-[13px] text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)]"
          />
          <input
            type="password"
            bind:value={password}
            placeholder="Password"
            autocomplete="off"
            class="h-8 rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 text-[13px] text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)]"
          />
        </div>

        <div class="flex items-center justify-between pt-0.5">
          <span class="text-[12px] text-[var(--ink-secondary)]">RTSP Transport</span>
          <div class="inline-flex gap-1 rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-0.5">
            <button
              type="button"
              aria-pressed={transport === 'tcp'}
              onclick={() => (transport = 'tcp')}
              class="rounded-[var(--r-ctrl)] px-2.5 py-0.5 text-[11px] font-medium transition-colors duration-150 {transport === 'tcp'
                ? 'bg-[var(--invert-bg)] text-[var(--invert-ink)]'
                : 'text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]'}"
            >
              TCP
            </button>
            <button
              type="button"
              aria-pressed={transport === 'udp'}
              onclick={() => (transport = 'udp')}
              class="rounded-[var(--r-ctrl)] px-2.5 py-0.5 text-[11px] font-medium transition-colors duration-150 {transport === 'udp'
                ? 'bg-[var(--invert-bg)] text-[var(--invert-ink)]'
                : 'text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]'}"
            >
              UDP
            </button>
          </div>
        </div>

        {#if errorMsg}
          <div
            role="alert"
            class="rounded-[var(--r-ctrl)] border border-[var(--border-strong)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-[12px] text-[var(--ink-primary)]"
          >
            {errorMsg}
          </div>
        {/if}

        <div class="mt-1 flex justify-end gap-2">
          <button
            type="button"
            onclick={closeModal}
            class="rounded-[var(--r-ctrl)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-[12px] font-medium text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--ink-primary)]"
          >
            Cancel
          </button>
          <button
            type="submit"
            disabled={!target.trim() || connecting}
            class="rounded-[var(--r-ctrl)] bg-[var(--invert-bg)] px-3 py-1.5 text-[12px] font-semibold text-[var(--invert-ink)] transition-opacity duration-150 hover:opacity-90 active:opacity-80 disabled:opacity-50"
          >
            {connecting ? 'Connecting…' : 'Connect'}
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}

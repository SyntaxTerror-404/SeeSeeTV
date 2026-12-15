import { getSettings as ipcGetSettings, setSetting as ipcSetSetting } from '../ipc/cameras';
import {
  updaterCheck,
  updaterInstall,
  windowGetAppVersion,
  windowSetTheme
} from '../ipc/window';
import {
  DEFAULT_KEYBINDINGS,
  normalizeKeybindings,
  type Keybindings,
  type ShortcutAction
} from '../keybindings';
import { listAudioInputs, type AudioInputDevice } from '../media/microphone';
import type { UpdateCheckDto } from '../ipc/types';
import type { ThemeMode } from '../types';

export interface SettingsHost {
  isTauri: () => boolean;
  onAudioSettingsLoaded: (audioByCam: Record<string, { muted: boolean; volume: number }>) => void;
}

export class SettingsStore {
  theme = $state<ThemeMode>('dark');
  micDeviceId = $state<string>('');
  micDevices = $state<AudioInputDevice[]>([]);
  snapshotDir = $state<string>('');
  recordingDir = $state<string>('');
  filenameTemplate = $state<string>('{camera}_{YYYY-MM-DD}_{HH-mm-ss}');
  closeToTray = $state<boolean>(false);
  autoUpdate = $state<boolean>(false);
  keybindings = $state<Keybindings>({ ...DEFAULT_KEYBINDINGS });
  appVersion = $state<string>('0.1.0');
  updateCheck = $state<UpdateCheckDto | null>(null);
  updateChecking = $state<boolean>(false);
  updateInstalling = $state<boolean>(false);

  private readonly host: SettingsHost;

  constructor(host: SettingsHost) {
    this.host = host;
  }

  applyThemeDom(mode: ThemeMode) {
    const resolved =
      mode === 'system'
        ? window.matchMedia('(prefers-color-scheme: light)').matches
          ? 'light'
          : 'dark'
        : mode;
    document.documentElement.setAttribute('data-theme', resolved);
  }

  setTheme(mode: ThemeMode) {
    this.theme = mode;
    this.applyThemeDom(mode);
    if (this.host.isTauri()) {
      void windowSetTheme(mode).catch(() => {});
      void ipcSetSetting('theme', mode).catch(() => {});
    }
  }

  attachSystemThemeListener(): () => void {
    const colorSchemeQuery = window.matchMedia('(prefers-color-scheme: light)');
    const onSystemThemeChange = () => {
      if (this.theme === 'system') {
        this.applyThemeDom('system');
        void windowSetTheme('system').catch(() => {});
      }
    };
    colorSchemeQuery.addEventListener('change', onSystemThemeChange);
    return () => colorSchemeQuery.removeEventListener('change', onSystemThemeChange);
  }

  async loadFromDisk(): Promise<void> {
    if (!this.host.isTauri()) return;
    try {
      const settings = await ipcGetSettings();
      const nextAudio: Record<string, { muted: boolean; volume: number }> = {};
      for (const s of settings) {
        if (s.key === 'theme' && (s.value === 'dark' || s.value === 'light' || s.value === 'system')) {
          this.applyThemeDom(s.value);
          this.theme = s.value;
        } else if (s.key === 'mic_device_id') {
          this.micDeviceId = s.value;
        } else if (s.key === 'snapshot_dir') {
          this.snapshotDir = s.value;
        } else if (s.key === 'recording_dir') {
          this.recordingDir = s.value;
        } else if (s.key === 'filename_template') {
          this.filenameTemplate = s.value.trim() || '{camera}_{YYYY-MM-DD}_{HH-mm-ss}';
        } else if (s.key === 'close_to_tray') {
          this.closeToTray = s.value.trim().toLowerCase() === 'true';
        } else if (s.key === 'auto_update') {
          this.autoUpdate = s.value.trim().toLowerCase() === 'true';
        } else if (s.key === 'keybindings_json') {
          try {
            this.keybindings = normalizeKeybindings(JSON.parse(s.value));
          } catch {
            this.keybindings = { ...DEFAULT_KEYBINDINGS };
          }
        } else if (s.key.startsWith('camera_audio:')) {
          const camId = s.key.slice('camera_audio:'.length);
          try {
            const parsed = JSON.parse(s.value) as { muted?: boolean; volume?: number };
            nextAudio[camId] = {
              muted: Boolean(parsed.muted),
              volume:
                typeof parsed.volume === 'number'
                  ? Math.max(0, Math.min(100, Math.round(parsed.volume)))
                  : 78
            };
          } catch {
            // ignore malformed setting
          }
        }
      }
      this.host.onAudioSettingsLoaded(nextAudio);
    } catch {
      // ignore startup settings load error
    }
  }

  loadRuntimeInfo() {
    if (!this.host.isTauri()) return;
    void this.refreshMicDevices();
    void windowGetAppVersion()
      .then((v) => {
        this.appVersion = v;
      })
      .catch(() => {});
    if (this.autoUpdate) {
      void this.checkForUpdates(true);
    }
  }

  async refreshMicDevices(): Promise<void> {
    try {
      this.micDevices = await listAudioInputs();
      if (this.micDeviceId && !this.micDevices.some((d) => d.deviceId === this.micDeviceId)) {
        this.micDeviceId = '';
      }
    } catch {
      this.micDevices = [];
    }
  }

  setMicDeviceId(deviceId: string) {
    this.micDeviceId = deviceId;
    if (this.host.isTauri()) {
      void ipcSetSetting('mic_device_id', deviceId).catch(() => {});
    }
  }

  setSnapshotDir(dir: string) {
    this.snapshotDir = dir.trim();
    if (this.host.isTauri()) {
      void ipcSetSetting('snapshot_dir', this.snapshotDir).catch(() => {});
    }
  }

  setRecordingDir(dir: string) {
    this.recordingDir = dir.trim();
    if (this.host.isTauri()) {
      void ipcSetSetting('recording_dir', this.recordingDir).catch(() => {});
    }
  }

  setFilenameTemplate(template: string) {
    const trimmed = template.trim() || '{camera}_{YYYY-MM-DD}_{HH-mm-ss}';
    this.filenameTemplate = trimmed;
    if (this.host.isTauri()) {
      void ipcSetSetting('filename_template', trimmed).catch(() => {});
    }
  }

  setCloseToTray(enabled: boolean) {
    this.closeToTray = enabled;
    if (this.host.isTauri()) {
      void ipcSetSetting('close_to_tray', enabled ? 'true' : 'false').catch(() => {});
    }
  }

  setAutoUpdate(enabled: boolean) {
    this.autoUpdate = enabled;
    if (this.host.isTauri()) {
      void ipcSetSetting('auto_update', enabled ? 'true' : 'false').catch(() => {});
    }
  }

  setKeybinding(action: ShortcutAction, binding: string) {
    const next = { ...this.keybindings, [action]: binding };
    this.keybindings = next;
    if (this.host.isTauri()) {
      void ipcSetSetting('keybindings_json', JSON.stringify(next)).catch(() => {});
    }
  }

  resetKeybindings() {
    this.keybindings = { ...DEFAULT_KEYBINDINGS };
    if (this.host.isTauri()) {
      void ipcSetSetting('keybindings_json', JSON.stringify(this.keybindings)).catch(() => {});
    }
  }

  async checkForUpdates(silent = false): Promise<void> {
    if (this.updateChecking) return;
    if (!this.host.isTauri()) {
      if (!silent) {
        this.updateCheck = {
          status: 'unconfigured',
          currentVersion: this.appVersion,
          availableVersion: null,
          notes: null,
          message: 'Desktop build required'
        };
      }
      return;
    }

    this.updateChecking = true;
    try {
      const res = await updaterCheck();
      if (!silent || res.status === 'available') {
        this.updateCheck = res;
      }
    } catch (err) {
      if (!silent) {
        this.updateCheck = {
          status: 'offline',
          currentVersion: this.appVersion,
          availableVersion: null,
          notes: null,
          message: err instanceof Error ? err.message : String(err)
        };
      }
    } finally {
      this.updateChecking = false;
    }
  }

  async installUpdate(): Promise<void> {
    if (!this.host.isTauri() || this.updateInstalling) return;
    this.updateInstalling = true;
    try {
      await updaterInstall();
    } catch (err) {
      this.updateCheck = {
        status: 'error',
        currentVersion: this.appVersion,
        availableVersion: this.updateCheck?.availableVersion ?? null,
        notes: this.updateCheck?.notes ?? null,
        message: err instanceof Error ? err.message : String(err)
      };
    } finally {
      this.updateInstalling = false;
    }
  }
}

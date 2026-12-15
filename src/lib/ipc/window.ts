import type { UnlistenFn } from '@tauri-apps/api/event';
import { invokeCommand, listenEvent } from './client';
import type {
  TrayActionEvent,
  TrayVisibilityEvent,
  UpdateCheckDto
} from './types';

export function windowTogglePip(enabled: boolean): Promise<boolean> {
  return invokeCommand<boolean>('window_toggle_pip', { enabled });
}

export function windowSetTheme(theme: string): Promise<void> {
  return invokeCommand<void>('window_set_theme', { theme });
}

export function windowSetMaxButtonRect(
  x: number,
  y: number,
  width: number,
  height: number
): Promise<void> {
  return invokeCommand<void>('window_set_max_button_rect', { x, y, width, height });
}

export function windowSetFullscreenState(fullscreen: boolean): Promise<void> {
  return invokeCommand<void>('window_set_fullscreen_state', { fullscreen });
}

export function windowGetAppVersion(): Promise<string> {
  return invokeCommand<string>('window_get_app_version');
}

export function updaterCheck(): Promise<UpdateCheckDto> {
  return invokeCommand<UpdateCheckDto>('updater_check');
}

export function updaterInstall(): Promise<void> {
  return invokeCommand<void>('updater_install');
}

export function onTrayAction(
  handler: (payload: TrayActionEvent) => void
): Promise<UnlistenFn> {
  return listenEvent<TrayActionEvent>('tray:action', handler);
}

export function onTrayVisibility(
  handler: (payload: TrayVisibilityEvent) => void
): Promise<UnlistenFn> {
  return listenEvent<TrayVisibilityEvent>('window:tray_state', handler);
}

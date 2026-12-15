import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { AppIpcError } from './types';

export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export class IpcError extends Error {
  readonly code: string;

  constructor(err: AppIpcError) {
    super(err.message);
    this.name = 'IpcError';
    this.code = err.code;
  }
}

export function normalizeIpcError(err: unknown): AppIpcError {
  if (err instanceof IpcError) {
    return { code: err.code, message: err.message };
  }
  if (err && typeof err === 'object') {
    const obj = err as Record<string, unknown>;
    if (typeof obj.code === 'string' && typeof obj.message === 'string') {
      return { code: obj.code, message: obj.message };
    }
  }
  if (typeof err === 'string') {
    try {
      const parsed = JSON.parse(err) as Partial<AppIpcError>;
      if (typeof parsed.code === 'string' && typeof parsed.message === 'string') {
        return { code: parsed.code, message: parsed.message };
      }
    } catch {
      // plain string error
    }
    return { code: 'INTERNAL', message: err };
  }
  if (err instanceof Error) {
    return { code: 'INTERNAL', message: err.message };
  }
  return { code: 'INTERNAL', message: 'Unexpected error' };
}

export async function invokeCommand<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (err) {
    throw new IpcError(normalizeIpcError(err));
  }
}

export async function invokeRawCommand<T>(
  cmd: string,
  payload: Uint8Array,
  headers: Record<string, string>
): Promise<T> {
  try {
    return await invoke<T>(cmd, payload, { headers });
  } catch (err) {
    throw new IpcError(normalizeIpcError(err));
  }
}

export async function listenEvent<T>(
  event: string,
  handler: (payload: T) => void
): Promise<UnlistenFn> {
  return listen<T>(event, (e) => handler(e.payload));
}

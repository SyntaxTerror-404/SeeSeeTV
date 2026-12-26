import type { Camera, LayoutMode, StreamQuality } from './types.ts';

export function resolveTargetProfileToken(
  cam: Pick<Camera, 'preferredProfileToken' | 'substreamProfileToken' | 'profiles'>,
  isFocusTile: boolean,
  override?: StreamQuality
): string | null {
  const mainToken = cam.preferredProfileToken ?? cam.profiles?.[0]?.token ?? null;
  const subToken = cam.substreamProfileToken ?? mainToken;
  if (override === 'HD') return mainToken;
  if (override === 'SD') return subToken;
  return isFocusTile ? mainToken : subToken;
}

export function selectVisibleCameras<T extends { id: string }>(
  cameras: T[],
  activeCamera: T | null,
  layout: LayoutMode
): T[] {
  if (layout === '1x1') {
    return activeCamera ? [activeCamera] : [];
  }
  if (layout === 'focus') {
    if (!activeCamera) return [];
    const strip = cameras.filter((c) => c.id !== activeCamera.id).slice(0, 3);
    return [activeCamera, ...strip];
  }
  const maxSlots = layout === '1x2' ? 2 : layout === '2x2' ? 4 : 9;
  const slice = cameras.slice(0, maxSlots);
  if (activeCamera && !slice.some((c) => c.id === activeCamera.id) && slice.length > 0) {
    return [...slice.slice(0, maxSlots - 1), activeCamera];
  }
  return slice;
}

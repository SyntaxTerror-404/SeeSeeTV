export function todayLocalIso(now = new Date()): string {
  const p = (n: number) => String(n).padStart(2, '0');
  return `${now.getFullYear()}-${p(now.getMonth() + 1)}-${p(now.getDate())}`;
}

function localMidnightMs(dateIso: string): number {
  const [y, m, d] = dateIso.split('-').map(Number);
  return new Date(y || 2026, (m || 1) - 1, d || 1, 0, 0, 0, 0).getTime();
}

export function pctToLocalIso(dateIso: string, pct: number): string {
  const baseMs = localMidnightMs(dateIso);
  const offsetMs = Math.round((Math.max(0, Math.min(100, pct)) / 100) * 86_400_000);
  return new Date(baseMs + offsetMs).toISOString();
}

export function isoToLocalDatePct(dateIso: string, iso: string): number | null {
  const baseMs = localMidnightMs(dateIso);
  const ts = Date.parse(iso);
  if (Number.isNaN(ts)) return null;
  const pct = ((ts - baseMs) / 86_400_000) * 100;
  return Math.max(0, Math.min(100, pct));
}

export function pctToTimecode(pct: number): string {
  const totalSeconds = Math.round((pct / 100) * 86_400);
  const clamped = Math.max(0, Math.min(86_399, totalSeconds));
  const hh = String(Math.floor(clamped / 3600)).padStart(2, '0');
  const mm = String(Math.floor((clamped % 3600) / 60)).padStart(2, '0');
  const ss = String(clamped % 60).padStart(2, '0');
  return `${hh}:${mm}:${ss}`;
}

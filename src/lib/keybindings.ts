export type ShortcutAction =
  | 'ptzUp'
  | 'ptzDown'
  | 'ptzLeft'
  | 'ptzRight'
  | 'zoomIn'
  | 'zoomOut'
  | 'talk'
  | 'snapshot'
  | 'record'
  | 'toggleSidebar'
  | 'toggleInspector'
  | 'togglePip';

export type Keybindings = Record<ShortcutAction, string>;

export const DEFAULT_KEYBINDINGS: Keybindings = {
  ptzUp: 'KeyW',
  ptzDown: 'KeyS',
  ptzLeft: 'KeyA',
  ptzRight: 'KeyD',
  zoomIn: 'Equal',
  zoomOut: 'Minus',
  talk: 'Space',
  snapshot: 'Ctrl+KeyS',
  record: 'Ctrl+KeyR',
  toggleSidebar: 'BracketLeft',
  toggleInspector: 'BracketRight',
  togglePip: 'KeyP'
};

export const SHORTCUT_LABELS: { action: ShortcutAction; label: string }[] = [
  { action: 'ptzUp', label: 'PTZ Tilt Up' },
  { action: 'ptzDown', label: 'PTZ Tilt Down' },
  { action: 'ptzLeft', label: 'PTZ Pan Left' },
  { action: 'ptzRight', label: 'PTZ Pan Right' },
  { action: 'zoomIn', label: 'Zoom In' },
  { action: 'zoomOut', label: 'Zoom Out' },
  { action: 'talk', label: 'Push-to-Talk' },
  { action: 'snapshot', label: 'Snapshot' },
  { action: 'record', label: 'Record Clip' },
  { action: 'toggleSidebar', label: 'Sidebar' },
  { action: 'toggleInspector', label: 'Inspector' },
  { action: 'togglePip', label: 'Mini-Player' }
];

const RESERVED_CODES = new Set([
  'Escape',
  'Tab',
  'Enter',
  'NumpadEnter',
  'F5',
  'F12',
  'ArrowUp',
  'ArrowDown',
  'ArrowLeft',
  'ArrowRight',
  'Digit1',
  'Digit2',
  'Digit3',
  'Digit4',
  'Digit5',
  'Digit6',
  'Digit7',
  'Digit8',
  'Digit9',
  'ControlLeft',
  'ControlRight',
  'ShiftLeft',
  'ShiftRight',
  'AltLeft',
  'AltRight',
  'MetaLeft',
  'MetaRight'
]);

const CODE_DISPLAY: Record<string, string> = {
  Space: 'Space',
  Equal: '+',
  NumpadAdd: '+',
  Minus: '−',
  NumpadSubtract: '−',
  BracketLeft: '[',
  BracketRight: ']',
  Backslash: '\\',
  Semicolon: ';',
  Quote: "'",
  Comma: ',',
  Period: '.',
  Slash: '/',
  Backquote: '`'
};

export function normalizeKeybindings(raw: unknown): Keybindings {
  const next: Keybindings = { ...DEFAULT_KEYBINDINGS };
  if (!raw || typeof raw !== 'object') return next;
  const record = raw as Record<string, unknown>;
  for (const key of Object.keys(DEFAULT_KEYBINDINGS) as ShortcutAction[]) {
    const val = record[key];
    if (typeof val === 'string' && val.trim().length > 0 && val.trim().length <= 32) {
      next[key] = val.trim();
    }
  }
  return next;
}

export function formatBinding(binding: string): string {
  const parts = binding.split('+').filter(Boolean);
  if (parts.length === 0) return '—';
  const code = parts[parts.length - 1];
  const mods = parts.slice(0, -1);

  let keyLabel = CODE_DISPLAY[code] ?? code;
  if (code.startsWith('Key') && code.length === 4) {
    keyLabel = code.slice(3).toUpperCase();
  } else if (code.startsWith('Digit') && code.length === 6) {
    keyLabel = code.slice(5);
  }

  return [...mods, keyLabel].join(' + ');
}

function codeMatches(e: KeyboardEvent, expectedCode: string): boolean {
  if (e.code === expectedCode) return true;
  if (expectedCode === 'Equal' && (e.key === '=' || e.key === '+')) return true;
  if (expectedCode === 'Minus' && (e.key === '-' || e.key === '_')) return true;
  return false;
}

export function matchesBinding(e: KeyboardEvent, binding: string): boolean {
  const parts = binding.split('+').filter(Boolean);
  if (parts.length === 0) return false;
  const expectedCode = parts[parts.length - 1];
  const mods = new Set(parts.slice(0, -1));

  if (e.ctrlKey !== mods.has('Ctrl')) return false;
  if (e.altKey !== mods.has('Alt')) return false;
  if (e.metaKey) return false;

  const isShiftAlias =
    (expectedCode === 'Equal' && (e.key === '=' || e.key === '+')) ||
    (expectedCode === 'Minus' && (e.key === '-' || e.key === '_'));
  if (!isShiftAlias && e.shiftKey !== mods.has('Shift')) return false;

  return codeMatches(e, expectedCode);
}

/** Matches a binding on keyup regardless of whether modifier keys are still held. */
export function matchesBindingCode(e: KeyboardEvent, binding: string): boolean {
  const parts = binding.split('+').filter(Boolean);
  if (parts.length === 0) return false;
  return codeMatches(e, parts[parts.length - 1]);
}

export function bindingUsesModifier(e: KeyboardEvent, binding: string): boolean {
  const parts = binding.split('+').filter(Boolean);
  return (
    (parts.includes('Ctrl') && e.key === 'Control') ||
    (parts.includes('Alt') && e.key === 'Alt') ||
    (parts.includes('Shift') && e.key === 'Shift')
  );
}

export function serializeEventToBinding(e: KeyboardEvent): string | null {
  if (!e.code || RESERVED_CODES.has(e.code)) return null;
  if (e.metaKey) return null;

  const mods: string[] = [];
  if (e.ctrlKey) mods.push('Ctrl');
  if (e.altKey) mods.push('Alt');
  if (e.shiftKey) mods.push('Shift');

  return [...mods, e.code].join('+');
}

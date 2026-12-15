const FOCUSABLE_SELECTOR = [
  'a[href]',
  'button:not([disabled])',
  'input:not([disabled]):not([type="hidden"])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  '[tabindex]:not([tabindex="-1"])'
].join(',');

function getFocusableElements(root: HTMLElement): HTMLElement[] {
  return Array.from(root.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter(
    (el) => el.offsetParent !== null || el === document.activeElement
  );
}

export function focusTrap(node: HTMLElement) {
  const previousFocus =
    document.activeElement instanceof HTMLElement ? document.activeElement : null;

  const focusInitial = () => {
    const focusables = getFocusableElements(node);
    const target = focusables[0] ?? node;
    target.focus();
  };

  queueMicrotask(focusInitial);

  const onKeydown = (e: KeyboardEvent) => {
    if (e.key !== 'Tab') return;
    const focusables = getFocusableElements(node);
    if (focusables.length === 0) {
      e.preventDefault();
      node.focus();
      return;
    }

    const first = focusables[0];
    const last = focusables[focusables.length - 1];
    const active = document.activeElement;

    if (e.shiftKey) {
      if (active === first || !node.contains(active)) {
        e.preventDefault();
        last.focus();
      }
    } else if (active === last || !node.contains(active)) {
      e.preventDefault();
      first.focus();
    }
  };

  node.addEventListener('keydown', onKeydown);

  return {
    destroy() {
      node.removeEventListener('keydown', onKeydown);
      if (previousFocus && previousFocus.isConnected) {
        previousFocus.focus();
      }
    }
  };
}

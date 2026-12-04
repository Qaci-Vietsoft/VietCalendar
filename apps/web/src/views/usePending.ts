import { useCallback, useLayoutEffect, useRef, useState } from 'react';
import type { Pending } from './model';

/**
 * Pending drag/keyboard change. A moved event is a new DOM node in another
 * column or cell, so focus is handed back to it for keyboard users.
 */
export function usePending() {
  const [pending, setState] = useState<Pending | null>(null);
  const focused = useRef('');
  const setPending = useCallback((next: Pending | null) => {
    // Read before the re-render can detach the focused node.
    focused.current =
      (document.activeElement as HTMLElement | null)?.dataset.key ?? '';
    setState(next);
  }, []);
  useLayoutEffect(() => {
    if (focused.current && document.activeElement === document.body)
      document
        .querySelector<HTMLElement>(
          `[data-key="${CSS.escape(focused.current)}"]`,
        )
        ?.focus();
  }, [pending]);
  return [pending, setPending] as const;
}

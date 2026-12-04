import { useCallback, useEffect, useRef } from 'react';
import type { PointerEvent as ReactPointerEvent } from 'react';

export interface DragHandlers {
  move: (x: number, y: number) => void;
  drop: () => void;
  cancel: () => void;
  tap?: () => void;
}

const LONG_PRESS_MS = 350;

/** The click that follows a drag must not also open the event. */
function swallowClick() {
  const stop = (e: Event) => e.stopPropagation();
  window.addEventListener('click', stop, { capture: true, once: true });
  // Cancelled drags produce no click, so the guard expires.
  setTimeout(() => window.removeEventListener('click', stop, true));
}

/**
 * Mouse and pen drag after a small movement. Touch drags start with a long
 * press so a swipe still scrolls the calendar.
 */
export function useDrag() {
  const cleanup = useRef<() => void>(() => {});
  useEffect(() => () => cleanup.current(), []);

  return useCallback((down: ReactPointerEvent, handlers: DragHandlers) => {
    if (down.button !== 0) return;
    down.stopPropagation();
    cleanup.current();
    const { clientX: x0, clientY: y0, pointerId } = down;
    const touch = down.pointerType === 'touch';
    if (!touch) down.preventDefault();
    let active = false;
    let timer = 0;
    const activate = (x: number, y: number) => {
      active = true;
      document.body.classList.add('dragging');
      handlers.move(x, y);
    };
    if (touch)
      timer = window.setTimeout(() => {
        navigator.vibrate?.(10);
        activate(x0, y0);
      }, LONG_PRESS_MS);

    const move = (e: PointerEvent) => {
      if (e.pointerId !== pointerId) return;
      const far = Math.hypot(e.clientX - x0, e.clientY - y0) > (touch ? 10 : 4);
      if (active) handlers.move(e.clientX, e.clientY);
      else if (far && !touch) activate(e.clientX, e.clientY);
      else if (far) end(false);
    };
    const blockScroll = (e: TouchEvent) => active && e.preventDefault();
    const end = (completed: boolean) => {
      const wasActive = active;
      cleanup.current();
      if (wasActive) swallowClick();
      if (!completed) handlers.cancel();
      else if (wasActive) handlers.drop();
      else handlers.tap?.();
    };
    const up = (e: PointerEvent) => e.pointerId === pointerId && end(true);
    const cancel = (e: PointerEvent) => e.pointerId === pointerId && end(false);
    const key = (e: KeyboardEvent) => e.key === 'Escape' && end(false);
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
    window.addEventListener('pointercancel', cancel);
    window.addEventListener('keydown', key);
    window.addEventListener('touchmove', blockScroll, { passive: false });
    cleanup.current = () => {
      active = false;
      clearTimeout(timer);
      document.body.classList.remove('dragging');
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      window.removeEventListener('pointercancel', cancel);
      window.removeEventListener('keydown', key);
      window.removeEventListener('touchmove', blockScroll);
    };
  }, []);
}

export const dateAt = (x: number, y: number) =>
  document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-date]') ?? null;

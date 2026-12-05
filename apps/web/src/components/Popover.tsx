import { useEffect, useLayoutEffect, useRef } from 'react';
import type { ReactNode } from 'react';
import { t } from '../i18n';

/** The screen box a popover points at. */
export interface Anchor {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

const GAP = 8;

/** Whether this press closed a popover, so it must not also start a draft. */
const closing = new WeakSet<Event>();
export const dismissed = (e: { nativeEvent: Event }) =>
  closing.has(e.nativeEvent);

/**
 * A small non-modal dialog beside what was clicked; phones get a bottom sheet
 * (see app.css). Escape and a press outside close it.
 */
export function Popover(props: {
  label: string;
  anchor: Anchor;
  /** An element to sit beside instead, such as the draft just drawn. */
  target?: string;
  onClose: () => void;
  className?: string;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const close = useRef(props.onClose);
  close.current = props.onClose;
  useLayoutEffect(() => {
    const panel = ref.current!;
    const { left, right, top } =
      (props.target &&
        document.querySelector(props.target)?.getBoundingClientRect()) ||
      props.anchor;
    const { offsetWidth: w, offsetHeight: h } = panel;
    const x =
      right + GAP + w <= window.innerWidth
        ? right + GAP
        : left - GAP - w >= 0
          ? left - GAP - w
          : (window.innerWidth - w) / 2;
    const y = Math.min(top, window.innerHeight - h - GAP);
    // Grow out of the side that touches what it points at.
    panel.style.transformOrigin = x >= right ? 'left top' : 'right top';
    panel.style.left = `${Math.max(GAP, x)}px`;
    panel.style.top = `${Math.max(GAP, y)}px`;
  });

  useEffect(() => {
    const previous = document.activeElement as HTMLElement | null;
    const panel = ref.current!;
    (panel.querySelector<HTMLElement>('[data-autofocus]') ?? panel).focus();
    const outside = (e: Event) => {
      if (panel.contains(e.target as Node)) return;
      closing.add(e);
      close.current();
    };
    const escape = (e: KeyboardEvent) => {
      // A dialog opened on top keeps its own Escape.
      if (e.key !== 'Escape' || e.defaultPrevented) return;
      e.preventDefault();
      close.current();
    };
    window.addEventListener('pointerdown', outside, true);
    window.addEventListener('keydown', escape);
    return () => {
      window.removeEventListener('pointerdown', outside, true);
      window.removeEventListener('keydown', escape);
      // Give focus back unless the user already moved it elsewhere.
      if (panel.contains(document.activeElement)) previous?.focus();
    };
  }, []);

  return (
    <div
      ref={ref}
      className={`popover ${props.className ?? ''}`}
      role="dialog"
      aria-label={props.label}
      tabIndex={-1}
    >
      <button
        type="button"
        className="icon-btn popover-close"
        aria-label={t('nav.close')}
        title={`${t('nav.close')} (Esc)`}
        onClick={props.onClose}
      >
        ✕
      </button>
      {props.children}
    </div>
  );
}

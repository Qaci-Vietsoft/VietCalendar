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

/**
 * A small non-modal dialog beside what was clicked; phones get a bottom sheet
 * (see app.css). Escape and a press outside close it.
 */
export function Popover(props: {
  label: string;
  anchor: Anchor;
  onClose: () => void;
  className?: string;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const close = useRef(props.onClose);
  close.current = props.onClose;
  const { left, right, top } = props.anchor;

  useLayoutEffect(() => {
    const panel = ref.current!;
    const { offsetWidth: w, offsetHeight: h } = panel;
    const x =
      right + GAP + w <= window.innerWidth
        ? right + GAP
        : left - GAP - w >= 0
          ? left - GAP - w
          : (window.innerWidth - w) / 2;
    const y = Math.min(top, window.innerHeight - h - GAP);
    panel.style.left = `${Math.max(GAP, x)}px`;
    panel.style.top = `${Math.max(GAP, y)}px`;
  });

  useEffect(() => {
    const previous = document.activeElement as HTMLElement | null;
    const panel = ref.current!;
    (panel.querySelector<HTMLElement>('[data-autofocus]') ?? panel).focus();
    const outside = (e: Event) => {
      if (!panel.contains(e.target as Node)) close.current();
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

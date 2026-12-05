import { useEffect, useId, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { t } from '../i18n';
import { formatDate, parseDate } from '../lib/date';

/** Signed-out pages follow the device theme. */
export function useSystemTheme() {
  useEffect(() => {
    const media = window.matchMedia?.('(prefers-color-scheme: dark)');
    document.documentElement.dataset.theme = media?.matches ? 'dark' : 'light';
  }, []);
}

const FOCUSABLE =
  'button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), a[href]';

/** Open dialogs, topmost last. */
const stack: HTMLElement[] = [];

/** Makes everything around `node` unreachable; returns the undo. */
function isolate(node: HTMLElement) {
  const hidden: Element[] = [];
  for (let at = node; at !== document.body; at = at.parentElement!)
    for (const other of at.parentElement!.children)
      if (other !== at && !other.hasAttribute('inert')) {
        other.setAttribute('inert', '');
        hidden.push(other);
      }
  return () => hidden.forEach((e) => e.removeAttribute('inert'));
}

export function Modal(props: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  wide?: boolean;
  /** Extra class on the dialog, e.g. a side panel. */
  className?: string;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const close = useRef(props.onClose);
  close.current = props.onClose;
  useEffect(() => {
    const previous = document.activeElement as HTMLElement | null;
    const panel = ref.current!;
    const release = isolate(panel.parentElement!);
    stack.push(panel);
    (
      panel.querySelector<HTMLElement>('[data-autofocus]') ??
      panel.querySelector<HTMLElement>(FOCUSABLE) ??
      panel
    ).focus();
    // On the window: a pressed button that disables itself drops focus to
    // <body>, outside the dialog.
    const keys = (e: KeyboardEvent) => {
      if (stack.at(-1) !== panel || e.defaultPrevented) return;
      if (e.key === 'Escape') {
        e.preventDefault();
        close.current();
      }
      if (e.key !== 'Tab') return;
      const items = [...panel.querySelectorAll<HTMLElement>(FOCUSABLE)];
      const edge = e.shiftKey ? items[0] : items.at(-1);
      const active = document.activeElement;
      if (active === edge || active === panel || !panel.contains(active)) {
        e.preventDefault();
        (e.shiftKey ? items.at(-1) : items[0])?.focus();
      }
    };
    window.addEventListener('keydown', keys);
    return () => {
      window.removeEventListener('keydown', keys);
      stack.splice(stack.indexOf(panel), 1);
      release();
      previous?.focus();
    };
  }, []);
  return (
    <div
      className="backdrop"
      onPointerDown={(e) => e.target === e.currentTarget && props.onClose()}
    >
      <div
        ref={ref}
        className={['modal', props.wide && 'wide', props.className]
          .filter(Boolean)
          .join(' ')}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        tabIndex={-1}
      >
        <header className="modal-head">
          <h2 id={titleId}>{props.title}</h2>
          <button
            type="button"
            className="icon-btn"
            aria-label={t('nav.close')}
            onClick={props.onClose}
          >
            ✕
          </button>
        </header>
        {props.children}
      </div>
    </div>
  );
}

/** dd/mm/yyyy text entry; reports ISO dates, or '' while incomplete. */
export function DateInput(props: {
  label: string;
  value: string;
  onChange: (iso: string) => void;
  disabled?: boolean;
}) {
  const [text, setText] = useState(props.value ? formatDate(props.value) : '');
  const [last, setLast] = useState(props.value);
  if (props.value !== last) {
    setLast(props.value);
    if (props.value) setText(formatDate(props.value));
  }
  return (
    <label className="field">
      <span>{props.label}</span>
      <input
        inputMode="numeric"
        placeholder="dd/mm/yyyy"
        value={text}
        disabled={props.disabled}
        aria-invalid={text !== '' && !parseDate(text)}
        onChange={(e) => {
          setText(e.target.value);
          const iso = parseDate(e.target.value) ?? '';
          setLast(iso);
          props.onChange(iso);
        }}
      />
    </label>
  );
}

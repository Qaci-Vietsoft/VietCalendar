import { useEffect, useRef, useState } from 'react';
import { t } from '../i18n';

export const CREATE_KINDS = [
  'event',
  'task',
  'appointment',
  'outOfOffice',
  'focus',
] as const;
export type CreateKind = (typeof CREATE_KINDS)[number];

/** The one "+ Tạo" button and what it can make. */
export function CreateMenu(props: {
  disabled: boolean;
  onPick: (kind: CreateKind) => void;
}) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const items = () => [
    ...ref.current!.querySelectorAll<HTMLElement>('[role="menuitem"]'),
  ];
  useEffect(() => {
    if (!open) return;
    items()[0]?.focus();
    const outside = (e: Event) => {
      if (!ref.current!.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener('pointerdown', outside, true);
    return () => window.removeEventListener('pointerdown', outside, true);
  }, [open]);
  return (
    <div
      className="create-menu"
      ref={ref}
      onKeyDown={(e) => {
        if (!open) return;
        if (e.key === 'Escape') {
          e.preventDefault();
          e.stopPropagation();
          setOpen(false);
          ref.current!.querySelector('button')!.focus();
        }
        if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
          e.preventDefault();
          const list = items();
          const at = list.indexOf(document.activeElement as HTMLElement);
          const step = e.key === 'ArrowDown' ? 1 : -1;
          list[(at + step + list.length) % list.length]?.focus();
        }
      }}
    >
      <button
        type="button"
        className="create"
        aria-haspopup="menu"
        aria-expanded={open}
        disabled={props.disabled}
        onClick={() => setOpen(!open)}
      >
        <span aria-hidden="true">＋</span> {t('create.button')}
        <span aria-hidden="true" className="caret">
          ▾
        </span>
      </button>
      {open && (
        <div className="menu-list" role="menu">
          {CREATE_KINDS.map((kind) => (
            <button
              type="button"
              role="menuitem"
              key={kind}
              onClick={() => {
                setOpen(false);
                props.onPick(kind);
              }}
            >
              {t(`create.${kind}`)}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

import { useEffect, useRef, useState } from 'react';
import type { ReactNode } from 'react';

export interface MenuItem {
  label: string;
  hint?: string;
  /** Set on a choice among several, such as the view. */
  checked?: boolean;
  onPick: () => void;
}

/** A button with a short drop-down. Escape and a press outside close it. */
export function Menu(props: {
  label: string;
  items: MenuItem[];
  className?: string;
  buttonClass: string;
  disabled?: boolean;
  /** The button's own name, when its content does not say enough. */
  ariaLabel?: boolean;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const items = () => [
    ...ref.current!.querySelectorAll<HTMLElement>('[role^="menuitem"]'),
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
  const shut = () => {
    setOpen(false);
    button.current!.focus();
  };
  return (
    <div
      className={`menu-wrap ${props.className ?? ''}`}
      ref={ref}
      onKeyDown={(e) => {
        if (!open) return;
        if (e.key === 'Escape') {
          e.preventDefault();
          e.stopPropagation();
          shut();
        }
        if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
          e.preventDefault();
          const list = items();
          const at = list.indexOf(document.activeElement as HTMLElement);
          const step = e.key === 'ArrowDown' ? 1 : -1;
          list[(at + step + list.length) % list.length]?.focus();
        }
        if (e.key === 'Tab') setOpen(false);
      }}
    >
      <button
        type="button"
        ref={button}
        className={props.buttonClass}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={props.ariaLabel ? props.label : undefined}
        title={props.ariaLabel ? props.label : undefined}
        disabled={props.disabled}
        onClick={() => setOpen(!open)}
      >
        {props.children}
      </button>
      {open && (
        <div className="menu-list" role="menu" aria-label={props.label}>
          {props.items.map((item) => (
            <button
              type="button"
              role={item.checked === undefined ? 'menuitem' : 'menuitemradio'}
              aria-checked={item.checked}
              key={item.label}
              onClick={() => {
                shut();
                item.onPick();
              }}
            >
              {item.label}
              {item.hint && <kbd aria-hidden="true">{item.hint}</kbd>}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

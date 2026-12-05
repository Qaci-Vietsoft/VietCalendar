import { useEffect, useRef } from 'react';
import { t } from '../i18n';
import { Modal } from './ui';

export type Action =
  | 'today'
  | 'new'
  | 'prev'
  | 'next'
  | 'day'
  | 'week'
  | 'month'
  | 'year'
  | 'agenda'
  | 'lunar'
  | 'search'
  | 'tasks'
  | 'notices'
  | 'undo'
  | 'help';

const KEYS: [Action, string[]][] = [
  ['today', ['t']],
  ['new', ['c']],
  ['prev', ['k', 'p', 'ArrowLeft']],
  ['next', ['j', 'n', 'ArrowRight']],
  ['day', ['d', '1']],
  ['week', ['w', '2']],
  ['month', ['m', '3']],
  ['year', ['y', '4']],
  ['agenda', ['a', '5']],
  ['lunar', ['l']],
  ['search', ['/']],
  ['tasks', ['v']],
  ['notices', ['b']],
  ['undo', ['z']],
  ['help', ['?']],
];

const LABEL: Record<string, string> = { ArrowLeft: '←', ArrowRight: '→' };

/** Typing, open dialogs and focused events keep their own keys. */
function busy(event: KeyboardEvent) {
  const target = event.target as HTMLElement;
  return (
    event.defaultPrevented ||
    event.ctrlKey ||
    event.metaKey ||
    event.altKey ||
    target.isContentEditable ||
    !!target.closest?.('input, textarea, select, [role="dialog"]') ||
    !!document.querySelector('[role="dialog"]') ||
    (event.key.startsWith('Arrow') &&
      !!target.closest?.('[data-event], [role="tablist"], [role="radiogroup"]'))
  );
}

export function useShortcuts(run: (action: Action) => void) {
  const handler = useRef(run);
  handler.current = run;
  useEffect(() => {
    const listen = (event: KeyboardEvent) => {
      if (busy(event)) return;
      const found = KEYS.find(([, keys]) => keys.includes(event.key));
      if (!found) return;
      event.preventDefault();
      handler.current(found[0]);
    };
    window.addEventListener('keydown', listen);
    return () => window.removeEventListener('keydown', listen);
  }, []);
}

export function ShortcutHelp({ onClose }: { onClose: () => void }) {
  return (
    <Modal title={t('keys.title')} onClose={onClose}>
      <dl className="keys">
        {KEYS.map(([action, keys]) => (
          <div key={action}>
            <dt>{t(`keys.${action}`)}</dt>
            <dd>
              {keys.map((key) => (
                <kbd key={key}>{LABEL[key] ?? key.toUpperCase()}</kbd>
              ))}
            </dd>
          </div>
        ))}
        <div>
          <dt>{t('keys.close')}</dt>
          <dd>
            <kbd>Esc</kbd>
          </dd>
        </div>
      </dl>
      <p className="muted">{t('event.kbdHint')}</p>
    </Modal>
  );
}

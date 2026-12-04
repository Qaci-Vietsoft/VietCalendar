import { useState } from 'react';
import { t } from '../i18n';
import { formatDate } from '../lib/date';
import type { Scope } from '../lib/types';
import { Modal } from './ui';

export function ScopeDialog(props: {
  action: 'edit' | 'delete';
  date: string;
  scopes?: Scope[];
  onPick: (scope: Scope) => void;
  onClose: () => void;
}) {
  const scopes = props.scopes ?? ['this', 'following', 'all'];
  const [scope, setScope] = useState<Scope>(scopes[0]!);
  return (
    <Modal
      title={t(
        props.action === 'edit' ? 'scope.editTitle' : 'scope.deleteTitle',
      )}
      onClose={props.onClose}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          props.onPick(scope);
        }}
      >
        {scopes.map((s) => (
          <label className="choice" key={s}>
            <input
              type="radio"
              name="scope"
              checked={scope === s}
              data-autofocus={scope === s || undefined}
              onChange={() => setScope(s)}
            />
            {t(`scope.${s}`)}
          </label>
        ))}
        <p className="preview" role="status">
          {t(`scope.${scope}.preview`, { date: formatDate(props.date) })}
        </p>
        <footer className="actions">
          <button type="button" className="ghost" onClick={props.onClose}>
            {t('event.cancel')}
          </button>
          <button type="submit" className="primary">
            {t('scope.confirm')}
          </button>
        </footer>
      </form>
    </Modal>
  );
}

import { useState } from 'react';
import { t } from '../i18n';
import { formatDate, formatTime, zoned } from '../lib/date';
import type { Notice } from '../lib/types';
import { Modal } from './ui';

export function NoticesPanel(props: {
  notices: Notice[];
  timeZone: string;
  offline: boolean;
  onRead: (ids: string[]) => void;
  onOpen: (notice: Notice) => void;
  onClose: () => void;
}) {
  const unread = props.notices.filter((n) => !n.read).map((n) => n.id);
  const supported = typeof Notification !== 'undefined';
  const [permission, setPermission] = useState(
    supported ? Notification.permission : 'denied',
  );
  return (
    <Modal title={t('notices.title')} onClose={props.onClose} className="panel">
      {supported && permission === 'default' && (
        <button
          type="button"
          className="ghost"
          onClick={() =>
            void Notification.requestPermission().then(setPermission)
          }
        >
          {t('notices.allow')}
        </button>
      )}
      {unread.length > 0 && !props.offline && (
        <button
          type="button"
          className="link start"
          onClick={() => props.onRead(unread)}
        >
          {t('notices.readAll')}
        </button>
      )}
      {props.notices.length === 0 && (
        <p className="empty">{t('notices.empty')}</p>
      )}
      <ul className="rows">
        {props.notices.map((n) => {
          const at = zoned(n.createdAt, props.timeZone);
          return (
            <li key={n.id} className={n.read ? '' : 'unread'}>
              <button
                type="button"
                className="row-main"
                onClick={() => props.onOpen(n)}
              >
                <strong>{n.message}</strong>
                <small>
                  {formatDate(at.date)} {formatTime(at.minutes)}
                  {!n.read && ` · ${t('notices.new')}`}
                </small>
              </button>
            </li>
          );
        })}
      </ul>
    </Modal>
  );
}

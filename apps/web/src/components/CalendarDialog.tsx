import { useEffect, useState } from 'react';
import type { Api, ApiError } from '../api/client';
import { t } from '../i18n';
import type { Calendar, Grant, Group, User } from '../lib/types';
import { Modal } from './ui';

export const COLORS = [
  '#0f766e',
  '#2563eb',
  '#7c3aed',
  '#be185d',
  '#c2410c',
  '#b45309',
  '#4d7c0f',
  '#475569',
];
const ROLES = ['busy', 'details', 'edit', 'manage'] as const;

export function CalendarDialog(props: {
  api: Api;
  calendar: Calendar | null;
  ownUserId: string;
  onSaved: () => void;
  onClose: () => void;
}) {
  const { api, calendar } = props;
  const manage = !calendar || calendar.effectiveRole === 'manage';
  const [name, setName] = useState(calendar?.name ?? '');
  const [color, setColor] = useState(calendar?.color ?? COLORS[0]!);
  const [orgDefault, setOrgDefault] = useState(calendar?.orgDefault ?? 'none');
  const [grants, setGrants] = useState<Grant[] | null>(calendar ? null : []);
  const [people, setPeople] = useState<User[]>([]);
  const [groups, setGroups] = useState<Group[]>([]);
  const [error, setError] = useState('');
  const [noDirectory, setNoDirectory] = useState(false);

  useEffect(() => {
    if (!manage) return;
    const report = (e: Error) => setError(e.message);
    if (calendar) api.acl(calendar.id).then(setGrants, report);
    Promise.all([api.people(), api.groups()]).then(
      ([p, g]) => {
        setPeople(p);
        setGroups(g);
      },
      // The directory is a separate service; grants stay editable without it.
      (e: ApiError) => (e.status === 404 ? setNoDirectory(true) : report(e)),
    );
  }, [api, calendar, manage]);

  const nameOf = (g: Grant) =>
    (g.principalType === 'user' ? people : groups).find(
      (x) => x.id === g.principalId,
    )?.name ?? g.principalId;
  const taken = new Set(grants?.map((g) => g.principalId));

  const run = (work: () => Promise<unknown>) =>
    work().then(props.onSaved, (e: Error) => setError(e.message));

  return (
    <Modal
      title={calendar ? t('cal.edit', { name: calendar.name }) : t('cal.add')}
      onClose={props.onClose}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (!name.trim()) return;
          void run(async () => {
            const body = { name: name.trim(), color, orgDefault };
            const saved = calendar
              ? await api.updateCalendar(calendar.id, body)
              : await api.createCalendar(body);
            if (grants) await api.saveAcl(saved.id, grants);
          });
        }}
      >
        <fieldset className="plain" disabled={!manage}>
          <label className="field">
            <span>{t('cal.name')}</span>
            <input
              required
              data-autofocus
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
          </label>
          <div className="field">
            <span>{t('cal.color')}</span>
            <div className="swatches" role="radiogroup">
              {COLORS.map((c) => (
                <button
                  type="button"
                  role="radio"
                  key={c}
                  aria-checked={c === color}
                  aria-label={t('cal.colorName', { color: c })}
                  style={{ background: c }}
                  onClick={() => setColor(c)}
                />
              ))}
            </div>
          </div>
          <label className="field">
            <span>{t('cal.orgDefault')}</span>
            <select
              value={orgDefault}
              onChange={(e) =>
                setOrgDefault(e.target.value as Calendar['orgDefault'])
              }
            >
              {(['none', ...ROLES] as const).map((r) => (
                <option key={r} value={r}>
                  {t(`role.${r}`)}
                </option>
              ))}
            </select>
          </label>
          {manage && grants && (
            <div className="field share">
              <span>{t('share.title')}</span>
              {grants.map((g, i) => (
                <div className="grant" key={g.principalId}>
                  <span className="avatar" aria-hidden="true">
                    {nameOf(g).trim().split(' ').at(-1)?.[0]}
                  </span>
                  <strong>{nameOf(g)}</strong>
                  <select
                    aria-label={t('share.role', { name: nameOf(g) })}
                    value={g.role}
                    onChange={(e) =>
                      setGrants(
                        grants.map((x, j) =>
                          j === i
                            ? { ...x, role: e.target.value as Grant['role'] }
                            : x,
                        ),
                      )
                    }
                  >
                    {ROLES.map((r) => (
                      <option key={r} value={r}>
                        {t(`role.${r}`)}
                      </option>
                    ))}
                  </select>
                  <button
                    type="button"
                    className="icon-btn"
                    aria-label={t('share.remove', { name: nameOf(g) })}
                    onClick={() => setGrants(grants.filter((_, j) => j !== i))}
                  >
                    ✕
                  </button>
                </div>
              ))}
              {noDirectory ? (
                <p className="muted">{t('share.noDirectory')}</p>
              ) : (
                <select
                  aria-label={t('share.add')}
                  value=""
                  onChange={(e) => {
                    const [principalType, principalId] = e.target.value.split(
                      ':',
                    ) as [Grant['principalType'], string];
                    setGrants([
                      ...grants,
                      { principalType, principalId, role: 'details' },
                    ]);
                  }}
                >
                  <option value="" disabled>
                    {t('share.choose')}
                  </option>
                  <optgroup label={t('share.people')}>
                    {people
                      .filter(
                        (p) =>
                          !taken.has(p.id) &&
                          p.id !== (calendar?.ownerId ?? props.ownUserId),
                      )
                      .map((p) => (
                        <option key={p.id} value={`user:${p.id}`}>
                          {p.name} ({p.email})
                        </option>
                      ))}
                  </optgroup>
                  <optgroup label={t('share.groups')}>
                    {groups
                      .filter((g) => !taken.has(g.id))
                      .map((g) => (
                        <option key={g.id} value={`group:${g.id}`}>
                          {g.name}
                        </option>
                      ))}
                  </optgroup>
                </select>
              )}
            </div>
          )}
        </fieldset>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        {manage && (
          <footer className="actions sticky">
            {calendar && calendar.ownerId === props.ownUserId && (
              <button
                type="button"
                className="danger"
                onClick={() => {
                  if (confirm(t('cal.confirmDelete', { name: calendar.name })))
                    void run(() => api.deleteCalendar(calendar.id));
                }}
              >
                {t('cal.delete')}
              </button>
            )}
            <button type="button" className="ghost" onClick={props.onClose}>
              {t('event.cancel')}
            </button>
            <button type="submit" className="primary">
              {t('event.save')}
            </button>
          </footer>
        )}
      </form>
    </Modal>
  );
}

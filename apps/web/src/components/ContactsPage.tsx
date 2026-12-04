import { useCallback, useEffect, useState } from 'react';
import type { Api, ApiError } from '../api/client';
import { t } from '../i18n';
import { fold, isEmail } from '../lib/format';
import type { Contact } from '../lib/types';
import { useDirectory } from './useDirectory';

const empty = { id: '', name: '', email: '' };

/** Private contacts, plus the organization's groups for reference. */
export function ContactsPage({ api }: { api: Api }) {
  const directory = useDirectory(api);
  const [tab, setTab] = useState<'mine' | 'groups'>('mine');
  const [list, setList] = useState<Contact[] | null>(null);
  const [search, setSearch] = useState('');
  const [form, setForm] = useState(empty);
  const [error, setError] = useState('');
  const load = useCallback(() => {
    api.contacts().then(setList, (e: ApiError) => setError(e.message));
  }, [api]);
  useEffect(load, [load]);
  const fail = (e: ApiError) =>
    setError(e.status === 409 ? t('contacts.duplicate') : e.message);
  const query = fold(search.trim());
  const matches = (...fields: string[]) =>
    fields.some((f) => fold(f).includes(query));

  function submit(e: React.FormEvent) {
    e.preventDefault();
    const body = { name: form.name.trim(), email: form.email.trim() };
    if (!body.name || !isEmail(body.email))
      return setError(t('public.required'));
    setError('');
    (form.id ? api.updateContact(form.id, body) : api.createContact(body)).then(
      () => {
        setForm(empty);
        load();
      },
      fail,
    );
  }

  return (
    <div className="page">
      <div className="segmented" role="tablist">
        {(['mine', 'groups'] as const).map((v) => (
          <button
            type="button"
            role="tab"
            key={v}
            aria-selected={tab === v}
            onClick={() => setTab(v)}
          >
            {t(`contacts.${v}`)}
          </button>
        ))}
      </div>
      <input
        type="search"
        aria-label={t('contacts.search')}
        placeholder={t('contacts.search')}
        value={search}
        onChange={(e) => setSearch(e.target.value)}
      />
      {tab === 'mine' ? (
        <>
          <p className="muted">{t('contacts.note')}</p>
          <form className="pair" noValidate onSubmit={submit}>
            <label className="field">
              <span>{t('contacts.name')}</span>
              <input
                value={form.name}
                onChange={(e) => setForm({ ...form, name: e.target.value })}
              />
            </label>
            <label className="field">
              <span>{t('contacts.email')}</span>
              <input
                type="email"
                value={form.email}
                onChange={(e) => setForm({ ...form, email: e.target.value })}
              />
            </label>
            <button type="submit" className="primary">
              {t(form.id ? 'contacts.save' : 'contacts.add')}
            </button>
            {form.id && (
              <button
                type="button"
                className="ghost"
                onClick={() => setForm(empty)}
              >
                {t('event.cancel')}
              </button>
            )}
          </form>
          {error && (
            <p className="error" role="alert">
              {error}
            </p>
          )}
          {list?.length === 0 && <p className="muted">{t('contacts.empty')}</p>}
          <ul className="cards">
            {list
              ?.filter((c) => matches(c.name, c.email))
              .map((c) => (
                <li key={c.id}>
                  <div>
                    <h3>{c.name}</h3>
                    <p className="muted">{c.email}</p>
                  </div>
                  <div className="card-actions">
                    <button
                      type="button"
                      className="ghost small"
                      aria-label={t('contacts.edit', { name: c.name })}
                      onClick={() => setForm(c)}
                    >
                      {t('action.edit')}
                    </button>
                    <button
                      type="button"
                      className="ghost small"
                      aria-label={t('contacts.remove', { name: c.name })}
                      onClick={() => {
                        if (confirm(t('contacts.confirm', { name: c.name })))
                          api.deleteContact(c.id).then(load, fail);
                      }}
                    >
                      {t('event.delete')}
                    </button>
                  </div>
                </li>
              ))}
          </ul>
        </>
      ) : (
        <ul className="cards">
          {directory.groups
            .filter((g) => matches(g.name))
            .map((g) => (
              <li key={g.id}>
                <div>
                  <h3>{g.name}</h3>
                  <p className="muted">
                    {t('contacts.members', { count: g.memberIds.length })}:{' '}
                    {directory.people
                      .filter((p) => g.memberIds.includes(p.id))
                      .map((p) => p.name)
                      .join(', ')}
                  </p>
                </div>
              </li>
            ))}
        </ul>
      )}
    </div>
  );
}

import { useId, useState } from 'react';
import { t } from '../i18n';
import { fold, isEmail } from '../lib/format';
import type { Guest, User } from '../lib/types';
import type { Directory } from './useDirectory';

interface Option {
  key: string;
  label: string;
  detail: string;
  /** Set when the row stands for one address. */
  email: string;
  guests: Guest[];
}

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** Chips plus a directory combobox. Groups expand to their current members. */
export function GuestPicker(props: {
  label: string;
  placeholder: string;
  value: Guest[];
  onChange: (guests: Guest[]) => void;
  directory: Directory;
  /** The organizer is never listed as their own guest. */
  ownEmail: string;
  /** Addresses outside the directory. */
  allowEmail: boolean;
  disabled?: boolean;
}) {
  const { value, directory } = props;
  const [text, setText] = useState('');
  const [active, setActive] = useState(0);
  const [error, setError] = useState('');
  const listId = useId();
  const taken = (email: string) =>
    same(email, props.ownEmail) || value.some((g) => same(g.email, email));
  const query = fold(text.trim());
  const matches = (...fields: string[]) =>
    fields.some((f) => fold(f).includes(query));

  const options: Option[] = !query
    ? []
    : [
        ...[
          ...directory.groups.map((g) => ({
            id: g.id,
            name: g.name,
            detail: 'guest.group' as const,
            has: (p: User) => g.memberIds.includes(p.id),
          })),
          ...directory.departments.map((d) => ({
            id: d.id,
            name: d.name,
            detail: 'guest.department' as const,
            has: (p: User) => p.departmentId === d.id,
          })),
        ].flatMap((set) => {
          const members = directory.people.filter(
            (p) => set.has(p) && !taken(p.email),
          );
          return members.length && matches(set.name)
            ? [
                {
                  key: set.id,
                  label: set.name,
                  detail: t(set.detail, { count: members.length }),
                  email: '',
                  guests: members.map(({ email, name }) => ({ email, name })),
                },
              ]
            : [];
        }),
        // Contacts have no calendar, so only address fields offer them.
        // An address already in the directory is listed once, from there.
        ...(props.allowEmail ? directory.contacts : [])
          .filter(
            (c) =>
              !taken(c.email) &&
              matches(c.name, c.email) &&
              !directory.people.some((p) => same(p.email, c.email)),
          )
          .map((c) => ({
            key: `contact-${c.id}`,
            label: c.name,
            detail: t('guest.contact', { email: c.email }),
            email: c.email,
            guests: [{ email: c.email, name: c.name }],
          })),
        ...directory.people
          .filter((p) => !taken(p.email) && matches(p.name, p.email))
          .map((p) => ({
            key: p.id,
            label: p.name,
            detail: p.email,
            email: p.email,
            guests: [{ email: p.email, name: p.name }],
          })),
      ].slice(0, 7);
  const typed = text.trim().toLowerCase();
  if (
    props.allowEmail &&
    isEmail(typed) &&
    !taken(typed) &&
    !options.some((o) => same(o.email, typed))
  )
    options.push({
      key: 'email',
      label: t('guest.useEmail', { email: typed }),
      detail: '',
      email: typed,
      guests: [{ email: typed }],
    });
  const current = Math.min(active, options.length - 1);

  const pick = (option: Option) => {
    props.onChange([...value, ...option.guests]);
    setText('');
    setActive(0);
    setError('');
  };
  /** Keeps a fully typed address when focus leaves, so Save does not lose it. */
  const commit = () => {
    if (!typed) return;
    const exact = options.find((o) => same(o.email, typed));
    if (exact) pick(exact);
    else if (props.allowEmail && typed.includes('@') && !taken(typed))
      setError(t('guest.badEmail', { text: text.trim() }));
  };

  return (
    <div className="field guests">
      <span>{props.label}</span>
      {value.length > 0 && (
        <ul className="tags">
          {value.map((g) => (
            <li key={g.email} title={g.email}>
              {g.name || g.email}
              {!props.disabled && (
                <button
                  type="button"
                  aria-label={t('guest.remove', { name: g.name || g.email })}
                  onClick={() =>
                    props.onChange(value.filter((x) => x.email !== g.email))
                  }
                >
                  ✕
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
      {!props.disabled && (
        <div className="combo">
          <input
            role="combobox"
            aria-label={props.label}
            aria-expanded={options.length > 0}
            aria-controls={listId}
            aria-autocomplete="list"
            aria-activedescendant={
              options[current] ? `${listId}-${current}` : undefined
            }
            autoComplete="off"
            placeholder={props.placeholder}
            value={text}
            onChange={(e) => {
              setText(e.target.value);
              setActive(0);
              setError('');
            }}
            onBlur={commit}
            onKeyDown={(e) => {
              if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
                e.preventDefault();
                const step = e.key === 'ArrowDown' ? 1 : -1;
                if (options.length)
                  setActive((current + step + options.length) % options.length);
              } else if (e.key === 'Enter' || e.key === ',') {
                if (!typed && e.key === 'Enter') return;
                e.preventDefault();
                if (options[current]) pick(options[current]);
                else if (props.allowEmail)
                  setError(t('guest.badEmail', { text: text.trim() }));
              } else if (e.key === 'Escape' && text) {
                e.stopPropagation();
                setText('');
              }
            }}
          />
          <ul
            role="listbox"
            id={listId}
            aria-label={t('guest.suggestions')}
            hidden={!options.length}
          >
            {options.map((o, i) => (
              <li
                role="option"
                id={`${listId}-${i}`}
                key={o.key}
                aria-selected={i === current}
                // Keep focus in the input; blur would drop the list first.
                onPointerDown={(e) => e.preventDefault()}
                onClick={() => pick(o)}
              >
                <strong>{o.label}</strong>
                {o.detail && <small>{o.detail}</small>}
              </li>
            ))}
          </ul>
        </div>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {directory.failed && <p className="muted">{t('guest.noDirectory')}</p>}
    </div>
  );
}

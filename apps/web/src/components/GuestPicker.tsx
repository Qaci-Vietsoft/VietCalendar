import { useId, useState } from 'react';
import { t } from '../i18n';
import { fold, isEmail } from '../lib/format';
import type { Guest } from '../lib/types';
import type { Directory } from './useDirectory';

interface Option {
  key: string;
  label: string;
  detail: string;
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
        ...directory.groups.flatMap((group) => {
          const members = directory.people.filter(
            (p) => group.memberIds.includes(p.id) && !taken(p.email),
          );
          return members.length && matches(group.name)
            ? [
                {
                  key: group.id,
                  label: group.name,
                  detail: t('guest.group', { count: members.length }),
                  guests: members.map(({ email, name }) => ({ email, name })),
                },
              ]
            : [];
        }),
        ...directory.people
          .filter((p) => !taken(p.email) && matches(p.name, p.email))
          .map((p) => ({
            key: p.id,
            label: p.name,
            detail: p.email,
            guests: [{ email: p.email, name: p.name }],
          })),
      ].slice(0, 7);
  const typed = text.trim().toLowerCase();
  if (
    props.allowEmail &&
    isEmail(typed) &&
    !taken(typed) &&
    !options.some((o) => same(o.detail, typed))
  )
    options.push({
      key: 'email',
      label: t('guest.useEmail', { email: typed }),
      detail: '',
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
    const exact = options.find(
      (o) => o.key === 'email' || same(o.detail, typed),
    );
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

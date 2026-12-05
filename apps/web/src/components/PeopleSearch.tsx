import { useEffect, useState } from 'react';
import type { CSSProperties } from 'react';
import type { Api } from '../api/client';
import { t } from '../i18n';
import { follow, PEOPLE_LIMIT } from '../lib/people';
import type { Followed, PersonAccess } from '../lib/people';
import type { User } from '../lib/types';
import { Icon } from './Icon';

/** "Tìm người": type a name, and their calendar joins the grid. */
export function PeopleSearch(props: {
  api: Api;
  userId: string;
  followed: Followed[];
  onChange: (list: Followed[]) => void;
  access: (id: string) => PersonAccess;
  disabled: boolean;
}) {
  const { api, followed, onChange } = props;
  const [text, setText] = useState('');
  const [found, setFound] = useState<User[] | null>(null);
  const [active, setActive] = useState(0);
  const full = followed.length >= PEOPLE_LIMIT;
  // Focus alone lists colleagues, so no name has to be known.
  const [browsing, setBrowsing] = useState(false);
  useEffect(() => {
    const search = text.trim();
    setFound(null);
    if (!search && !browsing) return;
    let stale = false;
    const timer = setTimeout(
      () => {
        api.people(search).then(
          (list) => {
            if (stale) return;
            setActive(0);
            setFound(
              list.filter(
                (u) =>
                  u.id !== props.userId && followed.every((f) => f.id !== u.id),
              ),
            );
          },
          () => !stale && setFound([]),
        );
      },
      search ? 200 : 0,
    );
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [api, text, followed, browsing]);

  const pick = (user: User) => {
    onChange(follow(followed, user));
    setText('');
  };
  // The list scrolls; this only bounds a very large organisation.
  const options = found?.slice(0, 50) ?? [];

  return (
    <section className="people">
      <div className="people-search">
        <Icon name="people" />
        <input
          role="combobox"
          aria-label={t('people.search')}
          aria-expanded={options.length > 0}
          aria-controls="people-options"
          aria-activedescendant={
            options.length ? `person-${options[active]?.id}` : undefined
          }
          placeholder={
            full
              ? t('people.full', { count: PEOPLE_LIMIT })
              : t('people.search')
          }
          disabled={full || props.disabled}
          value={text}
          onFocus={() => setBrowsing(true)}
          onClick={() => setBrowsing(true)}
          onBlur={() => setBrowsing(false)}
          onChange={(e) => {
            setText(e.target.value);
            setBrowsing(true);
          }}
          onKeyDown={(e) => {
            if (e.key === 'Escape' && (text || options.length)) {
              e.preventDefault();
              e.stopPropagation();
              setText('');
              setBrowsing(false);
            }
            if (!options.length) return;
            if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
              e.preventDefault();
              const step = e.key === 'ArrowDown' ? 1 : -1;
              setActive((active + step + options.length) % options.length);
            }
            if (e.key === 'Enter') {
              e.preventDefault();
              pick(options[active]!);
            }
          }}
        />
      </div>
      <ul
        id="people-options"
        className="people-options"
        role="listbox"
        aria-label={t('people.results')}
        hidden={!options.length}
      >
        {options.map((u, i) => (
          <li
            id={`person-${u.id}`}
            key={u.id}
            role="option"
            aria-selected={i === active}
            // Keep the field focused while the option is pressed.
            onPointerDown={(e) => e.preventDefault()}
            onClick={() => pick(u)}
          >
            <b className="initials" aria-hidden="true">
              {u.name.trim().split(/\s+/).at(-1)?.slice(0, 2).toUpperCase()}
            </b>
            <span>{u.name}</span>
            <small>{u.email}</small>
          </li>
        ))}
      </ul>
      {found?.length === 0 && (
        <p className="muted" role="status">
          {t('people.nobody')}
        </p>
      )}
      {followed.map((p) => {
        const access = props.access(p.id);
        return (
          <div
            className="calendar-row person-row"
            key={p.id}
            style={{ '--c': p.color } as CSSProperties}
          >
            <label>
              <input
                type="checkbox"
                aria-label={t('people.show', { name: p.name })}
                checked={p.shown}
                onChange={() =>
                  onChange(
                    followed.map((x) =>
                      x.id === p.id ? { ...x, shown: !x.shown } : x,
                    ),
                  )
                }
              />
              <span>{p.name}</span>
            </label>
            <small title={access === 'none' ? t('people.none') : undefined}>
              {t(`people.access.${access}`)}
            </small>
            <button
              type="button"
              className="icon-btn"
              aria-label={t('people.remove', { name: p.name })}
              onClick={() => onChange(followed.filter((x) => x.id !== p.id))}
            >
              <Icon name="close" />
            </button>
          </div>
        );
      })}
    </section>
  );
}

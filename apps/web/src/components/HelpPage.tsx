import { useState } from 'react';
import { t } from '../i18n';
import { Icon } from './Icon';
import { markdown } from '../lib/markdown';

// One file per article; a missing file simply does not appear.
const FILES = import.meta.glob<string>('../help/*.md', {
  query: '?raw',
  import: 'default',
  eager: true,
});

export const HELP_GROUPS = [
  ['help.basics', ['bat-dau', 'su-kien', 'moi-khach']],
  ['help.team', ['tim-nguoi', 'chia-se', 'lich-hen', 'phong']],
  ['help.vietnam', ['lich-am']],
  [
    'help.other',
    ['viec-can-lam', 'nhap-xuat', 'phim-tat', 'hoi-dap', 'co-gi-moi'],
  ],
] as const;

const article = (slug: string) => FILES[`../help/${slug}.md`] ?? '';
const title = (slug: string) => /^# (.*)$/m.exec(article(slug))?.[1] ?? slug;

export function HelpPage(props: {
  slug: string;
  onSelect: (slug: string) => void;
  onBack: () => void;
}) {
  const [query, setQuery] = useState('');
  const wanted = query.trim().toLocaleLowerCase('vi');
  const slug = article(props.slug) ? props.slug : 'bat-dau';
  return (
    <div className="help-page">
      <header className="help-header">
        <button
          type="button"
          className="icon-btn"
          aria-label={t('nav.calendar')}
          title={t('nav.calendar')}
          onClick={props.onBack}
        >
          <Icon name="left" />
        </button>
        <div className="brand">
          <span className="mark" aria-hidden="true">
            V
          </span>
          <span>{t('help.title')}</span>
        </div>
        <input
          type="search"
          aria-label={t('help.search')}
          placeholder={t('help.search')}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      </header>
      <main className="manual">
        <nav className="toc" aria-label={t('help.title')}>
          {HELP_GROUPS.map(([group, slugs]) => {
            const list = slugs.filter(
              (s) =>
                article(s) &&
                article(s).toLocaleLowerCase('vi').includes(wanted),
            );
            return (
              list.length > 0 && (
                <div key={group}>
                  <h4>{t(group)}</h4>
                  {list.map((s) => (
                    <a
                      key={s}
                      href={`/help/${s}`}
                      aria-current={s === slug ? 'page' : undefined}
                      onClick={(e) => {
                        e.preventDefault();
                        props.onSelect(s);
                      }}
                    >
                      {title(s)}
                    </a>
                  ))}
                </div>
              )
            );
          })}
        </nav>
        <article>{markdown(article(slug))}</article>
      </main>
    </div>
  );
}

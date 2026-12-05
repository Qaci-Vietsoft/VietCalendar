import { useState } from 'react';
import { t } from '../i18n';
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
}) {
  const [query, setQuery] = useState('');
  const wanted = query.trim().toLocaleLowerCase('vi');
  const slug = article(props.slug) ? props.slug : 'bat-dau';
  return (
    <div className="manual">
      <nav className="toc" aria-label={t('help.title')}>
        <input
          type="search"
          aria-label={t('help.search')}
          placeholder={t('help.search')}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        {HELP_GROUPS.map(([group, slugs]) => {
          const list = slugs.filter(
            (s) =>
              article(s) && article(s).toLocaleLowerCase('vi').includes(wanted),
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
    </div>
  );
}

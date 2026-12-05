export type Theme = 'light' | 'dark' | 'system';
const KEY = 'vietcalendar-theme';

export function storedTheme(): Theme {
  try {
    const saved = localStorage.getItem(KEY);
    if (saved === 'light' || saved === 'dark') return saved;
  } catch {
    /* storage can be blocked */
  }
  return 'system';
}

/** Applies a theme to the page and the browser chrome, and remembers it. */
export function applyTheme(theme: Theme) {
  const dark =
    theme === 'dark' ||
    (theme === 'system' &&
      !!window.matchMedia?.('(prefers-color-scheme: dark)').matches);
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
  document
    .querySelector('meta[name="theme-color"]')
    ?.setAttribute('content', dark ? '#121314' : '#ffffff');
  try {
    localStorage.setItem(KEY, theme);
  } catch {
    /* storage can be blocked */
  }
}

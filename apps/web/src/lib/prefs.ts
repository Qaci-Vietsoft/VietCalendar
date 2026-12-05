/** Per-device choices. Storage can be blocked, so both sides tolerate it. */
export function load<T>(key: string, fallback: T): T {
  try {
    const stored = localStorage.getItem(key);
    return stored === null ? fallback : (JSON.parse(stored) as T);
  } catch {
    return fallback;
  }
}

export function save(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    /* storage can be blocked */
  }
}

export const LUNAR_MODES = ['key', 'all', 'off'] as const;
export type LunarMode = (typeof LUNAR_MODES)[number];

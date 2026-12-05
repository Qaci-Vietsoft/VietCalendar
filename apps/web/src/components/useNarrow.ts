import { useSyncExternalStore } from 'react';

const QUERY = '(max-width: 720px)';

/** Whether the phone layout applies. */
export const useNarrow = () =>
  useSyncExternalStore(
    (changed) => {
      const media = window.matchMedia?.(QUERY);
      media?.addEventListener('change', changed);
      return () => media?.removeEventListener('change', changed);
    },
    () => window.matchMedia?.(QUERY).matches ?? false,
  );

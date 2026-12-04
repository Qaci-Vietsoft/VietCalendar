import { useEffect, useState } from 'react';
import type { Api } from '../api/client';
import type { Group, User } from '../lib/types';

export interface Directory {
  people: User[];
  groups: Group[];
  failed: boolean;
}

export function useDirectory(api: Api): Directory {
  const [directory, setDirectory] = useState<Directory>({
    people: [],
    groups: [],
    failed: false,
  });
  useEffect(() => {
    let stale = false;
    Promise.all([api.people(), api.groups()]).then(
      ([people, groups]) =>
        !stale && setDirectory({ people, groups, failed: false }),
      () => !stale && setDirectory({ people: [], groups: [], failed: true }),
    );
    return () => {
      stale = true;
    };
  }, [api]);
  return directory;
}

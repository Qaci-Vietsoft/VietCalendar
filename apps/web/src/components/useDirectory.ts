import { useEffect, useState } from 'react';
import type { Api } from '../api/client';
import type { Contact, Department, Group, User } from '../lib/types';

export interface Directory {
  people: User[];
  groups: Group[];
  departments: Department[];
  /** Private to the signed-in user. */
  contacts: Contact[];
  failed: boolean;
}

const none: Directory = {
  people: [],
  groups: [],
  departments: [],
  contacts: [],
  failed: false,
};

export function useDirectory(api: Api): Directory {
  const [directory, setDirectory] = useState(none);
  useEffect(() => {
    let stale = false;
    Promise.all([
      api.people(),
      api.groups(),
      // Extra sources: autocomplete still works without them.
      api.departments().catch(() => []),
      api.contacts().catch(() => []),
    ]).then(
      ([people, groups, departments, contacts]) =>
        !stale &&
        setDirectory({
          people,
          groups,
          departments,
          contacts,
          failed: false,
        }),
      () => !stale && setDirectory({ ...none, failed: true }),
    );
    return () => {
      stale = true;
    };
  }, [api]);
  return directory;
}

import type { CSSProperties, ReactNode } from 'react';
import { Icon } from './Icon';
import type { IconName } from './Icon';

/** One line of an event form or card: an icon, then what it is about. */
export function Row(props: {
  /** An icon, or the calendar's colour as a small square. */
  icon: IconName | { color: string };
  children: ReactNode;
}) {
  const { icon } = props;
  return (
    <div className="irow">
      {typeof icon === 'string' ? (
        <Icon name={icon} />
      ) : (
        <span
          className="swatch"
          style={{ '--c': icon.color } as CSSProperties}
        />
      )}
      <div>{props.children}</div>
    </div>
  );
}

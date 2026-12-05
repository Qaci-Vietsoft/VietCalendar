import { t } from '../i18n';
import { Icon } from './Icon';
import { Menu } from './Menu';

export const CREATE_KINDS = [
  'event',
  'task',
  'appointment',
  'outOfOffice',
  'focus',
  'schedule',
] as const;
export type CreateKind = (typeof CREATE_KINDS)[number];

/** The one "+ Tạo" button and what it can make. */
export function CreateMenu(props: {
  disabled: boolean;
  onPick: (kind: CreateKind) => void;
}) {
  return (
    <Menu
      label={t('create.button')}
      className="create-menu"
      buttonClass="create"
      disabled={props.disabled}
      items={CREATE_KINDS.map((kind) => ({
        label: t(kind === 'schedule' ? 'schedule.title' : `create.${kind}`),
        onPick: () => props.onPick(kind),
      }))}
    >
      <Icon name="plus" /> {t('create.button')}
      <Icon name="down" />
    </Menu>
  );
}

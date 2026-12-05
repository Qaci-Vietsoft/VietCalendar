import { isKeyDay, lunarLong, lunarShort } from '../lib/lunarText';
import { t } from '../i18n';
import type { Day } from '../lib/types';

/**
 * Lunar date under or beside a solar day number. The stylesheet picks the
 * form: `.lm` is the month on ordinary days, `.long` names it on mùng 1.
 */
export function Lunar({ day }: { day: Day | undefined }) {
  if (!day)
    return (
      <span className="lunar" title={t('almanac.unavailable')}>
        –
      </span>
    );
  return (
    <span
      className={`lunar${isKeyDay(day) ? ' key' : ''}`}
      title={lunarLong(day)}
    >
      {day.lunarDay === 1 ? (
        <>
          <span className="short">{lunarShort(day)}</span>
          <span className="long">
            {t('lunar.month', {
              months: `${day.lunarMonth}${day.leap ? ' nhuận' : ''}`,
            })}
          </span>
        </>
      ) : (
        <>
          {lunarShort(day)}
          {!isKeyDay(day) && (
            <span className="lm">
              /{day.lunarMonth}
              {day.leap ? 'N' : ''}
            </span>
          )}
        </>
      )}
    </span>
  );
}

export function Markers({ day }: { day: Day | undefined }) {
  if (!day) return null;
  return (
    <>
      {day.labels.map((label) => (
        <span className="holiday" key={label} title={label}>
          {label}
        </span>
      ))}
      {day.solarTerm && <span className="term">{day.solarTerm}</span>}
      {day.auspiciousDay && (
        <span
          className="good"
          title={`${t('almanac.goodDay')}. ${t('almanac.goodHours', { hours: day.auspiciousHours?.join(', ') ?? '' })}`}
        >
          ✦ <span className="good-text">{t('almanac.goodDay')}</span>
        </span>
      )}
    </>
  );
}

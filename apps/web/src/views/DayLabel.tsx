import { lunarLong, lunarShort } from '../lib/lunarText';
import { t } from '../i18n';
import type { Day } from '../lib/types';

/** Lunar date under or beside a solar day number. */
export function Lunar({ day }: { day: Day | undefined }) {
  if (!day)
    return (
      <span className="lunar" title={t('almanac.unavailable')}>
        –
      </span>
    );
  const key = day.lunarDay === 1 || day.lunarDay === 15;
  return (
    <span className={`lunar${key ? ' key' : ''}`} title={lunarLong(day)}>
      {lunarShort(day)}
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

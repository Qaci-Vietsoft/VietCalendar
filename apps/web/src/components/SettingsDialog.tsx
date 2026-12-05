import { useEffect, useState } from 'react';
import type { Api } from '../api/client';
import { t } from '../i18n';
import { formatDate } from '../lib/date';
import type { Adjustment, Settings, User } from '../lib/types';
import { TIMEZONES } from './EventEditor';
import { useInstall } from '../lib/install';
import { DateInput, Modal } from './ui';
import { LUNAR_MODES } from '../lib/prefs';
import type { LunarMode } from '../lib/prefs';
import { WorkingHours } from './WorkingHours';

function Adjustments({ api, onChange }: { api: Api; onChange: () => void }) {
  const [list, setList] = useState<Adjustment[]>([]);
  const [date, setDate] = useState('');
  const [kind, setKind] = useState<Adjustment['kind']>('dayOff');
  const [label, setLabel] = useState('');
  const [error, setError] = useState('');
  const run = (work?: () => Promise<unknown>) =>
    (async () => {
      if (work) {
        await work();
        onChange();
      }
      setList(await api.adjustments());
    })().catch((e: Error) => setError(e.message));
  useEffect(() => {
    api.adjustments().then(setList, (e: Error) => setError(e.message));
  }, [api]);
  return (
    <section className="field">
      <span>{t('adjust.title')}</span>
      {list.map((a) => (
        <div className="grant" key={a.id}>
          <strong>{formatDate(a.date)}</strong>
          <span>
            {t(`adjust.${a.kind}`)} · {a.label}
          </span>
          <button
            type="button"
            className="icon-btn"
            aria-label={t('adjust.remove', { label: a.label })}
            onClick={() => void run(() => api.deleteAdjustment(a.id))}
          >
            ✕
          </button>
        </div>
      ))}
      <form
        className="pair"
        onSubmit={(e) => {
          e.preventDefault();
          if (date && label)
            void run(() => api.createAdjustment({ date, kind, label }));
        }}
      >
        <DateInput label={t('event.date')} value={date} onChange={setDate} />
        <label className="field">
          <span>{t('event.kind')}</span>
          <select
            value={kind}
            onChange={(e) => setKind(e.target.value as Adjustment['kind'])}
          >
            <option value="dayOff">{t('adjust.dayOff')}</option>
            <option value="workingDay">{t('adjust.workingDay')}</option>
          </select>
        </label>
        <label className="field">
          <span>{t('adjust.label')}</span>
          <input value={label} onChange={(e) => setLabel(e.target.value)} />
        </label>
        <button type="submit" className="ghost">
          {t('adjust.add')}
        </button>
      </form>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}

export function SettingsDialog(props: {
  api: Api;
  user: User;
  settings: Settings;
  onChange: (settings: Settings) => void;
  onAdjusted: () => void;
  lunar: LunarMode;
  onLunar: (mode: LunarMode) => void;
  onLogout: () => void;
  onClose: () => void;
}) {
  const { settings, onChange } = props;
  const install = useInstall();
  const zones = TIMEZONES.includes(settings.timezone)
    ? TIMEZONES
    : [settings.timezone, ...TIMEZONES];
  return (
    <Modal title={t('settings.title')} onClose={props.onClose}>
      <p className="muted">
        {props.user.name} · {props.user.email}
      </p>
      <div className="field">
        <span>{t('settings.theme')}</span>
        <div className="segmented" role="radiogroup">
          {(['light', 'dark', 'system'] as const).map((theme) => (
            <button
              type="button"
              role="radio"
              key={theme}
              aria-checked={settings.theme === theme}
              onClick={() => onChange({ ...settings, theme })}
            >
              {t(`settings.theme.${theme}`)}
            </button>
          ))}
        </div>
      </div>
      <label className="field">
        <span>{t('settings.timezone')}</span>
        <select
          value={settings.timezone}
          onChange={(e) => onChange({ ...settings, timezone: e.target.value })}
        >
          {zones.map((z) => (
            <option key={z}>{z}</option>
          ))}
        </select>
      </label>
      <div className="field">
        <span>{t('settings.lunar')}</span>
        <div
          className="segmented"
          role="radiogroup"
          aria-label={t('settings.lunar')}
        >
          {LUNAR_MODES.map((mode) => (
            <button
              type="button"
              role="radio"
              key={mode}
              aria-checked={props.lunar === mode}
              onClick={() => props.onLunar(mode)}
            >
              {t(`settings.lunar.${mode}`)}
            </button>
          ))}
        </div>
      </div>
      {(
        [
          ['showSolarTerms', 'settings.solarTerms'],
          ['showAuspicious', 'settings.auspicious'],
        ] as const
      ).map(([key, label]) => (
        <label className="choice" key={key}>
          <input
            type="checkbox"
            checked={settings[key]}
            onChange={(e) => onChange({ ...settings, [key]: e.target.checked })}
          />
          {t(label)}
        </label>
      ))}
      <WorkingHours
        value={settings.workingHours}
        onSave={(workingHours) => onChange({ ...settings, workingHours })}
      />
      {props.user.orgRole === 'admin' && (
        <Adjustments api={props.api} onChange={props.onAdjusted} />
      )}
      <section className="field">
        <span>{t('install.title')}</span>
        {install ? (
          <button type="button" className="ghost" onClick={install}>
            {t('install.button')}
          </button>
        ) : (
          <p className="muted">{t('install.hint')}</p>
        )}
      </section>
      <footer className="actions">
        <button type="button" className="ghost" onClick={props.onLogout}>
          {t('auth.logout')}
        </button>
      </footer>
    </Modal>
  );
}

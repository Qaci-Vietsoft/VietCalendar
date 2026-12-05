import { useEffect, useState } from 'react';
import type { Api } from '../api/client';
import { t } from '../i18n';
import {
  formatTime,
  instantAt,
  isoInZone,
  normalizeTime,
  parseTime,
  zoned,
} from '../lib/date';
import { formatWhen } from '../lib/format';
import { isAllDay } from '../lib/types';
import type { Answer, Reply, Timed, When } from '../lib/types';
import { DateInput } from './ui';

const ANSWERS = ['yes', 'maybe', 'no'] as const;

/** Yes / maybe / no with a note. */
export function RsvpForm(props: {
  initial?: { answer: Answer; note: string };
  onSend: (reply: Reply) => Promise<unknown>;
}) {
  const initial = props.initial?.answer;
  const [answer, setAnswer] = useState(
    initial === 'pending' ? undefined : initial,
  );
  const [note, setNote] = useState(props.initial?.note ?? '');
  const [status, setStatus] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  return (
    <form
      className="reply"
      aria-label={t('reply.title')}
      onSubmit={(e) => {
        e.preventDefault();
        setStatus('');
        if (!answer) return setError(t('reply.pick'));
        setError('');
        setBusy(true);
        props
          .onSend({ answer, note: note.trim() })
          .then(
            () => setStatus(t('reply.sent', { answer: t(`answer.${answer}`) })),
            (err: Error) => setError(err.message),
          )
          .finally(() => setBusy(false));
      }}
    >
      <div
        className="segmented"
        role="radiogroup"
        aria-label={t('reply.title')}
      >
        {ANSWERS.map((a) => (
          <button
            type="button"
            role="radio"
            key={a}
            aria-checked={answer === a}
            onClick={() => setAnswer(a)}
          >
            {t(`answer.${a}`)}
          </button>
        ))}
      </div>
      <label className="field">
        <span>{t('reply.note')}</span>
        <textarea
          rows={2}
          value={note}
          onChange={(e) => setNote(e.target.value)}
        />
      </label>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {status && (
        <p className="notice" role="status">
          {status}
        </p>
      )}
      <button type="submit" className="primary" disabled={busy}>
        {t('reply.send')}
      </button>
    </form>
  );
}

/** A guest's own RSVP form, filled with what they answered before. */
export function MyReply(props: {
  api: Api;
  eventId: string;
  /** Used when the stored response cannot be read. */
  fallback?: Answer;
  onReplied: () => void;
}) {
  const { api, eventId, fallback } = props;
  const [initial, setInitial] = useState<{
    answer: Answer;
    note: string;
  } | null>(null);
  useEffect(() => {
    let stale = false;
    api.myRsvp(eventId).then(
      (mine) => !stale && setInitial(mine),
      () => !stale && setInitial({ answer: fallback ?? 'pending', note: '' }),
    );
    return () => {
      stale = true;
    };
  }, [api, eventId]);
  if (!initial) return <p className="muted">{t('state.loading')}</p>;
  return (
    <RsvpForm
      initial={initial}
      onSend={(reply) => api.rsvp(eventId, reply).then(props.onReplied)}
    />
  );
}

/** Suggests a replacement time, entered on the viewer's clock. */
export function ProposeForm(props: {
  when: When;
  timeZone: string;
  onSend: (proposal: Timed) => Promise<unknown>;
  startOpen?: boolean;
}) {
  const { when, timeZone } = props;
  const [open, setOpen] = useState(!!props.startOpen);
  const [initial] = useState(() => {
    if (isAllDay(when))
      return { date: when.startDate, from: '09:00', to: '10:00' };
    const start = zoned(when.start, timeZone);
    const end = zoned(when.end, timeZone);
    return {
      date: start.date,
      from: formatTime(start.minutes),
      to: formatTime(end.minutes),
    };
  });
  const [date, setDate] = useState(initial.date);
  const [from, setFrom] = useState(initial.from);
  const [to, setTo] = useState(initial.to);
  const [status, setStatus] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  if (!open)
    return (
      <button type="button" className="ghost" onClick={() => setOpen(true)}>
        {t('propose.open')}
      </button>
    );
  const time = (label: string, value: string, set: (value: string) => void) => (
    <label className="field time">
      <span>{label}</span>
      <input
        inputMode="numeric"
        placeholder="hh:mm"
        value={value}
        aria-invalid={!normalizeTime(value)}
        onChange={(e) => set(e.target.value)}
        onBlur={() => set(normalizeTime(value) ?? value)}
      />
    </label>
  );
  return (
    <form
      className="reply"
      aria-label={t('propose.open')}
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        setStatus('');
        const a = normalizeTime(from);
        const b = normalizeTime(to);
        if (!date) return setError(t('event.badDate'));
        if (!a || !b) return setError(t('event.badTime'));
        const start = instantAt(date, parseTime(a), timeZone);
        const end = instantAt(date, parseTime(b), timeZone);
        if (end <= start) return setError(t('event.badRange'));
        const proposal = {
          start: isoInZone(start, timeZone),
          end: isoInZone(end, timeZone),
          timezone: timeZone,
        };
        setError('');
        setBusy(true);
        props
          .onSend(proposal)
          .then(
            () =>
              setStatus(
                t('propose.sent', { when: formatWhen(proposal, timeZone) }),
              ),
            (err: Error) => setError(err.message),
          )
          .finally(() => setBusy(false));
      }}
    >
      <strong>{t('propose.open')}</strong>
      <div className="pair">
        <DateInput label={t('propose.date')} value={date} onChange={setDate} />
        {time(t('propose.from'), from, setFrom)}
        {time(t('propose.to'), to, setTo)}
      </div>
      <p className="muted">{t('propose.zone', { zone: timeZone })}</p>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {status && (
        <p className="notice" role="status">
          {status}
        </p>
      )}
      <button type="submit" className="primary" disabled={busy}>
        {t('propose.send')}
      </button>
    </form>
  );
}

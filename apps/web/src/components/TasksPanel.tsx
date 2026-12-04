import { useCallback, useEffect, useState } from 'react';
import type { Api, ApiError } from '../api/client';
import { t } from '../i18n';
import {
  formatDate,
  formatTime,
  instantAt,
  isoInZone,
  normalizeTime,
  parseTime,
  zoned,
} from '../lib/date';
import type { Task, TaskInput } from '../lib/types';
import { DateInput, Modal } from './ui';

const GROUPS = ['overdue', 'today', 'upcoming', 'noDate', 'done'] as const;
type Group = (typeof GROUPS)[number];

function input(task: Task): TaskInput {
  const { title, done, due, reminder } = task;
  return {
    title,
    done,
    ...(due ? { due } : {}),
    ...(reminder ? { reminder } : {}),
  };
}

function groupOf(task: Task, today: string, timeZone: string): Group {
  if (task.done) return 'done';
  if (!task.due) return 'noDate';
  if (Date.parse(task.due) < Date.now()) return 'overdue';
  return zoned(task.due, timeZone).date === today ? 'today' : 'upcoming';
}

const when = (value: string, timeZone: string) => {
  const at = zoned(value, timeZone);
  return `${formatDate(at.date)} ${formatTime(at.minutes)}`;
};

/** A date and time that together are optional. */
function Moment(props: {
  label: string;
  date: string;
  time: string;
  onChange: (date: string, time: string) => void;
}) {
  return (
    <div className="pair">
      <DateInput
        label={props.label}
        value={props.date}
        onChange={(date) => props.onChange(date, props.time)}
      />
      <label className="field time">
        <span>{t('event.time')}</span>
        <input
          inputMode="numeric"
          placeholder="hh:mm"
          aria-label={`${t('event.time')} ${props.label}`}
          value={props.time}
          onChange={(e) => props.onChange(props.date, e.target.value)}
        />
      </label>
    </div>
  );
}

export function TasksPanel(props: {
  api: Api;
  timeZone: string;
  offline: boolean;
  onClose: () => void;
}) {
  const { api, timeZone, offline } = props;
  const [list, setList] = useState<Task[] | null>(null);
  const [title, setTitle] = useState('');
  const [editing, setEditing] = useState('');
  const [details, setDetails] = useState(false);
  const [due, setDue] = useState({ date: '', time: '' });
  const [remind, setRemind] = useState({ date: '', time: '' });
  const [showDone, setShowDone] = useState(false);
  const [error, setError] = useState('');
  const today = zoned(Date.now(), timeZone).date;
  const fail = (e: ApiError) => setError(e.message);
  const load = useCallback(() => {
    api.tasks().then(setList, fail);
  }, [api]);
  useEffect(load, [load]);

  const reset = () => {
    setTitle('');
    setEditing('');
    setDetails(false);
    setDue({ date: '', time: '' });
    setRemind({ date: '', time: '' });
  };

  /** undefined when left empty; null when it cannot be read. */
  function instant(value: { date: string; time: string }, fallback: string) {
    if (!value.date) return value.time ? null : undefined;
    const time = normalizeTime(value.time || fallback);
    if (!time) return null;
    return isoInZone(
      instantAt(value.date, parseTime(time), timeZone),
      timeZone,
    );
  }

  function submit(e: React.FormEvent) {
    e.preventDefault();
    if (!title.trim()) return;
    const dueAt = instant(due, '17:00');
    const remindAt = instant(remind, '09:00');
    if (dueAt === null || remindAt === null)
      return setError(t('tasks.badTime'));
    setError('');
    const body: TaskInput = {
      title: title.trim(),
      done: list?.find((x) => x.id === editing)?.done ?? false,
      ...(dueAt ? { due: dueAt } : {}),
      ...(remindAt ? { reminder: remindAt } : {}),
    };
    (editing ? api.updateTask(editing, body) : api.createTask(body)).then(
      () => {
        reset();
        load();
      },
      fail,
    );
  }

  function edit(task: Task) {
    const split = (value?: string) => {
      if (!value) return { date: '', time: '' };
      const at = zoned(value, timeZone);
      return { date: at.date, time: formatTime(at.minutes) };
    };
    setEditing(task.id);
    setTitle(task.title);
    setDue(split(task.due));
    setRemind(split(task.reminder));
    setDetails(true);
  }

  function toggle(task: Task) {
    const next = { ...task, done: !task.done };
    setList((l) => l!.map((x) => (x.id === task.id ? next : x)));
    api.updateTask(task.id, input(next)).then(load, (e: ApiError) => {
      fail(e);
      load();
    });
  }

  const grouped = GROUPS.map((group) => ({
    group,
    tasks: (list ?? []).filter((x) => groupOf(x, today, timeZone) === group),
  })).filter((g) => g.tasks.length);

  return (
    <Modal title={t('tasks.title')} onClose={props.onClose} className="panel">
      <form noValidate onSubmit={submit} className="quick-add">
        <input
          data-autofocus
          aria-label={t('tasks.new')}
          placeholder={t('tasks.placeholder')}
          value={title}
          disabled={offline}
          onChange={(e) => setTitle(e.target.value)}
        />
        {details ? (
          <>
            <Moment
              label={t('tasks.due')}
              {...due}
              onChange={(date, time) => setDue({ date, time })}
            />
            <Moment
              label={t('tasks.reminder')}
              {...remind}
              onChange={(date, time) => setRemind({ date, time })}
            />
          </>
        ) : (
          <button
            type="button"
            className="link start"
            disabled={offline}
            onClick={() => setDetails(true)}
          >
            {t('tasks.addTime')}
          </button>
        )}
        {(title || editing) && (
          <div className="actions">
            <button type="button" className="ghost" onClick={reset}>
              {t('event.cancel')}
            </button>
            <button type="submit" className="primary">
              {t(editing ? 'event.save' : 'tasks.add')}
            </button>
          </div>
        )}
      </form>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {!list && !error && <p className="muted">{t('state.loading')}</p>}
      {list?.length === 0 && <p className="empty">{t('tasks.empty')}</p>}
      {grouped.map(({ group, tasks }) => (
        <section key={group} aria-label={t(`tasks.${group}`)}>
          {group === 'done' ? (
            <button
              type="button"
              className="group-title"
              aria-expanded={showDone}
              onClick={() => setShowDone(!showDone)}
            >
              {showDone ? '▾' : '▸'} {t('tasks.done')} ({tasks.length})
            </button>
          ) : (
            <h3 className={`group-title ${group}`}>{t(`tasks.${group}`)}</h3>
          )}
          {(group !== 'done' || showDone) && (
            <ul className="rows">
              {tasks.map((task) => (
                <li key={task.id} className={task.done ? 'done' : ''}>
                  <input
                    type="checkbox"
                    className="round"
                    checked={task.done}
                    disabled={offline}
                    aria-label={t('tasks.complete', { title: task.title })}
                    onChange={() => toggle(task)}
                  />
                  <button
                    type="button"
                    className="row-main"
                    disabled={offline}
                    onClick={() => edit(task)}
                  >
                    <strong>{task.title}</strong>
                    {task.due && (
                      <small className={group === 'overdue' ? 'late' : ''}>
                        {t('tasks.dueAt', { when: when(task.due, timeZone) })}
                      </small>
                    )}
                    {task.reminder && !task.done && (
                      <small>⏰ {when(task.reminder, timeZone)}</small>
                    )}
                  </button>
                  <button
                    type="button"
                    className="icon-btn"
                    disabled={offline}
                    aria-label={t('tasks.remove', { title: task.title })}
                    onClick={() => api.deleteTask(task.id).then(load, fail)}
                  >
                    ✕
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>
      ))}
    </Modal>
  );
}

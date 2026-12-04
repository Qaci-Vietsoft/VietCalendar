import type { EventInput, Range, When } from './types';

const YEAR = 366 * 86_400_000;

export interface Series {
  occurrences: { start: number; end: number }[];
  /** A room cannot be held further than 366 days past the first date. */
  tooLong: boolean;
}

/** The dates a repeating event would reserve, using the server's own rules. */
export async function expandSeries(
  when: When,
  repeat: EventInput['repeat'],
): Promise<Series> {
  // Loaded on demand: recurrence and lunar rules are only needed here.
  const { bounds, instances } = await import('./recurrence');
  const [first] = bounds(when);
  const occurrences: Series['occurrences'] = [];
  let tooLong = false;
  const event = { when, repeat } as Parameters<typeof instances>[0];
  instances(event, first! + 2 * YEAR, (next) => {
    const [start, end] = bounds(next);
    if (start! - first! > YEAR) {
      tooLong = true;
      return false;
    }
    occurrences.push({ start: start!, end: end! });
  });
  return { occurrences, tooLong };
}

/** Removes `own` reservations from busy time; reservations never overlap. */
export function subtract(busy: Range[], own: Series['occurrences']) {
  let spans = busy.map((r) => ({
    start: Date.parse(r.start!),
    end: Date.parse(r.end!),
  }));
  for (const cut of own)
    spans = spans.flatMap((s) =>
      cut.end <= s.start || cut.start >= s.end
        ? [s]
        : [
            { start: s.start, end: cut.start },
            { start: cut.end, end: s.end },
          ].filter((p) => p.end > p.start),
    );
  return spans;
}

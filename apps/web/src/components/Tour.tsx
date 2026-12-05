import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { t } from '../i18n';

const STEPS = [
  ['tour.create', '.create'],
  ['tour.grid', '.content'],
  ['tour.people', '.people-search'],
  ['tour.help', '.view-switch'],
] as const;

/** Four short cards beside what they describe; never blocks the page. */
export function Tour({ onDone }: { onDone: () => void }) {
  const [step, setStep] = useState(0);
  const ref = useRef<HTMLDivElement>(null);
  const [key, selector] = STEPS[step]!;
  const last = step === STEPS.length - 1;

  useLayoutEffect(() => {
    const card = ref.current!;
    const place = () => {
      const rect = document.querySelector(selector)?.getBoundingClientRect();
      const { offsetWidth: w, offsetHeight: h } = card;
      const shown = rect && rect.width > 0 && rect.right > 0;
      // Beside a narrow target, inside a wide one, centred without one.
      const x = !shown
        ? (window.innerWidth - w) / 2
        : rect.width > window.innerWidth / 2
          ? rect.left + (rect.width - w) / 2
          : rect.right + 12 + w < window.innerWidth
            ? rect.right + 12
            : rect.right - w;
      const y = !shown
        ? window.innerHeight - h - 96
        : rect.width > window.innerWidth / 2
          ? rect.top + 96
          : rect.right + 12 + w < window.innerWidth
            ? rect.top
            : rect.bottom + 12;
      card.style.left = `${Math.max(8, x)}px`;
      card.style.top = `${Math.max(8, Math.min(y, window.innerHeight - h - 8))}px`;
    };
    place();
    window.addEventListener('resize', place);
    return () => window.removeEventListener('resize', place);
  });

  useEffect(() => {
    const escape = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !e.defaultPrevented) onDone();
    };
    window.addEventListener('keydown', escape);
    return () => window.removeEventListener('keydown', escape);
  }, [onDone]);

  return (
    <div className="tour" ref={ref} role="region" aria-label={t('tour.label')}>
      <h3>{t(`${key}.title`)}</h3>
      <p>{t(`${key}.body`)}</p>
      <footer>
        <span>
          {step + 1} / {STEPS.length}
        </span>
        {!last && (
          <button type="button" onClick={onDone}>
            {t('tour.skip')}
          </button>
        )}
        <button
          type="button"
          className="next"
          onClick={() => (last ? onDone() : setStep(step + 1))}
        >
          {t(last ? 'tour.done' : 'tour.next')}
        </button>
      </footer>
    </div>
  );
}

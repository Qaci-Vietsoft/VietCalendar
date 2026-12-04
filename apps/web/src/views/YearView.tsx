import { parts, ymd } from '../lib/date';
import { MiniMonth } from './MiniMonth';
import type { ViewProps } from './model';

export function YearView(props: ViewProps) {
  const year = parts(props.date).y;
  return (
    <div className="year">
      {Array.from({ length: 12 }, (_, i) => (
        <MiniMonth
          key={i}
          title={`Tháng ${i + 1}`}
          month={ymd(year, i + 1, 1)}
          selected={props.date}
          today={props.today}
          days={props.days}
          onSelect={(d) => props.onSelectDate(d, 'day')}
        />
      ))}
    </div>
  );
}

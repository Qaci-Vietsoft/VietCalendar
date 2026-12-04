import { renderToStaticMarkup } from 'react-dom/server';
import { expect, test } from 'vitest';
import { App } from '../src/App';

test('renders the calendar stub', () => {
  expect(renderToStaticMarkup(<App />)).toContain('<h1>VietCalendar</h1>');
});

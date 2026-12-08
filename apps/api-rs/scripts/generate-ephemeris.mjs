import { writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { URL } from 'node:url';

const require = createRequire(
  new URL('../../../packages/shared/package.json', import.meta.url),
);
const { Seasons, SearchMoonPhase, SunPosition } = require('astronomy-engine');
const day = 86400000;
const offset = 7 * 3600000;
const civil = (date) => Math.floor((date.getTime() + offset) / day);
const month11 = (year) => {
  const solstice = Seasons(year).dec_solstice.date;
  return SearchMoonPhase(0, new Date((civil(solstice) + 1) * day - offset), -32)
    .date;
};
const first = civil(month11(1898));
const last = civil(month11(2100));
const moonYears = new Set(
  Array.from({ length: 203 }, (_, i) => civil(month11(1898 + i))),
);
const moons = [];
for (
  let moon = month11(1898);
  civil(moon) <= last;
  moon = SearchMoonPhase(0, new Date(moon.getTime() + day), 32).date
) {
  const n = civil(moon);
  moons.push([
    n,
    Math.floor(SunPosition(new Date(n * day - offset)).elon / 30),
    moonYears.has(n),
  ]);
}
const terms = [];
for (let n = first; n <= last; n++) {
  const term = Math.floor(
    SunPosition(new Date((n + 1) * day - offset - 1)).elon / 15,
  );
  if (term !== terms.at(-1)?.[1]) terms.push([n, term]);
}
const lines = (rows) => rows.map((r) => JSON.stringify(r)).join(',\n');
writeFileSync(
  new URL('../../../crates/vietcal-core/data/ephemeris.json', import.meta.url),
  `{"moons":[\n${lines(moons)}\n],"terms":[\n${lines(terms)}\n]}\n`,
);

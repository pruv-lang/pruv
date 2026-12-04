// LG-TIME-F output judge. Usage: TZ=UTC node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds lair.ts (the exact source lines at 17101ad5, asserted line by line: src/logic/limit-now.ts
// lines 11-15 and 97-104, src/logic/budget-display.ts lines 19-23, plus one appended line exporting RESET_NEAR_MS and
// `parseIso = s => Date.parse(s)`) and spec.ts, which is lair.ts with the port's rule (README KD-1): every `Date.parse`
// is `isoParse`, Date.parse only on the two ISO forms of R-6k-1 and NaN on any other text. Node strips the types and runs
// the lines as written.
// Encodings (harness.rs prints the same): text is hex (`-` empty); `C` -> RESET_NEAR_MS; `I` -> toISOString `|` the
// parse of it; `Q` -> the parse (`-` for NaN); `A` / `N` -> 1 or 0; `B` -> the minutes.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const show = v => Number.isFinite(v) ? String(v) : '-';

function one(m, c) {
  switch (c.p) {
    case 'C': return String(m.RESET_NEAR_MS);
    case 'I': {
      const d = new Date(c.ms).toISOString();
      return `${d}|${show(m.parseIso(d))}`;
    }
    case 'Q': return show(m.parseIso(unhex(c.text)));
    case 'A': {
      const window = { id: 'grok-free', checkedAt: unhex(c.text) };
      if (c.minutes[0]) window.minutes = c.minutes[1];
      return m.evidenceAlive(window, c.now) ? '1' : '0';
    }
    case 'N': return m.resetIsNear(c.at[0] ? unhex(c.at[1]) : undefined, c.now) ? '1' : '0';
    case 'B': {
      const budget = { used: { activeMs: c.active } };
      if (c.since[0]) budget.activeSince = unhex(c.since[1]);
      return String(m.budgetShownMinutes(budget, c.now));
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${one(ts, c)}\t${one(spec, c)}\n`);
process.stdout.write(out.join(''));

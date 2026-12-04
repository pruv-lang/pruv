// LMAP-DI output judge. Usage: TZ=UTC node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds lair.ts (the exact source lines at 125f84be, asserted line by line: src/logic/write-undo.ts
// lines 4-12 and src/backend/delegation-retention.ts lines 12-44; one file, so `undoSources` needs no import) and
// spec.ts, which is lair.ts with the port's rule (README KD-1): every `Date.parse` is `isoParse`, Date.parse only on the
// ISO forms of R-6k-1 and NaN on any other text. Node strips the types and runs the lines as written.
// Cases carry the records in their TS shape. `referencedCheckpoints` calls `releasedCheckpointAttempt` with the default
// `now = Date.now()`; the judge pins `Date.now` to the case's `now` (the port takes `now` from the host).
// Encodings (harness.rs prints the same): `K` / `H` -> the constant; `U` -> the indices of the returned ops in `ops`,
// comma-joined (`_` none); `R` -> 1 or 0; `F` -> the ids as hex (`-` empty), comma-joined (`_` none).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const list = v => v.length ? v.join(',') : '_';
const realNow = Date.now;

function one(m, c) {
  switch (c.p) {
    case 'K': return String(m.CHECKPOINT_KEEP_REQUESTS);
    case 'H': return String(m.RELEASED_HOLD_MS);
    case 'U': {
      const ops = c.write.ops ?? [];
      return list(m.undoSources(c.write).map(op => ops.indexOf(op)));
    }
    case 'R': return m.releasedCheckpointAttempt(c.item, c.attempt, c.now, c.hold) ? '1' : '0';
    case 'F': {
      Date.now = () => c.now;
      try { return list(m.referencedCheckpoints(c.item).map(hex)); } finally { Date.now = realNow; }
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${one(ts, c)}\t${one(spec, c)}\n`);
process.stdout.write(out.join(''));

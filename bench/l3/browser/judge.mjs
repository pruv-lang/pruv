// LMAP-L output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>|<spec>` line per case on stdout.
// The five pieces run as written (Node strips the types): run.py copies their exact source text out of read-diff.ts,
// takeover.ts, totp.ts and svg-raster.ts at 657ef63e into pieces.ts, because the whole files import Electron and the
// app's text modules. No known difference needs a spec column here, so both columns are the TS answer.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const { baselineProblem, mostlyChanged, takeoverBlocks, secondsLeft, rasterSide } =
  await import(pathToFileURL(join(lair, 'pieces.ts')).href);

const meta = m => ({ sessionId: m.session, doc: m.doc, restoreGen: m.restore, shareGen: m.share });

function one(c) {
  if (c.p === 'B') {
    const base = c.kind === 0 ? null : c.kind === 1 ? 'over' : { ...meta(c.b), keys: [], refs: [], nodes: [] };
    return String(baselineProblem(base, meta(c.m)));
  }
  // mostlyChanged reads only the two lengths of the plan.
  if (c.p === 'M') return String(mostlyChanged({ added: { length: c.a }, removed: { length: c.r }, same: 0, reuse: new Map() }, c.b, c.n));
  if (c.p === 'T') return String(takeoverBlocks(c.op));
  if (c.p === 'S') return String(secondsLeft({ secret: 'A', algorithm: 'SHA1', digits: 6, period: c.period }, c.now));
  if (c.p === 'R') return String(rasterSide(Number(c.v)));
  throw new Error('bad case');
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => { const v = one(c); return `${v}|${v}`; }).join('\n') + '\n');

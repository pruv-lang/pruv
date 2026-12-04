// LMAP-CF output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts]
// Runs the exact Lair lines (LMAP-O form: run.py checks every cut piece is a run of lines of the cabeafa5 copy) with the
// types stripped. Per case it prints `<expected index>\t<harness line>`:
//  - host prep: hostFlat(text) is the first line of `bigrams` (normalizeMemoryText, NFC, toLowerCase, keep \p{L}\p{N}),
//    wrapped in a judge function. The flat texts go to the ports as UTF-8 hex.
//  - expected: findSimilarMemory on the raw texts (fresh row objects per case, so the WeakMap cache never carries over)
//    and again on the host-prepared flat texts; both must agree (the judge stops otherwise), so the ports and the TS
//    logic see the same host-prepared text.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const sim = readFileSync(join(lair, 'src/backend/memory-similarity.ts'), 'utf8');
const mem = readFileSync(join(lair, 'src/shared/common-memory.ts'), 'utf8');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (text, start, what) => cut(text, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const line = (text, start, what) => cut(text, new RegExp(`^${start}.*$`, 'm'), what);

const flatLine = line(sim, '  const flat = ', 'bigrams flat line');
const pieces = [
  block(mem, 'export function normalizeMemoryText\\(', 'normalizeMemoryText'),
  line(sim, 'const MIN_CONTAINMENT = ', 'MIN_CONTAINMENT'),
  line(sim, 'const MIN_SHARED = ', 'MIN_SHARED'),
  block(sim, 'function bigrams\\(', 'bigrams'),
  line(sim, 'const gramsOf = ', 'gramsOf'),
  block(sim, 'export function findSimilarMemory', 'findSimilarMemory'),
  flatLine,
];
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}
const source = pieces.slice(0, 6).join('\n') + '\nexport function hostFlat(text) {\n' + flatLine + '\n  return flat;\n}\n';
const m = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(source)));

const hex = s => Buffer.from(s, 'utf8').toString('hex');
const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const flats = [c.c, ...c.t].map(m.hostFlat);
  if (flats.some(f => f !== Buffer.from(f, 'utf8').toString('utf8'))) throw new Error('judge: flat text is not UTF-8 clean');
  const rows = c.t.map(text => ({ text }));
  const raw = rows.indexOf(m.findSimilarMemory(c.c, rows));
  const flatRows = flats.slice(1).map(text => ({ text }));
  const viaFlat = flatRows.indexOf(m.findSimilarMemory(flats[0], flatRows));
  if (raw !== viaFlat) throw new Error(`judge: raw ${raw} vs host-prepared ${viaFlat} on ${JSON.stringify(c)}`);
  out.push(`${raw}\t` + ['C', ...flats.map(f => 'x' + hex(f))].join(' '));
}
process.stdout.write(out.join('\n') + '\n');

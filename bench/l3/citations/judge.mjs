// LMAP-AE output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts] -> one expected line per case.
// evidence.ts has no imports, but the judge still runs the exact source lines cut out of the 657ef63e copy (LMAP-O form:
// run.py checks every cut line against the copy line by line), with the types stripped (node:module
// stripTypeScriptTypes). Text arrives as UTF-16 units, so lone surrogates reach the TS as they would in a JS string.
// Output: P -> `none` | `s,c`; K -> the key; X -> `a,b;a,b;..`; F -> `s,c,start,end;..`; U -> `s,c;..`.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const evidence = readFileSync(join(lair, 'src/shared/evidence.ts'), 'utf8');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (start, what) => cut(evidence, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const line = (start, what) => cut(evidence, new RegExp(`^${start}.*$`, 'm'), what);

const pieces = [
  line('export interface CiteRef ', 'CiteRef'),
  block('export interface CiteMatch ', 'CiteMatch'),
  line('const GROUP = ', 'GROUP'),
  line('const ONE = ', 'ONE'),
  line('export const CITE_PATTERN_SOURCE = ', 'CITE_PATTERN_SOURCE'),
  block('export function parseCiteKey\\(', 'parseCiteKey'),
  line('export const citeKey = ', 'citeKey'),
  block('export function excludedRanges\\(', 'excludedRanges'),
  block('function findClose\\(', 'findClose'),
  block('export function findCitations\\(', 'findCitations'),
  block('export function uniqueCitations\\(', 'uniqueCitations'),
];
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}
const source = pieces.join('\n');
const m = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(source)));

// The regex source is a fixed judge input (not ported): pin it, so a changed GROUP in a later Lair shows up here.
const GROUP_SOURCE = String.raw`\[\s*S(\d{1,6})-(\d{1,6})(?:\s*,\s*S\d{1,6}-\d{1,6})*\s*\]`;
if (m.CITE_PATTERN_SOURCE !== GROUP_SOURCE) throw new Error(`judge: CITE_PATTERN_SOURCE changed: ${m.CITE_PATTERN_SOURCE}`);

const str = units => { let s = ''; for (let i = 0; i < units.length; i += 4096) s += String.fromCharCode(...units.slice(i, i + 4096)); return s; };
const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  switch (c.p) {
    case 'P': { const r = m.parseCiteKey(str(c.u)); out.push(r === undefined ? 'none' : `${r.s},${r.c}`); break; }
    case 'K': out.push(m.citeKey({ s: c.s, c: c.c })); break;
    case 'X': out.push(m.excludedRanges(str(c.u)).map(([a, b]) => `${a},${b}`).join(';')); break;
    case 'F': out.push(m.findCitations(str(c.u)).map(h => `${h.s},${h.c},${h.start},${h.end}`).join(';')); break;
    case 'U': out.push(m.uniqueCitations(str(c.u)).map(h => `${h.s},${h.c}`).join(';')); break;
    default: throw new Error(`bad case ${c.p}`);
  }
}
process.stdout.write(out.join('\n') + '\n');

// LMAP-FN output judge. Usage: node judge.mjs <lair copy dir> <in.json> [--print-cuts | --spec].
// The judge runs the exact source lines cut out of the d4ba65e3 copy of src/backend/store-memory-expiry.ts (LMAP-O
// form: run.py checks every cut line against the copy line by line), with the types stripped (node:module
// stripTypeScriptTypes). Run it with the TZ of the cases (run.py groups the cases by `tz`).
// Glue lines (not Lair code): the fake `db` answering one row, the `Date.parse` spy (the zoned ms before `readable`)
// and the host's local half for `F` (the `new Date(y, m - 1, d, h, mi)` of LOCAL's parts and its round trip, i.e.
// Lair lines 41-42 as the host runs them: LMAPBB-G2).
// Cases:
//   {p: 'F', v, tz}  migrateMemoryExpiry on one row with expires_at v -> the written value or `-`, then a tab, the
//                    host's local ms and same flag (`0 0` when LOCAL does not match the trimmed text)
//   {p: 'C', v}      CANONICAL.test(v) -> true / false
//   {p: 'Z', v}      canonical(v): the value Date.parse gave on the zoned path -> ms, or `none` (no zoned read / NaN)
//   {p: 'P', v}      LOCAL.exec(v.trim()) + validParts -> `y,m,d,h,mi` or `none`
//   {p: 'T', ms}     readable(ms) -> the text or `none`
// --spec is the spec judge (README KD rows): KD-1 the non-ASCII characters JS `trim` removes read as `#`.
import { readFileSync as readHost } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, inPath, flag] = process.argv.slice(2);
const src = readHost(join(lair, 'src/backend/store-memory-expiry.ts'), 'utf8');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (start, what) => cut(src, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const line = (start, what) => cut(src, new RegExp(`^${start}.*$`, 'm'), what);

const pieces = [
  line('const WITH_OFFSET = ', 'WITH_OFFSET'),
  line('const LOCAL = ', 'LOCAL'),
  line('const CANONICAL = ', 'CANONICAL'),
  line('const MIN_MS = ', 'MIN_MS'),
  line('const MAX_MS = ', 'MAX_MS'),
  block('function validParts\\(', 'validParts'),
  block('function readable\\(', 'readable'),
  block('function canonical\\(', 'canonical'),
  block('export function migrateMemoryExpiry\\(', 'migrateMemoryExpiry'),
];
if (flag === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}
const spec = flag === '--spec';

const J = { parsed: null, wrote: null, row: null };
const parse = Date.parse;
Date.parse = s => (J.parsed = parse(s));
globalThis.__judge = J;
const glue = ['export { WITH_OFFSET, LOCAL, CANONICAL, validParts, readable, canonical };'];
const m = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(pieces.join('\n') + '\n' + glue[0])));

const db = {
  prepare(sql) {
    const own = sql.includes('common_memories ');
    return { all: () => (own ? [J.row] : []), run: (fixed, seq) => { J.wrote = fixed; } };
  },
};
// KD-1: the non-ASCII characters JS reads as whitespace or line ends.
const UWS = /[\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000\ufeff]/g;
const txt = s => (spec ? s.replace(UWS, '#') : s);

function host(v) {
  const l = m.LOCAL.exec(v.trim());
  if (!l) return '0\t0';
  const [y, mo, d] = [1, 2, 3].map(at => Number(l[at]));
  const h = l[4] === undefined ? 23 : Number(l[4]);
  const mi = l[5] === undefined ? 59 : Number(l[5]);
  const at = new Date(y, mo - 1, d, h, mi);
  const same = at.getFullYear() === y && at.getMonth() === mo - 1 && at.getDate() === d && at.getHours() === h && at.getMinutes() === mi;
  return `${Number.isFinite(at.getTime()) ? at.getTime() : 0}\t${same ? 1 : 0}`;
}

const out = [];
for (const c of JSON.parse(readHost(inPath, 'utf8'))) {
  switch (c.p) {
    case 'F': {
      J.row = { seq: 1, expires_at: txt(c.v) };
      J.wrote = null;
      m.migrateMemoryExpiry(db);
      out.push(`${J.wrote ?? '-'}\t${host(c.v)}`);
      break;
    }
    case 'C': out.push(String(m.CANONICAL.test(c.v))); break;
    case 'Z': {
      J.parsed = null;
      m.canonical(txt(c.v));
      out.push(J.parsed === null || Number.isNaN(J.parsed) ? 'none' : String(J.parsed));
      break;
    }
    case 'P': {
      const l = m.LOCAL.exec(txt(c.v).trim());
      let r = 'none';
      if (l) {
        const [y, mo, d] = [1, 2, 3].map(at => Number(l[at]));
        const h = l[4] === undefined ? 23 : Number(l[4]);
        const mi = l[5] === undefined ? 59 : Number(l[5]);
        if (m.validParts(y, mo, d, h, mi)) r = `${y},${mo},${d},${h},${mi}`;
      }
      out.push(r);
      break;
    }
    case 'T': out.push(m.readable(c.ms) ?? 'none'); break;
    default: throw new Error(`bad case ${c.p}`);
  }
}
process.stdout.write(out.join('\n') + '\n');

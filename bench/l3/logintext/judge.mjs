// LMAP-BO output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>\t<host>` line
// per case.
// run.py's lair copy holds (all asserted against the Lair checkout at 62c32494, README "Pieces"):
//   agy.ts      src/backend/agy-login.ts lines 29-32 and 79-105 as written, then the onData / scanUrl / submit lines the
//               ports cover, copied verbatim (each asserted to occur in the source) into small exported glue fns
//   claude.ts   src/backend/claude-login.ts lines 14-16, 58-64, 67-71 and 74 as written, `basename` / `dirname` from
//               node:path, `wire` / `WireError` stand-ins, and line 193 verbatim in a glue fn
//   spec1.*     KD-1: `\s` / `\S` / `trim()` are ASCII 9..13 and 32
//   spec.*      spec1 + KD-3 (lastLines' `slice(0, 300)` keeps whole code points) + KD-4 (the query tail does not
//               start inside a pair)
// The kd column: KD1 when lair and spec1 differ, KD3 / KD4 when spec1 and spec differ (T / Q cases), LS when a spec
// result holds a lone surrogate (no case should), '-' otherwise. The port is judged against spec.
// `host` is what the host computes before the port runs: D `raw.trim()` (hex), G `basename(home)`,
// `basename(dirname(home))`, `basename(dirname(dirname(home)))` (hex, comma joined); '-' for other cases.
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes ('-' when empty), a bool 0 / 1, a list of
// texts their hexes joined by ',' ('-' when empty).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { basename, dirname, join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [];
for (const p of ['', 'spec1.', 'spec.']) mods.push({ agy: await load(p + 'agy.ts'), claude: await load(p + 'claude.ts') });

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hx = s => (s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex'));
const lst = v => (v.length ? v.map(hx).join(',') : '-');
const b = v => (v ? '1' : '0');

function one(m, c) {
  const t = unhex(c.text ?? '-');
  switch (c.p) {
    case 'C': return m.agy.constants().join(',');
    case 'Q': { const [replies, tail] = m.agy.judgeQuery(unhex(c.tail), t); return hx(replies) + '|' + hx(tail); }
    case 'P': return String(m.agy.judgePartial(t));
    case 'A': return hx(m.agy.judgeClean(t));
    case 'M': return b(m.agy.judgeMethod(t));
    case 'U': return lst(m.agy.judgeUrls(t, c.settled === 1));
    case 'K': return lst(m.agy.judgeLinks(t));
    case 'D': return b(m.agy.judgeCode(t.trim()));
    case 'W': return b(m.claude.judgePage(t));
    case 'G': return b(m.claude.judgeGuard(c.cfg === '?' ? undefined : unhex(c.cfg), unhex(c.home), unhex(c.id)));
    case 'T': return hx(m.claude.judgeLast(t));
    case 'X': return b(m.claude.judgeWrong(t));
    case 'V': { const u = m.claude.judgeLogin(t); return (u === undefined ? '0|' : '1|') + hx(u ?? ''); }
    default: throw new Error('bad case ' + c.p);
  }
}

function host(c) {
  if (c.p === 'D') return hx(unhex(c.text).trim());
  if (c.p === 'G') { const h = unhex(c.home); return [basename(h), basename(dirname(h)), basename(dirname(dirname(h)))].map(hx).join(','); }
  return '-';
}

// a lone surrogate in a result: UTF-16 text that does not survive a UTF-8 round trip
function lone(c) {
  const t = unhex(c.text ?? '-');
  const m = mods[2];
  const outs = c.p === 'Q' ? m.agy.judgeQuery(unhex(c.tail), t) : c.p === 'T' ? [m.claude.judgeLast(t)] : [];
  return outs.some(s => !s.isWellFormed());
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => {
  const raw = mods.map(m => one(m, c));
  const kd = raw[0] !== raw[1] ? 'KD1' : raw[1] !== raw[2] ? (c.p === 'Q' ? 'KD4' : 'KD3') : lone(c) ? 'LS' : '-';
  return `${raw[0]}\t${raw[2]}\t${kd}\t${host(c)}`;
});
process.stdout.write(lines.join('\n') + '\n');

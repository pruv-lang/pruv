// LMAP-DJ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds bound.ts: sessionThreads, excludedFromBound, boundSessionIndex and boundThreadIndex of Lair
// 125f84be src/backend/engine-import/bound.ts, the exact source lines asserted line by line (the type-only import is not
// copied). Node strips the types and runs the lines as written. spec_bound.ts is the same text with the two known
// differences edited in (README.md "Intent / bug / accident"): KD-1 `if (origin && origin.engine)`, KD-2
// `session.engine || 'codex'`.
//
// A B case prints `<keys>|<at>`: keys = boundThreadIndex in insertion order, each `x` + UTF-8 hex, comma-joined; at = for
// each of those keys the index of the session boundSessionIndex maps it to. The Map's key order must equal the Set's
// (both first-seen); a mismatch prints `ORDER`. An E case prints 0/1 of excludedFromBound.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('bound.ts');
const spec = await load('spec_bound.ts');

const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');

function run(m, c) {
  if (c.p === 'E') return m.excludedFromBound(c.session, () => c.host) ? '1' : '0';
  // isTemporary: the host's lookup by session id, here the case's host flags
  const hostTemp = new Set(c.sessions.filter((_, i) => c.host[i]).map(s => s.id));
  const isTemporary = id => hostTemp.has(id);
  const set = m.boundThreadIndex(c.sessions, isTemporary);
  const map = m.boundSessionIndex(c.sessions, isTemporary);
  const keys = [...set];
  const mk = [...map.keys()];
  if (mk.length !== keys.length || mk.some((k, i) => k !== keys[i])) return 'ORDER';
  const idx = new Map(c.sessions.map((s, i) => [s.id, i]));
  return keys.map(hx).join(',') + '|' + keys.map(k => idx.get(map.get(k))).join(',');
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => `${run(ts, c)}\t${run(spec, c)}`).join('\n') + '\n');

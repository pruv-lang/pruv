// LMAP-DZ / LMAP-ABO output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds stamps.ts, cut from Lair dc75b4738 by line number and checked by sha256 (run.py RANGES):
// EXPIRY_TIMER_MAX_DELAY_MS of src/shared/common-memory.ts (its `export` dropped), the ExpiryEdge interface and
// createChangeStamps of src/backend/change-stamps.ts, plus a `ChangeStampFields` type alias (the imports are not cut).
// Node strips the types and runs the lines as written. spec.ts is stamps.ts with KD-1 edited in (README.md "Intent /
// bug / accident"). setTimeout / clearTimeout / Date.now are replaced by a fake clock and timer list per case.
//
//   S case: createChangeStamps(start, edge?) driven by ops; the log is the edge calls and fields results in order:
//           C closed(), N next(), T<delay> setTimeout, Y notify(), F<bits>,<commonMemory>,<edges>,<rules> fields()
//           (bits 1 = commonMemoryStamp key present, 2 = commonMemoryEdges key present; absent numbers print 0).
//           ops: m memoryChanged(), e memoryChanged(true), r rulesChanged(), f fields(), x fire the pending timer (if
//           any), l after dispose() call the last timer callback ever made (if any), d dispose(). Each op sets the
//           clock (now) and the edge answers (closed, next: 0 undefined / 1 text / 2 throw) seen during it.
//   D case: one fields() on a fresh stamps with an open edge answering next() -> the setTimeout delay, or -1
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [await load('stamps.ts'), await load('spec.ts')];

function drive(m, start, hasEdge, ops) {
  const log = [];
  let cur = ops[0] ?? { now: 0 };
  let pending = null, last = null, disposed = false;
  globalThis.setTimeout = (fn, d) => { log.push('T' + d); const h = { fn }; pending = h; last = h; return h; };
  globalThis.clearTimeout = h => { if (pending === h) pending = null; };
  Date.now = () => cur.now;
  const edge = hasEdge ? {
    next() { log.push('N'); if (cur.nk === 2) throw new Error('next'); return cur.nk === 1 ? cur.text : undefined; },
    closed() { log.push('C'); return Boolean(cur.closed); },
    notify() { log.push('Y'); },
  } : undefined;
  const s = m.createChangeStamps(start, edge);
  for (const op of ops) {
    cur = op;
    if (op.k === 'm') s.memoryChanged();
    else if (op.k === 'e') s.memoryChanged(true);
    else if (op.k === 'r') s.rulesChanged();
    else if (op.k === 'f') {
      const f = s.fields();
      const bits = ('commonMemoryStamp' in f ? 1 : 0) + ('commonMemoryEdges' in f ? 2 : 0);
      log.push(`F${bits},${f.commonMemoryStamp ?? 0},${f.commonMemoryEdges ?? 0},${f.rulesStamp}`);
    } else if (op.k === 'x') {
      if (pending) { const h = pending; pending = null; h.fn(); }
    } else if (op.k === 'l') {
      if (disposed && last) last.fn();
    } else if (op.k === 'd') { s.dispose(); disposed = true; }
  }
  return log;
}

function run(m, c) {
  if (c.p === 'D') {
    const log = drive(m, 0, 1, [{ k: 'f', now: c.now, closed: 0, nk: c.has ? 1 : 0, text: c.text }]);
    const t = log.find(x => x.startsWith('T'));
    return t ? t.slice(1) : '-1';
  }
  const log = drive(m, c.start, c.edge, c.ops);
  return log.length ? log.join(' ') : '_';
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(mods.map(m => run(m, c)).join('\t'));
process.stdout.write(out.join('\n') + '\n');

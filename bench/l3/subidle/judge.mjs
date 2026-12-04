// LMAP-CZ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>` line per case on stdout.
// run.py's lair copy holds lair.ts: the exact Lair a5814a70 lines of SUB_SESSION_LIMITS (sub-session-types.ts l9),
// hasOpenWait (browser-wait.ts l18-21), runningLimitOf / hasOpenQuestion / isIdle (sub-sessions.ts l62-84) and childWait
// (sub-sessions.ts l548-552), each asserted line by line against the source. Only types are erased (Node type stripping).
// Encodings (harness.rs prints the same): `L` -> the limit; `Q` / `W` / `I` -> 1 / 0; `C` -> `<sessionId hex>|<title hex>|1`
// (`-` for ''). Codes are README.md's tables.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hex = s => s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex');

const WAIT = ['waiting', 'returned', 'closed'];
const QUEUE = ['pending', 'held', 'waiting'];
const DELEG = ['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown'];
const ORIGIN = ['tool', 'direct'];
const PLAN = ['pending', 'approved', 'dismissed', 'superseded'];
const TURN = ['running', 'waiting-approval', 'stopping', 'completed', 'failed', 'interrupted', 'unknown'];

// a turn as run.py describes it: status code, plan code (-1 none), questions (null: no field), browser
// (null: no field, {waits: null}: no waits field, {waits: [codes]})
function turn(t) {
  const r = { id: 't', status: TURN[t.status] };
  if (t.plan >= 0) r.plan = { status: PLAN[t.plan] };
  if (t.questions !== null) r.asyncQuestions = Array.from({ length: t.questions }, (_, k) => ({ id: `q${k}` }));
  if (t.browser !== null) r.browser = t.browser.waits === null ? {} : { waits: t.browser.waits.map(s => ({ state: WAIT[s] })) };
  return r;
}

function one(c) {
  switch (c.p) {
    case 'L': return String(m.runningLimitOf(c.set ? { subSessionRunning: c.n } : {}));
    case 'Q': return m.hasOpenQuestion(c.turn === null ? undefined : turn(c.turn)) ? '1' : '0';
    case 'W': return m.hasOpenWait(c.turn === null ? undefined : turn(c.turn)) ? '1' : '0';
    case 'I': {
      const s = { id: 'child', turns: c.turns.map(turn) };
      if (c.queue !== null) s.queue = c.queue.map(q => ({ id: 'r', state: QUEUE[q] }));
      if (c.deleg !== null) s.delegations = c.deleg.map(([st, o]) => o < 0 ? { status: DELEG[st] } : { status: DELEG[st], origin: ORIGIN[o] });
      const deps = {
        isRunning: id => { if (id !== 'child') throw new Error('id'); return !!c.running; },
        recoveryReserved: x => { if (x !== s) throw new Error('session'); return !!c.recovery; },
        mainApplyReserved: x => { if (x !== s) throw new Error('session'); return !!c.apply; },
      };
      return m.isIdle(s, deps) ? '1' : '0';
    }
    case 'C': case 'D': {
      const parentId = unhex(c.parent);
      const child = { id: 'child', parent: { sessionId: parentId } };
      const deps = { session: id => { if (id !== parentId) throw new Error('id'); return c.title === null ? undefined : { id, title: unhex(c.title) }; } };
      const r = m.childWait(child, deps);
      if (Object.keys(r).join() !== 'sessionId,title,children') throw new Error('shape ' + JSON.stringify(r));
      return `${hex(r.sessionId)}|${hex(r.title)}|${r.children ? 1 : 0}`;
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(c)}\n`);

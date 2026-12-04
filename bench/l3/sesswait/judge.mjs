// LMAP-DN output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>` line per case on stdout.
// run.py's lair copy holds lair.ts: one glue line (a `wire` stub: the i18n key builder is host text, not ported) and the
// exact Lair 2b94c19e lines of RUNNING (requests/common.ts l13), ATTACHMENTS_PER_REQUEST (shared/session-run.ts l7),
// SESSION_RUN_BLOCK_CODES (shared/session-run.ts l15), livePending / waitingKind (pending-approval.ts l6-21) and
// ENDING_TEXT / ENDING_WIRE / sessionRunOf (backend/session-run.ts l9, l12, l15-20), each asserted line by line against
// the source. Only types are erased (Node type stripping).
// Encodings (harness.rs prints the same): `R` -> 1 / 0; `P` -> the pending approval's index in last.approvals (-1 none);
// `K` -> 0 undefined, 1 'approval', 2 'question'; `S` -> `<block code or -1>|<attachSlots>`; `C` -> `16|8`.
// Codes are README.md's tables.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const TURN = ['running', 'waiting-approval', 'stopping', 'completed', 'failed', 'interrupted', 'unknown'];
const STATUS = ['pending', 'accepted', 'declined', 'expired'];
const KIND = ['command', 'file-change', 'question', 'elicitation', 'browser-origin', 'browser-handoff', 'browser-action', 'mcp-tool', 'app-action'];
const TERM = ['working', 'waiting', 'asking', 'ended'];
const WAIT = [undefined, 'approval', 'question'];

if (m.SESSION_RUN_BLOCK_CODES.length !== 8) throw new Error('block codes');

// a session as run.py describes it: `earlier` turns before the last, `last` null (no turns at all) or {status, approvals:
// null (no field) | [[status, kind]]}, `terminal` null (none) | {state: -1 (no field) | code}
function session(c) {
  const turns = Array.from({ length: c.last === null ? 0 : c.earlier ?? 0 }, (_, k) => ({
    id: `e${k}`, status: TURN[k % 7], approvals: [{ id: `ea${k}`, kind: 'command', status: 'pending' }] }));
  if (c.last !== null) {
    const t = { id: 'last', status: TURN[c.last.status] };
    if (c.last.approvals !== null) t.approvals = c.last.approvals.map(([st, k], i) => ({ id: `a${i}`, attemptId: 'x', kind: KIND[k], status: STATUS[st] }));
    turns.push(t);
  }
  const s = { id: 's', turns };
  if (c.terminal !== null && c.terminal !== undefined) s.terminal = c.terminal.state < 0 ? {} : { state: TERM[c.terminal.state] };
  return s;
}

function one(c) {
  switch (c.p) {
    case 'R': return m.RUNNING.has(TURN[c.status]) ? '1' : '0';
    case 'P': {
      const s = session(c);
      const r = m.livePending(s);
      if (r.last !== s.turns.at(-1)) throw new Error('last');
      if (r.approval === undefined) return '-1';
      const i = s.turns.at(-1).approvals.indexOf(r.approval);
      if (i < 0) throw new Error('approval identity');
      return String(i);
    }
    case 'K': return String(WAIT.indexOf(m.waitingKind(session(c))));
    case 'S': {
      const locked = c.locked < 0 ? undefined : { code: m.SESSION_RUN_BLOCK_CODES[c.locked], text: 'locked text' };
      const r = m.sessionRunOf({ ...(locked ? { locked } : {}), ending: !!c.ending, storageError: c.storage, steerFiles: !!c.steer, pending: c.pending });
      if (r.steerFiles !== !!c.steer) throw new Error('steerFiles');
      if (locked && r.block !== locked) throw new Error('locked identity');
      if (!locked && r.block?.code === 'storage' && r.block.text !== c.storage) throw new Error('storage text');
      if (!locked && r.block?.code === 'ending' && r.block.text !== m.ENDING_TEXT) throw new Error('ending text');
      return `${r.block ? m.SESSION_RUN_BLOCK_CODES.indexOf(r.block.code) : -1}|${r.attachSlots}`;
    }
    case 'C': return `${m.ATTACHMENTS_PER_REQUEST}|${m.SESSION_RUN_BLOCK_CODES.length}`;
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(c)}\n`);

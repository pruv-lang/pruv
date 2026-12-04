// LMAP-DR output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds lair.ts: the exact Lair 74dc1179 lines of hasOpenQuestion (sub-sessions.ts l67-73) and
// SummaryParts + sessionSummary (session-summary.ts l6-79), each asserted line by line against the source. Only types
// are erased (Node type stripping). The record is read back as `queued|held|compacting|summarizing|delegating|
// delegatingCommands|workingSince|bits` (workingSince hex, `~` for '', `N` absent; bits unread 1, asking 2,
// chatFolderPath 4, parentId 8, openQuestion 16), the same form harness.rs prints.
// <ts> runs the lines as they are (JS `<` = UTF-16 order). <spec> runs the same lines on the stamps mapped to fixed-width
// hex code points (string order there = code-point order = UTF-8 byte order) and maps the winner back: KD-1.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const hex = s => s === '' ? '~' : Buffer.from(s, 'utf8').toString('hex');
const QUEUE = ['pending', 'held', 'waiting'];
const TURN = ['running', 'waiting-approval', 'stopping', 'completed', 'failed', 'interrupted', 'unknown'];
const COMP = ['running', 'completed', 'failed', 'interrupted', 'unknown'];
const DELEG = ['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown'];
const MODE = ['research', 'generate', 'command', 'write', 'check'];
const ATTN = ['approval', 'question', 'failed', 'unknown', 'held', 'result', 'delegation', 'plan', 'checks', 'schedule',
  'sync', 'budget', 'browser-wait'];
const SYNC = ['conflict', 'failing'];

const cpKey = s => Array.from(s, ch => ch.codePointAt(0).toString(16).padStart(6, '0')).join('');

function one(c, stamp) {
  const back = new Map();
  const at = s => { const k = stamp(s); back.set(k, s); return k; };
  const session = {
    id: 'sess', title: 'T', projectPath: c.project, createdAt: 'c', updatedAt: 'u',
    turns: c.turns.map((t, k) => {
      const r = { id: `t${k}`, status: TURN[t.status], createdAt: at(t.at) };
      if (t.q !== null) r.asyncQuestions = Array.from({ length: t.q }, (_, j) => ({ id: `q${j}` }));
      return r;
    }),
  };
  if (c.queue !== null) session.queue = c.queue.map(q => ({ id: 'r', state: QUEUE[q] }));
  if (c.comps !== null) session.compactions = c.comps.map(x => ({ status: COMP[x.status], ...(x.kind ? { kind: 'summary' } : {}), createdAt: at(x.at) }));
  if (c.delegs !== null) session.delegations = c.delegs.map(x => ({ status: DELEG[x.status], mode: MODE[x.mode], createdAt: at(x.at) }));
  if (c.folder !== null) session.chatFolder = { root: '/r', ...(c.folder.path !== null ? { path: c.folder.path } : {}), ...(c.folder.made ? { made: true } : {}) };
  if (c.parent) session.parent = { sessionId: 'parent-1' };
  const attention = c.attn.map(a => ({ kind: ATTN[a.kind], ...(a.sync !== null ? { sync: SYNC[a.sync] } : {}) }));
  const parts = { commentCount: 0, syncForeign: undefined, approval: 'ask', locked: { lockedReason: undefined }, ending: false,
    sourceRoot: undefined, parentLive: c.live, running: c.running };
  const r = m.sessionSummary(session, attention, parts);
  if (r.chatFolderPath !== undefined && r.chatFolderPath !== c.project) throw new Error('chatFolderPath');
  if (r.parentId !== undefined && r.parentId !== 'parent-1') throw new Error('parentId');
  for (const [k, v] of [['unread', true], ['asking', true], ['openQuestion', true], ['compacting', true], ['summarizing', true]]) {
    if (r[k] !== undefined && r[k] !== v) throw new Error(k);
  }
  const ws = r.workingSince === undefined ? 'N' : hex(back.get(r.workingSince));
  const bits = (r.unread ? 1 : 0) + (r.asking ? 2 : 0) + (r.chatFolderPath !== undefined ? 4 : 0) + (r.parentId !== undefined ? 8 : 0)
    + (r.openQuestion ? 16 : 0);
  return [r.queued ?? 0, r.held ?? 0, r.compacting ? 1 : 0, r.summarizing ? 1 : 0, r.delegating ?? 0, r.delegatingCommands ?? 0,
    ws, bits].join('|');
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(c, s => s)}\t${one(c, cpKey)}\n`);

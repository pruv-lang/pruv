// LMAP-XP output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds lair.ts: the exact Lair dc75b4738 lines of hasOpenQuestion (sub-sessions.ts l71-77) and
// SummaryParts + sessionSummary (session-summary.ts l6-83), each asserted line by line against the source. Only types
// are erased (Node type stripping). The record is read back as `queued|held|compacting|summarizing|delegating|
// delegatingCommands|since|flags`, the form harness.rs prints: since `N` (absent) or `T0` / `C<j>` / `D<j>` + `:` + the
// stamp in hex (`~` for ''); flags five 0/1 digits unread, asking, chatFolderPath, parentId, openQuestion. Stamps are
// passed as String objects, so the winner's identity names the source (JS `<` still compares the text).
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
  const at = (s, from) => { const k = new String(stamp(s)); back.set(k, `${from}:${hex(s)}`); return k; };
  const session = {
    id: 'sess', title: 'T', projectPath: c.project, createdAt: 'c', updatedAt: 'u',
    turns: c.turns.map((t, k) => {
      const r = { id: `t${k}`, status: TURN[t.status], createdAt: at(t.at, 'T0') };
      if (t.q !== null) r.asyncQuestions = Array.from({ length: t.q }, (_, j) => ({ id: `q${j}` }));
      return r;
    }),
  };
  if (c.queue !== null) session.queue = c.queue.map(q => ({ id: 'r', state: QUEUE[q] }));
  if (c.comps !== null) session.compactions = c.comps.map((x, k) => ({ status: COMP[x.status], ...(x.kind ? { kind: 'summary' } : {}), createdAt: at(x.at, `C${k}`) }));
  if (c.delegs !== null) session.delegations = c.delegs.map((x, k) => ({ status: DELEG[x.status], mode: MODE[x.mode], createdAt: at(x.at, `D${k}`) }));
  if (c.folder !== null) session.chatFolder = { root: '/r', ...(c.folder.path !== null ? { path: c.folder.path } : {}), ...(c.folder.made ? { made: true } : {}) };
  if (c.parent) session.parent = { sessionId: 'parent-1' };
  const attention = c.attn.map(a => ({ kind: ATTN[a.kind], ...(a.sync !== null ? { sync: SYNC[a.sync] } : {}) }));
  const parts = { commentCount: 0, syncForeign: undefined, approval: 'ask', locked: { lockedReason: undefined }, ending: false,
    sourceRoot: undefined, parentLive: c.live, running: c.running, effectiveAutoCompact: null };
  const r = m.sessionSummary(session, attention, () => false, parts);
  if (r.chatFolderPath !== undefined && r.chatFolderPath !== c.project) throw new Error('chatFolderPath');
  if (r.parentId !== undefined && r.parentId !== 'parent-1') throw new Error('parentId');
  for (const [k, v] of [['unread', true], ['asking', true], ['openQuestion', true], ['compacting', true], ['summarizing', true]]) {
    if (r[k] !== undefined && r[k] !== v) throw new Error(k);
  }
  if (r.workingSince !== undefined && !back.has(r.workingSince)) throw new Error('workingSince');
  const since = r.workingSince === undefined ? 'N' : back.get(r.workingSince);
  // RowFlags, field by field
  const flags = [r.unread, r.asking, r.chatFolderPath !== undefined, r.parentId !== undefined, r.openQuestion]
    .map(v => v ? '1' : '0').join('');
  return [r.queued ?? 0, r.held ?? 0, r.compacting ? 1 : 0, r.summarizing ? 1 : 0, r.delegating ?? 0, r.delegatingCommands ?? 0,
    since, flags].join('|');
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(c, s => s)}\t${one(c, cpKey)}\n`);

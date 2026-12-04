// LMAP-DT output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<lair>\t<spec>` line per case.
// run.py's lair copy holds lair.ts: glue lines (a `wire` / `WireError` stub: the i18n key builder and the error type
// are host side, not ported) and the exact Lair 74dc1179 lines of RUNNING (requests/common.ts l13) and deleteBlocker /
// keptFilesOf (session-delete-block.ts l6-36), each asserted line by line against the source. Only types are erased
// (Node type stripping).
// Encodings (harness.rs prints the same): `D` -> the block code (README table, 0 none); `F` -> the kept files' indices
// in the flat host layout (turns' lists, queue items' lists, pendingAttachments, excludedScenes), `-` none.
// The spec column is the same for `D`; for `F` it folds ids with ASCII A-Z only (KD-1), the port's rule.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const TURN = ['running', 'waiting-approval', 'stopping', 'completed', 'failed', 'interrupted', 'unknown'];
const COMP = ['running', 'completed', 'failed', 'interrupted', 'unknown'];
const DELEG = ['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown'];
const BLOCK = [undefined, 'backup', 'importing', 'preparing', 'restartSummary', 'handoffSummary', 'compacting', 'running',
  'delegation', 'pendingResult'];
const PREFIX = 'wireRequests.deleteBlock.';

function block(c) {
  const session = { id: 's', turns: c.turns.map((st, k) => ({ id: `t${k}`, status: TURN[st] })) };
  if (c.comps !== null) session.compactions = c.comps.map(([st, restart, kind], k) => ({
    id: `c${k}`, status: COMP[st], ...(restart ? { restart: { documents: [] } } : {}), ...(kind ? { kind: 'summary' } : {}) }));
  if (c.delegs !== null) session.delegations = c.delegs.map((st, k) => ({ id: `d${k}`, status: DELEG[st] }));
  let asked = 0;
  const state = { backingUp: !!c.backup, importing: !!c.importing, preparing: !!c.preparing, active: !!c.active,
    delegationRunning: () => { asked++; return !!c.host; }, pendingResult: () => !!c.pending };
  const r = m.deleteBlocker(session, state);
  if (r === undefined) return '0';
  if (!(r instanceof m.WireError) || !r.wire.key.startsWith(PREFIX) || typeof r.text !== 'string' || !r.text) throw new Error('error shape');
  const code = BLOCK.indexOf(r.wire.key.slice(PREFIX.length));
  if (code < 1) throw new Error('key ' + r.wire.key);
  // the TS asks the host only when no record is running: the host's flag order keeps that (README)
  if (code === 8 && asked > 0 && c.delegs?.some(st => st === 0)) throw new Error('asked the host after a running record');
  return String(code);
}

const asciiLower = s => s.replace(/[A-Z]/g, ch => String.fromCharCode(ch.charCodeAt(0) + 32));

// the flat host layout: every attachment object in order, with its flat index
function kept(c) {
  const flat = [];
  const att = list => list.map(([id, copy]) => { const a = { id, name: 'n', mode: copy ? 'copy' : 'reference' }; flat.push(a); return a; });
  const session = { id: 's', turns: c.turns.map((list, k) => ({ id: `t${k}`, status: 'completed', ...(list === null ? {} : { attachments: att(list) }) })) };
  if (c.queue !== null) session.queue = c.queue.map((list, k) => ({ id: `q${k}`, ...(list === null ? {} : { attachments: att(list) }) }));
  if (c.pending !== null) session.pendingAttachments = att(c.pending);
  if (c.excluded !== null) session.excludedScenes = att(c.excluded);
  const got = m.keptFilesOf(session).map(a => { const i = flat.indexOf(a); if (i < 0) throw new Error('identity'); return i; });
  // spec: the same walk with the ASCII fold
  const seen = new Set();
  const spec = [];
  flat.forEach((a, i) => { if (a.mode === 'copy' && !seen.has(asciiLower(a.id))) { seen.add(asciiLower(a.id)); spec.push(i); } });
  const enc = v => v.length ? v.join(',') : '-';
  return `${enc(got)}\t${enc(spec)}`;
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) {
  if (c.p === 'D') { const b = block(c); process.stdout.write(`${b}\t${b}\n`); }
  else if (c.p === 'F') process.stdout.write(`${kept(c)}\n`);
  else throw new Error('bad case ' + c.p);
}

// LMAP-MM output judge. Usage: node judge.mjs <lair copy dir | ''> <seed> <random rounds>
// Runs the exact Lair lines 97-218 of src/backend/folder-wait.ts at b7af0679 (LMAP-O form: key lines are asserted, then the
// types are stripped) with fake deps and prints the fixtures as JSON: {label, input, expected} per case.
// Kinds: O wake order, S skip code, T target code, H hold prefix, D dropWaiting queue, K holdWaiting queue.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [copy, seed, rounds] = process.argv.slice(2);
const path = 'src/backend/folder-wait.ts';
const commit = 'b7af0679';
const text = copy ? readFileSync(join(copy, path), 'utf8') : execFileSync(
  'git', ['-C', join(homedir(), 'Projects/lair'), 'show', `${commit}:${path}`], { encoding: 'utf8' });
const lines = text.split(/\r?\n/);
const expectedLines = {
  135: 'export function wakeFolderWaiters(deps: FolderWakeDeps): void {',
  148: '        waiting.sort((a, b) => Date.parse(a.item.createdAt) - Date.parse(b.item.createdAt));',
  150: '          if (deps.closing() || deps.maintenance()) return;',
  151: '          if (deps.preparing.has(session.id)) deps.wakeSkipped.add(session.id);',
  152: '          if (deps.active.has(session.id) || deps.preparing.has(session.id) || deps.restarting.has(session.id) || deps.ending.has(session.id)) continue;',
  154: "          const waitingEngine = item.waitingFor?.sessionId.startsWith(deps.engineUpdateHold) ? item.waitingFor.sessionId.slice(deps.engineUpdateHold.length) as EngineId : undefined;",
  155: '          if (waitingEngine && deps.engineUpdateRunning(waitingEngine)) continue;',
  157: "          if (!live || !(live.queue ?? []).some(entry => entry.id === item.id && entry.state === 'waiting')) continue;",
  162: '          const targetCheck = target ? (target.account ? deps.accountCheck(target.account.id) : deps.pendingCheck(target.engine)) : undefined;',
  163: '          if (targetCheck) { wakeAfterCheck(deps, targetCheck); continue; }',
  165: '          if (target && deps.scheduleLimitStop(item.id, target.engine, target.account?.id)) { dropWaiting(deps, deps.sessions().get(live.id) ?? live, item.id); state.wakeAgain = true; continue; }',
  195: 'export function dropWaiting(deps: FolderWakeDeps, session: Session, itemId: string): void {',
  196: "  if (!(session.queue ?? []).some(item => item.id === itemId && item.state === 'waiting')) return;",
  198: '  next.queue = (next.queue ?? []).filter(item => item.id !== itemId);',
  208: 'export function holdWaiting(deps: FolderWakeDeps, session: Session, itemId: string, reason: string, reasonI18n?: WireText): void {',
  209: "  if (!(session.queue ?? []).some(item => item.id === itemId && item.state === 'waiting')) return;",
  211: "  for (const item of next.queue ?? []) if (item.id === itemId) { item.state = 'held'; item.heldReason = reason; if (reasonI18n) item.heldReasonI18n = reasonI18n; else delete item.heldReasonI18n; delete item.waitingFor; }",
};
for (const [n, line] of Object.entries(expectedLines)) assert.equal(lines[n - 1], line, `${path}:${n}`);
assert.equal(lines.length >= 218, true);

globalThis.__judge = {
  wire: (key, args) => ({ key, args }),
  wireReason: error => ({ reason: String(error) }),
  message: error => String(error?.message ?? error),
  heldNotice: (id, reason) => ({ id, reason }),
};
const body = lines.slice(96, 218).join('\n');
const src = 'const { wire, wireReason, message, heldNotice } = globalThis.__judge;\n' + body;
const m = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(src)));

const HOLD = 'engine-update:';
const tick = () => new Promise(resolve => setImmediate(resolve));
const item = (id, t, extra = {}) => ({ id, text: id, state: 'waiting', createdAt: new Date(t).toISOString(), ...extra });
const session = (id, queue) => ({ id, queue });

function makeDeps(sessions, over = {}) {
  const log = { started: [], saved: 0, drops: 0, runningArgs: [], limitCalls: 0, wakeSkipped: new Set() };
  let calls = 0;
  const deps = {
    state: { waking: false, wakeAgain: false, checks: new Set() },
    sessions: () => over.sessionsAfterFirst && calls++ > 0 ? over.sessionsAfterFirst : sessions,
    active: new Map(), preparing: new Set(), restarting: new Set(), ending: new Set(),
    wakeSkipped: log.wakeSkipped, closing: () => false, maintenance: () => false,
    engineUpdateHold: HOLD,
    engineUpdateRunning: engine => { log.runningArgs.push(engine); return over.running ?? false; },
    targetOf: () => over.target,
    accountCheck: () => over.check ? new Promise(() => {}) : undefined,
    pendingCheck: () => over.check ? new Promise(() => {}) : undefined,
    receiptRefsForIds: () => [],
    startTurn: async (s, spec) => { log.started.push(s.id); },
    save: () => { log.saved++; },
    reportError: () => {}, changed: () => {}, announce: () => {}, checkReport: () => {}, closeBudget: () => {},
    scheduleLimitStop: () => { log.limitCalls++; return over.limit ?? false; },
    ...over.deps,
  };
  return { deps, log };
}
async function wake(deps) {
  m.wakeFolderWaiters(deps);
  for (let i = 0; i < 20 && deps.state.waking; i++) await tick();
  assert.equal(deps.state.waking, false);
}

const fixtures = [];
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';

async function orderCase(label, created) {
  const sessions = new Map(created.map((t, i) => [`s${i}`, session(`s${i}`, [item(`i${i}`, t)])]));
  const { deps, log } = makeDeps(sessions);
  await wake(deps);
  const order = log.started.map(s => Number(s.slice(1)));
  assert.equal(order.length, created.length);
  fixtures.push({ label, input: `O ${created.length} ${created.join(' ')}`.trim(), expected: order.join(',') });
}

// flags: closing maintenance preparing active restarting ending hold_found update_running gone
async function skipCase(f) {
  const [closing, maintenance, preparing, active, restarting, ending, holdFound, updateRunning, gone] = f;
  const a = session('A', [item('ia', 1000, holdFound ? { waitingFor: { sessionId: HOLD + 'codex' } } : {})]);
  const b = session('B', [item('ib', 2000)]);
  const sessions = new Map([['A', a], ['B', b]]);
  const after = gone ? new Map([['B', b]]) : undefined;
  const { deps, log } = makeDeps(sessions, { sessionsAfterFirst: after, running: !!updateRunning });
  deps.closing = () => !!closing;
  deps.maintenance = () => !!maintenance;
  if (preparing) deps.preparing.add('A');
  if (active) deps.active.set('A', 1);
  if (restarting) deps.restarting.add('A');
  if (ending) deps.ending.add('A');
  await wake(deps);
  let code;
  if (log.started.includes('A')) code = 0;
  else if (!log.started.length && (closing || maintenance)) code = 1;
  else { assert.equal(log.started.join(), 'B'); code = 2 + (log.wakeSkipped.has('A') ? 16 : 0); }
  if (code === 1) assert.equal(log.wakeSkipped.size, 0);
  fixtures.push({ label: `skip ${f.join('')}`, input: `S ${f.join(' ')}`, expected: String(code) });
}

async function targetCase(checkPending, limitStop) {
  const a = session('A', [item('ia', 1000)]);
  const sessions = new Map([['A', a]]);
  const { deps, log } = makeDeps(sessions, { target: { engine: 'codex' }, check: !!checkPending, limit: !!limitStop });
  await wake(deps);
  let code;
  if (deps.state.checks.size) { code = 5; assert.equal(log.limitCalls, 0); assert.equal(log.started.length, 0); }
  else if (a.queue.length === 0) { code = 6; assert.equal(log.started.length, 0); }
  else { code = 0; assert.equal(log.started.join(), 'A'); }
  fixtures.push({ label: `target ${checkPending}${limitStop}`, input: `T ${checkPending} ${limitStop}`, expected: String(code) });
}

async function holdCase(label, hasWait, id, prefix) {
  const a = session('A', [item('ia', 1000, hasWait ? { waitingFor: { sessionId: id } } : {})]);
  const { deps, log } = makeDeps(new Map([['A', a]]));
  deps.engineUpdateHold = prefix;
  await wake(deps);
  let expected = '0,0,0';
  if (log.runningArgs.length) {
    assert.equal(log.runningArgs.length, 1);
    assert.equal(log.runningArgs[0], id.slice(prefix.length));
    expected = `1,${Buffer.byteLength(prefix)},${Buffer.byteLength(id)}`;
  }
  fixtures.push({ label, input: `H ${hasWait} ${hex(id)} ${hex(prefix)}`, expected });
}

function queueOf(rows, target) {
  return rows.map(([id, waiting], i) => ({ id: `q${id}`, text: String(i), state: waiting ? 'waiting' : 'held',
    waitingFor: { sessionId: 'x' } }));
}
function queueCase(kind, label, rows, target) {
  const s = session('A', queueOf(rows));
  const { deps, log } = makeDeps(new Map([['A', s]]));
  if (kind === 'D') m.dropWaiting(deps, s, `q${target}`); else m.holdWaiting(deps, s, `q${target}`, 'r');
  const changed = log.saved ? 1 : 0;
  let out;
  if (kind === 'D') out = [changed, ...s.queue.map(q => Number(q.text))];
  else out = [changed, ...s.queue.map(q => (q.heldReason === 'r' ? 1 : 0))];
  if (!changed) assert.equal(s.queue.length, rows.length);
  fixtures.push({ label, input: `${kind} ${rows.length} ${rows.map(([id, w]) => `${id} ${w}`).join(' ')} ${target}`.replace('  ', ' '), expected: out.join(',') });
}

// ---- boundary cases ----
const MIN = -8.64e15, MAX = 8.64e15;
await orderCase('empty order', []);
await orderCase('one waiter', [5]);
await orderCase('ties keep session order', [7, 7, 7, 3, 7]);
await orderCase('descending', [5, 4, 3, 2, 1]);
await orderCase('ascending', [1, 2, 3, 4]);
await orderCase('both ends of the Date range and negatives', [MAX, MIN, 0, -1, 1, MIN, MAX]);
await orderCase('200 descending', Array.from({ length: 200 }, (_, i) => 200 - i));
await orderCase('200 equal', Array.from({ length: 200 }, () => 42));

for (let mask = 0; mask < 512; mask++) await skipCase(Array.from({ length: 9 }, (_, b) => (mask >> b) & 1));
for (const c of [0, 1]) for (const l of [0, 1]) await targetCase(c, l);

await holdCase('no waitingFor', 0, '', HOLD);
await holdCase('no waitingFor and empty prefix', 0, 'x', '');
await holdCase('exact prefix only (empty engine)', 1, HOLD, HOLD);
await holdCase('prefix plus engine', 1, HOLD + 'codex', HOLD);
await holdCase('one byte engine', 1, HOLD + 'x', HOLD);
await holdCase('prefix differs in the last byte', 1, 'engine-update;codex', HOLD);
await holdCase('id shorter than prefix', 1, 'engine', HOLD);
await holdCase('empty prefix', 1, 'abc', '');
await holdCase('empty prefix and empty id', 1, '', '');
await holdCase('non-ASCII prefix and engine', 1, '업데이트:한국어😀', '업데이트:');
await holdCase('non-ASCII prefix differs', 1, '업데이튼:한', '업데이트:');
await holdCase('sibling id is not a hold', 1, 'session-1', HOLD);

for (const kind of ['D', 'K']) {
  queueCase(kind, `${kind} empty queue`, [], 1);
  queueCase(kind, `${kind} one waiting hit`, [[1, 1]], 1);
  queueCase(kind, `${kind} one waiting miss`, [[1, 1]], 2);
  queueCase(kind, `${kind} held item with the id is not enough`, [[1, 0]], 1);
  queueCase(kind, `${kind} duplicates, one waiting`, [[1, 0], [2, 1], [1, 1], [3, 1], [1, 0]], 1);
  queueCase(kind, `${kind} duplicates, none waiting`, [[1, 0], [2, 1], [1, 0]], 1);
  queueCase(kind, `${kind} all same id`, [[4, 1], [4, 1], [4, 1]], 4);
}

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const times = [0, 1, -1, 2, 5, 5, 10, MIN, MAX, MIN + 1, MAX - 1, 1000, 1000];
const words = ['', 'a', HOLD, 'é', '😀', '한', 'engine', 'x:y', ';'];
for (let r = 0; r < Number(rounds); r++) {
  const n = pick(r % 10 === 0 ? 201 : 12);
  await orderCase(`random order ${r}`, Array.from({ length: n }, () => times[pick(times.length)] + (pick(3) === 0 ? 0 : 0)));
  const prefix = words[pick(words.length)];
  const id = pick(2) ? prefix + words[pick(words.length)] : words[pick(words.length)] + words[pick(words.length)];
  await holdCase(`random hold ${r}`, pick(5) ? 1 : 0, id, prefix);
  const rows = Array.from({ length: pick(12) }, () => [pick(4), pick(2)]);
  const target = pick(5);
  queueCase('D', `random drop ${r}`, rows, target);
  queueCase('K', `random hold queue ${r}`, rows, target);
}
process.stdout.write(JSON.stringify(fixtures));

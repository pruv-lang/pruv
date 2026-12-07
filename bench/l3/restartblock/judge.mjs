// Lair 0e7fe6e4b. Runs the exact source lines of restart-blockers.ts / run-stop.ts (plus delegationUndelivered,
// steerLive, deliveryPending from delivery-queue.ts / run-record.ts) without loading the services.
// Usage: node judge.mjs <cases|perf> <lair copy dir or ''> <seed> <random count>
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { posix } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const commit = '0e7fe6e4b';
const mode = process.argv[2];
const copy = process.argv[3];
const seed = Number(process.argv[4] ?? 1);
const count = Number(process.argv[5] ?? 400);
const SHA = {
  'src/backend/restart-blockers.ts': 'a1e0c609fddea4137adf8d15785a0d67b238d374cb142ee123e1c9e6f7c45799',
  'src/backend/run-stop.ts': '044289ccf63d4db66ba165bb06a7a1a0113761f5366a01dfcf94f451d6448866',
  'src/backend/delivery-queue.ts': '59d2bd5934a325c2e91ae08f996e06e3138366be71bb7698e0778b99fb5bfd87',
  'src/backend/run-record.ts': '38373cd73798b53fd35fd6c3c7aca9cfc7ea375ee0cee1966616dceba59d5008',
};
const load = file => {
  const text = copy
    ? readFileSync(posix.join(copy, file), 'utf8')
    : execFileSync('git', ['-C', process.env.LAIR_REPO ?? '/Users/spica4345/Projects/lair', 'show', `${commit}:${file}`], { encoding: 'utf8', maxBuffer: 1 << 26 });
  if (SHA[file] && createHash('sha256').update(text).digest('hex') !== SHA[file]) throw Error(`Expected ${file} at ${commit}`);
  return text.split('\n');
};
const sources = Object.fromEntries(Object.keys(SHA).map(file => [file, load(file)]));
function cut(file, first, last, starts) {
  const block = sources[file].slice(first - 1, last).join('\n');
  if (!block.trimStart().startsWith(starts)) throw Error(`Lair ${commit} ${file} cut changed at ${first}`);
  return block.replace(/^(\s*)export /, '$1');
}
const RB = 'src/backend/restart-blockers.ts', RS = 'src/backend/run-stop.ts';
const DQ = 'src/backend/delivery-queue.ts', RR = 'src/backend/run-record.ts';
const lair = {
  writeSettled: cut(RB, 28, 30, 'export function writeSettled'),
  autoQueued: cut(RB, 35, 37, 'function autoQueued'),
  blockers: cut(RB, 44, 104, 'export function restartBlockersOf'),
  lines: cut(RB, 107, 115, 'export function restartNoticeLines'),
  fresh: cut(RB, 121, 125, 'export function askWithFreshNotices'),
  settle: cut(RB, 139, 152, 'export function settleRestartNotices'),
  undelivered: cut(DQ, 177, 179, 'export function delegationUndelivered'),
  steerLive: cut(DQ, 182, 184, 'export function steerLive'),
  pending: cut(RR, 45, 49, 'export function deliveryPending'),
  cancelApprovals: cut(RS, 15, 21, 'export function cancelDelegationApprovals'),
  recover: cut(RS, 32, 42, 'export function recoverOrphanRunning'),
  stop: cut(RS, 45, 61, 'export function stopDelegationRun'),
  preparing: cut(RS, 69, 73, 'export function cancelPreparingSend'),
  expire: cut(RS, 76, 83, 'export function expirePendingApprovals'),
  max: cut(RS, 86, 86, 'export const DRAFT_TEXT_MAX'),
  merge: cut(RS, 92, 97, 'export function mergeIntoDraft'),
  withdraw: cut(RS, 103, 125, 'export function planWithdraw'),
};

// Host callees the pieces do not own (not ported): the app-text tables, firstLine, restore bodies, WireError.
const fake = `
  const ATTACHMENTS_PER_REQUEST = 16;
  class WireError extends Error { constructor(key) { super(key); } }
  const wire = x => x;
  const firstLine = (task) => task;
  const ENGINE_TEXT = { restartResults: 'R' };
  const engineText = (table) => table === 'R'
    ? { interruptedNotice: (id, task, partial) => 'I|' + id + '|' + Number(partial) }
    : table;
  const UNKNOWN_NOTICE_TEXT = (id, task, partial) => 'U|' + id + '|' + Number(partial);
  const PARKED_NOTICE_TEXT = (id) => 'P|' + id;
  const hooks = { calls: [] };
  const restoreCommandEnd = (item) => { hooks.calls.push('Command'); item.status = hooks.after; };
  const markWorkerUnknown = (item) => { hooks.calls.push('Worker'); item.status = hooks.after; };
  const endRunOnly = (run) => { hooks.calls.push('EndRun'); run.ended = true; };
`;
const { restartBlockersOf, restartNoticeLines, askWithFreshNotices, settleRestartNotices, writeSettled, stopDelegationRun,
  cancelPreparingSend, expirePendingApprovals, mergeIntoDraft, planWithdraw, hooks } = eval(stripTypeScriptTypes(`
  ${fake}
  ${lair.undelivered}
  ${lair.steerLive}
  ${lair.pending}
  ${lair.writeSettled}
  ${lair.autoQueued}
  ${lair.blockers}
  ${lair.lines.replace("engineText(ENGINE_TEXT.restartResults, language)", "engineText('R')").replace("engineText(UNKNOWN_NOTICE_TEXT, language)", "UNKNOWN_NOTICE_TEXT").replace("engineText(PARKED_NOTICE_TEXT, language)", "PARKED_NOTICE_TEXT")}
  ${lair.fresh}
  ${lair.settle}
  ${lair.cancelApprovals}
  ${lair.recover}
  ${lair.stop}
  ${lair.preparing}
  ${lair.expire}
  ${lair.max}
  ${lair.merge}
  ${lair.withdraw}
  ({restartBlockersOf, restartNoticeLines, askWithFreshNotices, settleRestartNotices, writeSettled, stopDelegationRun,
    cancelPreparingSend, expirePendingApprovals, mergeIntoDraft, planWithdraw, hooks})
`));

const opt = v => v == null ? '-' : 'x' + Buffer.from(v).toString('hex');
const str = v => 'x' + Buffer.from(v).toString('hex');
const pack = (xs, encode) => [xs.length, ...xs.flatMap(encode)];
const bits = xs => xs.map(Number);
const cases = [];
function emit(name, fields, answer) { cases.push({name, packet: [name, ...fields].join(' '), answer, kd: ''}); }

const statuses = ['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown'];
const modes = ['research', 'generate', 'check', 'write', 'command'];
const procs = { '-': undefined, a: 'alive', g: 'gone', c: 'unchecked' };
const queueStates = ['pending', 'waiting', 'held'];

// d: {id, direct, status, mode, write: '-'|'w<o><u>', process, released, delivered (null|string), canceled, corrected,
//     correctionDelivered, restartNotice, appExit, hasResult}
function delegationOf(d) {
  const item = { id: d.id, status: statuses[d.status], mode: modes[d.mode], task: 't' };
  if (d.direct) item.origin = 'direct';
  if (d.write !== '-') item.write = { outcome: d.write[1] === '1' ? { applied: true } : undefined, attempts: [{ resultUnknown: d.write[2] === '1' }] };
  if (procs[d.process] !== undefined) item.unknownProcess = procs[d.process];
  if (d.released) item.unknownReleasedAt = 'now';
  if (d.delivered !== null) item.deliveredTurnId = d.delivered;
  if (d.canceled) item.deliveryCanceled = true;
  if (d.corrected) item.correctedAt = 'then';
  if (d.correctionDelivered) item.correctionDeliveredTurnId = 'turn';
  if (d.restartNotice) item.restartNotice = true;
  if (d.appExit) item.interruption = 'app-exit';
  if (d.hasResult) item.hasResult = true;
  return item;
}
function sessionOf(delegs, queue, steers) {
  return {
    delegations: delegs.map(delegationOf),
    queue: queue.map(q => ({ state: queueStates[q.state], ...(q.stuck ? { waitingFor: { stuck: true } } : {}), delivery: q.ids, text: '' })),
    turns: steers.map(s => ({ status: s.live ? 'running' : 'completed',
      steers: [{ status: s.delivered ? 'delivered' : 'sent', delivery: s.ids }] })),
  };
}
const encodeDeleg = d => [str(d.id), Number(d.direct), d.status, d.mode, d.write, d.process, Number(d.released), opt(d.delivered),
  Number(d.canceled), Number(d.corrected), Number(d.correctionDelivered), Number(d.restartNotice), Number(d.appExit), Number(d.hasResult)];
function blockersCase(delegs, queue, steers) {
  const session = sessionOf(delegs, queue, steers);
  const out = restartBlockersOf(session);
  const at = list => list.map(item => session.delegations.indexOf(item)).join(',');
  emit('blockers', [...pack(delegs, encodeDeleg),
    ...pack(queue, q => [q.state, Number(q.stuck), ...pack(q.ids, str)]),
    ...pack(steers, s => [Number(s.delivered), Number(s.live), ...pack(s.ids, str)])],
    [at(out.running), at(out.waiting), at(out.notices), at(out.parked)].join(';'));
  return out;
}

function noticesCase(rows, parked) {
  const notices = rows.map(([unknown, partial], i) => ({ id: 'n' + i, status: unknown ? 'unknown' : 'interrupted', task: 't', ...(partial ? { hasResult: true } : {}) }));
  const parkedItems = Array.from({ length: parked }, (_, i) => ({ id: 'p' + i, task: 't' }));
  const text = restartNoticeLines(notices, parkedItems, 'en');
  const answer = text.split('\n').filter(Boolean).map(line => {
    const [k, id, partial] = line.split('|');
    return k + id.slice(1) + ',' + (partial ?? '0');
  }).join(';');
  emit('notices', [...pack(rows, ([u, p]) => [Number(u), Number(p)]), parked], answer);
}

function freshCase(noticeIds, parkedIds, known, next) {
  const kept = (ids, make, key) => ids.map((id, i) => [id, i]).filter(([id]) => {
    const blockers = { notices: key === 'notices' ? [{ id, status: 'interrupted', task: 't' }] : [], parked: key === 'parked' ? [{ id, task: 't' }] : [] };
    return askWithFreshNotices({ next }, blockers, new Set(known), 'en') !== undefined;
  }).map(([, i]) => i).join(',');
  emit('fresh', [...pack(noticeIds, str), ...pack(parkedIds, str), ...pack(known, str), str(next)],
    kept(noticeIds, null, 'notices') + ';' + kept(parkedIds, null, 'parked'));
}

// Builds a target whose current notices are exactly `current`, then runs the real settle. Returns what the rebuild did.
function settleCase(current, noticed, queueRows, emitIds = true) {
  const delegations = [...new Set([...current, ...noticed])].flatMap(id =>
    current.includes(id)
      ? [{ id, status: 'unknown', mode: 'command', unknownProcess: 'gone', task: 't' }]
      : [{ id, status: 'completed', mode: 'research', deliveredTurnId: 'old', task: 't' }]);
  const queue = queueRows.map(([id, ids, text, attach]) => ({
    id, state: 'pending', delivery: ids, ...(text ? { text: 'hello' } : { text: '' }), ...(attach ? { attachments: Array.from({ length: attach }, () => ({})) } : {}),
  }));
  const target = { delegations, queue, turns: [] };
  const before = queue.slice();
  settleRestartNotices(target, noticed, 'T');
  const marked = delegations.filter(item => item.deliveredTurnId === 'T').map(item => item.id);
  const settled = noticed.filter(id => marked.includes(id));
  const ids = [...new Set(settled)];
  if (emitIds) {
    emit('settle_ids', [...pack(noticed, str), ...pack(current, str)], noticed.map((id, i) => [id, i]).filter(([id]) => marked.includes(id)).map(([, i]) => i).join(','));
  }
  const after = new Map(target.queue.map(item => [item.id, item]));
  const answer = before.map(original => {
    const item = after.get(original.id);
    if (!item) return 'D';
    if (item === original) return 'K';
    if (item.delivery !== undefined) return 'R' + item.delivery.map(str).join(',');
    return 'S';
  }).join(';');
  emit('settle_queue', [...pack(queueRows, ([, ids, text, attach]) => [Number(!!text), attach, ...pack(ids, str)]), ...pack(ids, str)], answer);
}

function orphanCase(found, status, mode, after, openRun) {
  hooks.calls.length = 0;
  hooks.after = statuses[after];
  const item = { id: 'd', status: statuses[status], mode: modes[mode], runs: openRun ? [{}] : [{ end: 'e' }] };
  const session = { delegations: found ? [item] : [] };
  const sessions = new Map([['s', session]]);
  let recovered;
  try {
    stopDelegationRun(new Map(), new Map(), sessions, rec => { recovered = rec; }, 's', 'd');
  } catch { /* Gone */ }
  const plan = hooks.calls.includes('Command') ? 'Command' : hooks.calls.includes('Worker') ? 'Worker' : 'Skip';
  const answer = plan === 'Skip' ? 'Skip,0,0' : `${plan},${Number(hooks.calls.includes('EndRun'))},${Number(item.restartNotice === true)}`;
  emit('orphan', [Number(found), status, mode, after, Number(openRun)], answer);
}

function stopCase(run, approval) {
  hooks.calls.length = 0;
  const runs = new Map(run === 0 ? [] : [['d', { sessionId: run === 1 ? 's' : 'other', controller: { abort: () => hooks.calls.push('Abort') } }]]);
  const entry = approval === 0 ? undefined : { sessionId: approval === 1 ? 's' : 'other', waiting: 0, queue: null };
  const approvals = new Map(entry ? [['d', entry]] : []);
  let touched = false;
  const sessions = { get: () => { touched = true; return undefined; } };
  let gone = false;
  try { stopDelegationRun(runs, approvals, sessions, () => {}, 's', 'd'); } catch { gone = true; }
  const verdict = hooks.calls.includes('Abort') ? 'Abort' : touched ? 'TryRecover' : gone ? 'Gone' : 'CancelApproval';
  emit('stop', [run, approval], verdict);
}

function preparingCase(hasMark, cancelled) {
  const marks = new Map(hasMark ? [['s', { cancelled }]] : []);
  emit('cancel_prep', [Number(hasMark), Number(cancelled)], String(Number(cancelPreparingSend(marks, 's'))));
}

function pendingCase(flags) {
  const turn = { approvals: flags.map((pending, i) => ({ id: 'a' + i, status: pending ? 'pending' : 'resolved' })) };
  const released = [];
  expirePendingApprovals(turn, id => released.push(Number(id.slice(1))));
  emit('pending', pack(flags, f => [Number(f)]), released.join(','));
}

const draftOf = (prompts, attachments, pending, draft) => mergeIntoDraft(prompts, Array.from({ length: attachments }, () => ({})), Array.from({ length: pending }, () => ({})), draft);
function mergeCase(prompts, attachments, pending, draft) {
  const merged = draftOf(prompts, attachments, pending, draft);
  emit('merge', [...pack(prompts, str), attachments, pending, str(draft)], merged ? str(merged.text) : '-');
}
function withdrawCase(prompt, draft, pending, attachments, relocs, more) {
  const turn = { id: 'T', prompt, attachments: Array.from({ length: attachments }, () => ({})) };
  const live = { turns: [turn, { id: 'U' }], pendingAttachments: Array.from({ length: pending }, () => ({})),
    relocations: relocs.map(r => r === null ? {} : { deliveredTurnId: r }) };
  const plan = planWithdraw(live, turn, draft);
  emit('withdraw', [str(prompt), str(draft), pending, attachments], String(Number(plan !== undefined)));
  if (plan) {
    const cleared = plan.cleared ?? [];
    const idx = plan.next.relocations.map((r, i) => i).filter(i => cleared.includes(plan.next.relocations[i]));
    emit('relocs', [...pack(relocs, r => [opt(r)]), str('T')], idx.join(','));
    // the text of the plain withdraw is the same merge when the prompt is not empty (an empty prompt keeps its blank lines in Lair)
    if (prompt !== '') emit('merge', [...pack(prompt === '' ? [] : [prompt], str), attachments, pending, str(draft)], str(plan.text));
  }
  if (more) {
    const wide = planWithdraw(live, turn, draft, { prompts: more, attachments: [] });
    emit('merge', [...pack([prompt, ...more], str), attachments, pending, str(draft)], wide ? str(wide.text) : '-');
    if (wide) {
      const cleared = wide.cleared ?? [];
      emit('relocs', [...pack(relocs, r => [opt(r)]), str('T')],
        wide.next.relocations.map((r, i) => i).filter(i => cleared.includes(wide.next.relocations[i])).join(','));
    }
  }
}

let state = seed >>> 0;
const pick = max => { state = (Math.imul(state, 1664525) + 1013904223) >>> 0; return (state >>> 8) % max; };
const many = (max, f) => Array.from({ length: pick(max) }, f);
const ID = ['a', 'ab', 'b', 'abc', '가', '😀', 'c', 'd1', ''];
const id = () => ID[pick(ID.length)];
const text = () => many(5, id).join('');
const randomDeleg = () => ({
  id: id(), direct: pick(8) === 0, status: pick(7), mode: pick(5),
  write: pick(2) ? '-' : 'w' + pick(2) + pick(2), process: ['-', 'a', 'g', 'c'][pick(4)], released: pick(4) === 0,
  delivered: pick(3) === 0 ? [null, '', 'turn'][pick(3)] : null, canceled: pick(8) === 0, corrected: pick(5) === 0,
  correctionDelivered: pick(4) === 0, restartNotice: pick(2) === 0, appExit: pick(2) === 0, hasResult: pick(3) === 0,
});
const randomQueue = () => ({ state: pick(3), stuck: pick(3) === 0, ids: many(4, id) });
const randomSteer = () => ({ delivered: pick(3) === 0, live: pick(2) === 0, ids: many(3, id) });

if (mode === 'perf') {
  const big = (nd, nq, ns) => {
    const ids = Array.from({ length: nd }, (_, i) => 'delegation-' + i);
    const delegs = ids.map((did, i) => ({ id: did, direct: false, status: [5, 6, 1, 5][i % 4], mode: i % 7 === 0 ? 3 : 4,
      write: '-', process: ['a', 'g', 'c'][i % 3], released: false, delivered: null, canceled: false, corrected: false,
      correctionDelivered: false, restartNotice: i % 2 === 0, appExit: i % 3 === 0, hasResult: false }));
    const queue = Array.from({ length: nq }, (_, i) => ({ state: i % 3, stuck: false, ids: [ids[(i * 7) % nd], ids[(i * 11) % nd]] }));
    const steers = Array.from({ length: ns }, (_, i) => ({ delivered: i % 2 === 0, live: i % 3 === 0, ids: [ids[(i * 5) % nd]] }));
    return [delegs, queue, steers];
  };
  const forBench = (cell, [d, q, s]) => {
    const out = blockersCase(d, q, s);
    cases[cases.length - 1].name = cell;
  };
  forBench('blockers_M', big(200, 50, 100));
  forBench('blockers_L', big(2000, 500, 1000));
  const current = Array.from({ length: 150 }, (_, i) => 'delegation-' + i);
  const noticed = Array.from({ length: 200 }, (_, i) => 'delegation-' + i);
  const queueRows = Array.from({ length: 200 }, (_, i) => ['q' + i, [noticed[i], noticed[(i * 3) % 200], 'other-' + i], i % 2 === 0, i % 5 === 0 ? 1 : 0]);
  settleCase(current, noticed, queueRows, false);
  cases[cases.length - 1].name = 'settle_queue_M';
  const prompts = Array.from({ length: 50 }, (_, i) => ('prompt ' + i + ' ê😀 ').repeat(60).slice(0, 1024));
  mergeCase(prompts, 2, 3, 'draft ' + 'x'.repeat(500));
  cases[cases.length - 1].name = 'merge_M';
  noticesCase([[true, false], [false, true], [false, false]], 2);
  cases[cases.length - 1].name = 'notices_tiny';
  freshCase(['a', 'b', 'c'], ['abc', 'zz'], ['a'], 'text abc');
  cases[cases.length - 1].name = 'fresh_tiny';
} else {
  // every status x mode x process x released x delivered shape of the single-delegation judgement
  for (let status = 0; status < 7; status++) for (let m = 0; m < 5; m++) {
    for (const process of ['-', 'a', 'g', 'c']) for (const released of [false, true]) for (const delivered of [null, '', 't']) {
      for (const write of ['-', 'w10', 'w01', 'w00']) {
        blockersCase([{ id: 'x', direct: false, status, mode: m, write, process, released, delivered, canceled: false, corrected: false,
          correctionDelivered: false, restartNotice: false, appExit: false, hasResult: false }], [], []);
      }
    }
  }
  const flagsOf = mask => ({ canceled: !!(mask & 1), corrected: !!(mask & 2), correctionDelivered: !!(mask & 4), restartNotice: !!(mask & 8),
    appExit: !!(mask & 16), hasResult: !!(mask & 32) });
  for (let status of [1, 5]) for (let mask = 0; mask < 64; mask++) for (const delivered of [null, 't']) {
    for (const where of ['none', 'auto', 'held', 'steer', 'live']) {
      const queue = where === 'auto' ? [{ state: 0, stuck: false, ids: ['x'] }] : where === 'held' ? [{ state: 2, stuck: false, ids: ['x'] }] : [];
      const steers = where === 'steer' ? [{ delivered: false, live: false, ids: ['x'] }] : where === 'live' ? [{ delivered: false, live: true, ids: ['x'] }] : [];
      blockersCase([{ id: 'x', direct: false, status, mode: 1, write: '-', process: '-', released: false, delivered, ...flagsOf(mask) }], queue, steers);
    }
  }
  // queue pass: write delegations and waiting queues, settled ids, direct ones, duplicates keep the first slot
  const base = { direct: false, status: 5, mode: 1, write: '-', process: '-', released: false, delivered: null, canceled: false, corrected: false,
    correctionDelivered: false, restartNotice: true, appExit: false, hasResult: false };
  for (const state of [0, 1, 2]) for (const stuck of [false, true]) for (const mode of [1, 3]) for (const status of [1, 2, 5, 6]) {
    blockersCase([{ ...base, id: 'x', status, mode }, { ...base, id: 'y', status: 1, mode: 1, restartNotice: false }],
      [{ state, stuck, ids: ['y', 'x', 'x', 'missing'] }], []);
  }
  blockersCase([{ ...base, id: 'x', status: 1, mode: 3 }, { ...base, id: 'x', status: 5, mode: 3 }, { ...base, id: 'y', status: 1, mode: 3 }],
    [{ state: 0, stuck: false, ids: ['y', 'x'] }], [{ delivered: false, live: true, ids: ['x'] }]);
  blockersCase([], [], []);
  for (const rows of [[], [[true, false]], [[false, true]], [[true, true], [false, false], [false, true]]]) for (const parked of [0, 1, 3]) noticesCase(rows, parked);
  for (const known of [[], ['a'], ['a', 'b']]) for (const next of ['', 'a', 'ab and c', '가😀']) {
    freshCase(['a', 'b', 'c', 'a'], ['a', 'ab', 'abc', '가', '', 'zz'], known, next);
  }
  settleCase(['a', 'b'], ['a', 'c', 'b', 'a'], [['q1', ['a'], false, 0], ['q2', ['a', 'z'], true, 0], ['q3', ['c'], false, 0], ['q4', ['a', 'b'], true, 0],
    ['q5', ['b', 'b'], false, 2], ['q6', [], true, 0], ['q7', ['a', 'c', 'b'], false, 0]]);
  settleCase([], ['a'], [['q1', ['a'], true, 0]]);
  settleCase(['a'], [], [['q1', ['a'], true, 0]]);
  settleCase([], [], []);
  for (let found = 0; found < 2; found++) for (let status = 0; status < 7; status++) for (let m = 0; m < 5; m++) {
    for (const after of [5, 6, 1]) for (const open of [false, true]) orphanCase(!!found, status, m, after, open);
  }
  for (let run = 0; run < 3; run++) for (let approval = 0; approval < 3; approval++) stopCase(run, approval);
  for (const a of [false, true]) for (const b of [false, true]) preparingCase(a, b);
  pendingCase([]); pendingCase([true]); pendingCase([false, true, true, false]);
  for (const sample of [[], [''], ['a'], ['', 'a', '', 'b'], ['a'.repeat(30000), 'b'.repeat(19998)], ['a'.repeat(30000), 'b'.repeat(19999)],
    ['a'.repeat(30000), 'b'.repeat(19996)], ['a'.repeat(30000), 'b'.repeat(19995)], ['😀'.repeat(25000)], ['😀'.repeat(25000), ''], ['😀'.repeat(24999), 'a'], ['가'.repeat(50000)], ['가'.repeat(50001)]]) {
    for (const draft of ['', 'd', 'dd', 'ê'.repeat(20)]) for (const [attachments, pending] of [[0, 0], [16, 0], [0, 16], [8, 8], [9, 8], [17, 0]]) mergeCase(sample, attachments, pending, draft);
  }
  for (const [prompt, draft] of [['', ''], ['p', ''], ['p', 'd'], ['a'.repeat(50000), ''], ['a'.repeat(50000), 'd'], ['a'.repeat(49997), 'd'],
    ['a'.repeat(49998), 'd'], ['😀'.repeat(24999), 'a'], ['😀'.repeat(25000), '']]) {
    for (const [pending, attachments] of [[0, 0], [8, 8], [8, 9], [16, 1], [0, 17]]) {
      withdrawCase(prompt, draft, pending, attachments, [null, 'T', 'U', 'T', ''], ['extra', '']);
    }
  }
  withdrawCase('p', 'd', 0, 0, [], []);
  const many2 = f => many(12, f);
  for (let i = 0; i < count; i++) {
    blockersCase(many2(randomDeleg), many2(randomQueue), many2(randomSteer));
    noticesCase(many2(() => [pick(2) === 0, pick(2) === 0]), pick(5));
    freshCase(many2(id), many2(id), many2(id), text());
    const noticedIds = many2(id), currentIds = many2(id);
    settleCase([...new Set(currentIds)], noticedIds, many2(() => ['q' + pick(1000000) + '_' + i, many(4, id), pick(2) === 0, pick(3) === 0 ? 1 : 0])
      .map((row, k) => { row[0] = 'q' + k; return row; }));
    orphanCase(pick(2) === 0, pick(7), pick(5), pick(7), pick(2) === 0);
    pendingCase(many2(() => pick(2) === 0));
    const prompts = many(6, () => ['', 'x', 'ê', '😀', 'ab'][pick(5)].repeat(pick(4) === 0 ? pick(30000) : pick(8)));
    mergeCase(prompts, pick(20), pick(20), ['', 'd', '가'.repeat(pick(60000))][pick(3)]);
    withdrawCase(['', 'p', '😀'.repeat(pick(30000))][pick(3)], ['', 'd', 'ê'.repeat(pick(60000))][pick(3)], pick(20), pick(20),
      many2(() => [null, 'T', 'U', ''][pick(4)]), pick(2) ? many(3, () => ['x', '', '😀'.repeat(pick(20000))][pick(3)]) : undefined);
  }
}
process.stdout.write(JSON.stringify(cases));

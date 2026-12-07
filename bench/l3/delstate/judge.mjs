// Lair 6abd85a4d. Runs the exact source lines of src/backend/delegation-write.ts (workerDirectory, attemptLive, applicableCandidate,
// applyProblem, writeWaitingPick, writeApplyWaiting, liveAttempts, aggregateStatus, settleAttempt, settleWriteRecord, cutPaths,
// placeSweepSets) with fakes for the host callees (join, placeDir, CHANGE_REFUSED, writeResultBody, engineText).
// Usage: node judge.mjs <cases|perf> <lair copy dir or ''> <seed> <random count>
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { posix } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const commit = '6abd85a4d';
const mode = process.argv[2];
const copy = process.argv[3];
const seed = Number(process.argv[4] ?? 1);
const count = Number(process.argv[5] ?? 300);
const FILE = 'src/backend/delegation-write.ts';
const SHA = 'e70ae152aaa5429b60c3349f6d2c463b9a15d711d1277f21310d6d7e736cbba5';
const text = copy
  ? readFileSync(posix.join(copy, FILE), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? '/Users/spica4345/Projects/lair', 'show', `${commit}:${FILE}`], { encoding: 'utf8', maxBuffer: 1 << 26 });
if (createHash('sha256').update(text).digest('hex') !== SHA) throw Error(`Expected ${FILE} at ${commit}`);
const lines = text.split('\n');
function cut(first, last, starts) {
  const block = lines.slice(first - 1, last).join('\n');
  if (!block.trimStart().startsWith(starts)) throw Error(`Lair ${commit} ${FILE} cut changed at ${first}`);
  return block.replace(/^export /gm, '');
}
const lair = {
  dir: cut(79, 81, 'export function workerDirectory'),
  live: cut(905, 906, 'const LIVE'),
  applicable: cut(911, 913, 'export function applicableCandidate'),
  problem: cut(916, 926, 'export function applyProblem'),
  waiting: cut(928, 930, 'export function writeWaitingPick'),
  applyWaiting: cut(935, 939, 'export function writeApplyWaiting'),
  liveCount: cut(941, 941, 'export const liveAttempts'),
  aggregate: cut(944, 952, 'export function aggregateStatus'),
  settle: cut(958, 980, 'export function settleAttempt'),
  record: cut(986, 1004, 'export function settleWriteRecord'),
  paths: cut(1007, 1008, 'const LIST_MAX'),
  sweep: cut(1042, 1063, 'export function placeSweepSets'),
};

// Host callees (not ported): join / placeDir (path joins), CHANGE_REFUSED, WRITE_OPS_MAX, writeResultBody and the engine text.
const fake = `
  const WRITE_OPS_MAX = 40;
  const CHANGE_REFUSED = { alreadyApplied: { k: 'alreadyApplied' }, alreadyDiscarded: { k: 'alreadyDiscarded' }, runningApply: { k: 'runningApply' },
    reapFailed: { k: 'reapFailed' }, opsFull: { k: 'opsFull' }, noFileList: { k: 'noFileList' }, noChangedFiles: { k: 'noChangedFiles' } };
  const join = (...parts) => parts;
  const placeDir = (dataDir, itemId, attemptId) => dataDir + '/delegations/' + itemId + '/' + attemptId;
  const SERVICE_ENGINE_TEXT = { writeResult: {} };
  const engineText = () => ({ recoveredHeadline: 'h' });
  let seen = { mode: undefined };
  const writeResultBody = (item, diffs, omitted, language, headline, applyMode) => { seen.mode = applyMode; return seen.body; };
`;
const api = eval(stripTypeScriptTypes(`
  ${fake}
  ${lair.dir}
  ${lair.live}
  ${lair.applicable}
  ${lair.problem}
  ${lair.waiting}
  ${lair.applyWaiting}
  ${lair.liveCount}
  ${lair.aggregate}
  ${lair.settle}
  ${lair.record}
  ${lair.paths}
  ${lair.sweep}
  ({ workerDirectory, applyProblem, writeWaitingPick, writeApplyWaiting, liveAttempts, aggregateStatus, settleAttempt, settleWriteRecord,
     cutPaths, placeSweepSets, placeDir, setBody: b => { seen = { mode: undefined, body: b }; }, mode: () => seen.mode })
`));

// ---- packet words (the harness reads the same words) ----
const hex = v => Buffer.from(v).toString('hex');
const str = v => 'x' + hex(v);
const opt = v => v == null ? '-' : 'x' + hex(v);
const flag = v => v ? 1 : 0;
const STAT = { preparing: 0, running: 1, completed: 2, failed: 3, timeout: 4, stopped: 5, interrupted: 6, unknown: 7 };
const STATUSES = Object.keys(STAT);
const DSTAT = { running: 0, completed: 1, failed: 2, timeout: 3, stopped: 4, interrupted: 5, unknown: 6 };
const REFUSAL = { alreadyApplied: 0, alreadyDiscarded: 1, runningApply: 2, reapFailed: 3, opsFull: 5, noFileList: 6, noChangedFiles: 7 };
const APPLY_MODE = { auto: 0, pick: 1, off: 2 };
const cases = [];
function emit(name, fields, answer, kd = '') { cases.push({ name, packet: [name.split('_')[0], ...fields].join(' '), answer, kd }); }

// ---- deterministic random ----
let state = seed >>> 0;
function rnd() { state = (state + 0x6D2B79F5) >>> 0; let t = state; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }
const pick = n => Math.floor(rnd() * n);
const one = list => list[pick(list.length)];
const chance = p => rnd() < p;
const many = (max, make) => Array.from({ length: pick(max + 1) }, make);

// ---- attempts ----
const att = (o = {}) => ({ status: 'completed', blocked: undefined, reapFailed: undefined, filesError: undefined, place: { dir: 'd' }, error: undefined, files: ['f'], ...o });
const randAtt = () => att({
  status: chance(0.5) ? 'completed' : one(STATUSES),
  blocked: chance(0.15) ? 'b' : undefined,
  reapFailed: chance(0.12) ? true : undefined,
  filesError: chance(0.12) ? 'fe' : undefined,
  place: chance(0.65) ? { dir: 'd' } : undefined,
  error: chance(0.3) ? 'e' : undefined,
  files: chance(0.18) ? undefined : Array.from({ length: pick(3) }, () => 'f'),
});
const attTok = a => `${STAT[a.status]} ${flag(a.blocked)} ${flag(a.reapFailed)} ${flag(a.filesError)} ${flag(a.place)} ${flag(a.error)} ${a.files ? a.files.length : '-'}`;
const attsTok = list => `${list.length} ${list.map(attTok).join(' ')}`.trim();
const randAtts = max => many(max, randAtt);
const outcomeTok = o => o == null ? '-' : o.kind === 'applied' ? 0 : 1;
const randOutcome = () => chance(0.7) ? undefined : { kind: chance(0.5) ? 'applied' : 'discarded' };

// ---- workerDirectory ----
const PARTS = ['a', 'b', 'src', '..', '.', '', 'x y', '한글', 'é'];
const randRel = () => chance(0.15) ? '' : Array.from({ length: pick(4) }, () => one(PARTS)).join('/') + (chance(0.15) ? '/' : '');
function workerCase(scopeRel, startRel, name = 'worker') {
  const parts = api.workerDirectory({ dir: 'D' }, { scopeRel, startRel }).slice(1);
  const tail = parts.filter(part => part !== '').join('/');
  // the host joins the tail back: posix.join sees the same path either way
  if (posix.join('D', ...parts) !== posix.join('D', tail)) throw Error(`join differs for ${JSON.stringify([scopeRel, startRel])}`);
  emit(name, [str(scopeRel), str(startRel)], tail);
}

// ---- applyProblem ----
function applyCase(item, write, pickIdx, name = 'apply') {
  const r = api.applyProblem(item, write, write.attempts[pickIdx]);
  const code = r === undefined ? '-' : r.message !== undefined ? 4 : REFUSAL[r.k];
  emit(name, [flag(item.status === 'running'), outcomeTok(write.outcome), write.ops?.length ?? 0, pickIdx, attsTok(write.attempts)], String(code));
}
function randApply() {
  const attempts = Array.from({ length: 1 + pick(3) }, randAtt);
  const ops = chance(0.3) ? undefined : Array.from({ length: one([0, 1, 39, 40, 41]) }, () => 'op');
  const outcome = chance(0.25) ? { kind: one(['applied', 'discarded']) } : undefined;
  applyCase({ status: chance(0.2) ? 'running' : 'completed' }, { outcome, attempts, ops }, pick(attempts.length));
}

// ---- writeWaitingPick / writeApplyWaiting / liveAttempts / aggregateStatus ----
const mainApplyOf = scheduled => scheduled ? { state: 'scheduled' } : chance(0.5) ? { state: 'done' } : undefined;
function waitCase(modeWrite, hasWrite, outcome, scheduled, attempts) {
  const item = { mode: modeWrite ? 'write' : 'ask', write: hasWrite ? { outcome, attempts } : undefined, mainApply: mainApplyOf(scheduled) };
  emit('wpick', [flag(modeWrite), flag(hasWrite), outcomeTok(hasWrite ? outcome : undefined), flag(scheduled), attsTok(attempts)], String(flag(api.writeWaitingPick(item))));
}
function applyWaitCase(modeWrite, hasWrite, running, outcome, scheduled, attempts) {
  const item = { mode: modeWrite ? 'write' : 'ask', status: running ? 'running' : 'completed', write: hasWrite ? { outcome, attempts } : undefined, mainApply: mainApplyOf(scheduled) };
  emit('wapply', [flag(modeWrite), flag(hasWrite), flag(running), outcomeTok(hasWrite ? outcome : undefined), flag(scheduled), attsTok(attempts)], String(api.writeApplyWaiting(item)));
}
function liveCase(hasWrite, attempts) {
  const item = { write: hasWrite ? { attempts } : undefined };
  emit('live', [attsTok(hasWrite ? attempts : [])], String(api.liveAttempts(item)));
}
function aggrCase(attempts, mapInterrupted, name = 'aggr') {
  emit(name, [flag(mapInterrupted), attsTok(attempts)], String(DSTAT[api.aggregateStatus(attempts, mapInterrupted)]));
}

// ---- clip (settleAttempt error 4000 / settleWriteRecord result 70 000), UTF-16 units ----
const CH = ['a', 'b', 'é', '한', '😀', '\n', '\u{1F9ED}'];
const randText = units => { let t = ''; while (t.length < units) t += one(CH); return t; };
const isHigh = c => c >= 0xD800 && c <= 0xDBFF;
// spec clip: the first `units` UTF-16 units, but a surrogate pair is never split (KD-1: Lair slice keeps the lone high surrogate)
function specClip(value, units) {
  let sliced = value.slice(0, units);
  let split = false;
  if (value.length > units && isHigh(sliced.charCodeAt(sliced.length - 1))) { sliced = sliced.slice(0, -1); split = true; }
  return { sliced, split, over: value.length > units };
}
function clipCase(value, units, name = 'clip') {
  const target = { status: 'running', pid: '1', pidStartedAt: 'p', place: { dir: 'd' } };
  let lair;
  if (units === 4000) { api.settleAttempt(target, { status: 'failed', error: value, unconfirmed: false }); lair = target.error ?? ''; }
  else {
    api.setBody(value);
    const item = { write: { attempts: [{ index: 0 }] }, status: 'completed' };
    api.settleWriteRecord(item, { recovered: false, policyOn: false, language: 'ko', diffs: new Map(), omitted: false });
    lair = item.result;
    if (item.resultTruncated !== (value.length > 70000) && !(item.resultTruncated === undefined && value.length <= 70000)) throw Error('resultTruncated flag differs');
  }
  const spec = specClip(value, units);
  const kd = spec.split ? 'KD-1' : '';
  if (!spec.split && lair !== spec.sliced) throw Error('Lair clip differs from the spec outside the pair cut');
  emit(name, [units, str(value)], `${Buffer.byteLength(spec.sliced)},${flag(spec.over)}`, kd);
}

// ---- settleAttempt ----
function settleCase(o, name = 'settle') {
  const target = { status: 'running', pid: '1', pidStartedAt: 'p', resultUnknown: true, reapFailed: o.reapFailed ? true : undefined, place: o.hasPlace ? { dir: 'd' } : undefined,
    error: undefined, ignoredNew: undefined };
  const got = { status: 'failed', error: o.error, unconfirmed: o.unconfirmed, files: o.files === undefined ? undefined : Array.from({ length: o.files }, () => 'f'),
    blocked: o.blocked ? 'b' : undefined, ignoredNew: o.ignoredNew ? ['n'] : undefined };
  const removing = api.settleAttempt(target, got);
  let err = target.error;
  let kd = '';
  if (err !== undefined) {
    const spec = specClip(o.error, 4000);
    if (spec.split) { err = spec.sliced; kd = 'KD-1'; }
  }
  const answer = [flag(!('pid' in target)), flag(target.resultUnknown === true), err === undefined ? '-' : 'e' + Buffer.byteLength(err),
    flag('ignoredNew' in target && target.ignoredNew !== undefined), flag(removing !== undefined)].join(',');
  emit(name, [flag(o.unconfirmed), opt(o.error), o.files === undefined ? '-' : o.files, flag(o.blocked), flag(o.ignoredNew), flag(o.reapFailed), flag(o.hasPlace)], answer, kd);
}
const randError = () => {
  const k = pick(6);
  if (k === 0) return undefined;
  if (k === 1) return '';
  if (k === 2) return randText(1 + pick(30));
  const units = 3990 + pick(20);
  return randText(units);
};
const randSettle = () => ({ unconfirmed: chance(0.3), error: randError(), files: chance(0.25) ? undefined : pick(3) === 0 ? 0 : 1 + pick(2), blocked: chance(0.25), ignoredNew: chance(0.3),
  reapFailed: chance(0.3), hasPlace: chance(0.7) });

// ---- settleWriteRecord (picks) ----
function pickCase(attempts, policyOn, recovered, name = 'pick') {
  const list = attempts.map((a, i) => ({ ...a, index: i }));
  let firstIdx;
  const filtered = [];
  list.find = function (f) { const r = Array.prototype.find.call(this, f); firstIdx = r ? this.indexOf(r) : undefined; return r; };
  list.filter = function (f) { const r = Array.prototype.filter.call(this, f); filtered.push(r.length); return r; };
  api.setBody('body');
  const item = { write: { attempts: list } };
  const auto = api.settleWriteRecord(item, { recovered, policyOn, language: 'ko', diffs: new Map(), omitted: false });
  const answer = [auto === undefined ? '-' : auto.index, filtered[filtered.length - 1], APPLY_MODE[api.mode().kind], firstIdx === undefined ? '-' : firstIdx].join(',');
  emit(name, [flag(policyOn), flag(recovered), attsTok(attempts)], answer);
}

// ---- cutPaths ----
function cutCase(n) {
  const out = api.cutPaths(Array.from({ length: n }, (_, i) => 'p' + i));
  const kept = n > 40 ? out.length - 1 : out.length;
  const rest = n > 40 ? Number(/\d+/.exec(out[out.length - 1])[0]) : 0;
  emit('cut', [n], `${kept},${rest}`);
}

// ---- placeSweepSets ----
const DATA = 'data';
const IDS = ['i0', 'i1', 'i2', 'i3'];
const DIRS = ['d0', 'd1', 'd2', 'd3', ''];
const ROOTS = ['r0', 'r1', 'r2'];
const AIDS = ['a0', 'a1', 'a2'];
const randAttemptP = () => ({ id: one(AIDS), status: chance(0.35) ? one(['running', 'preparing']) : one(STATUSES), place: chance(0.7) ? { dir: one(DIRS) } : undefined,
  placeRemoved: chance(0.3) ? { reason: 'x' } : undefined, workerStarted: chance(0.4) ? true : undefined, startCheckpoint: chance(0.3) ? 'c' : undefined });
const randDeleg = () => ({ id: one(IDS), write: { root: one(ROOTS), attempts: many(3, randAttemptP) } });
function sweepCase(sessions, dropped, name = 'sweep') {
  const sets = api.placeSweepSets(sessions, dropped, DATA);
  const answer = ['live', 'roots', 'known', 'released'].map(k => { const a = [...sets[k]]; return `${a.length}:${a.join('|')}`; }).join(';');
  const items = sessions.flatMap(s => s.delegations ?? []).filter(item => item.write);
  const tok = items.map(item => `${str(item.id)} ${str(item.write.root)} ${item.write.attempts.length} ${item.write.attempts.map(a =>
    `${str(api.placeDir(DATA, item.id, a.id))} ${STAT[a.status]} ${opt(a.place?.dir)} ${flag(a.placeRemoved)} ${flag(a.workerStarted)} ${flag(a.startCheckpoint)}`).join(' ')}`.trim());
  emit(name, [items.length, ...tok, dropped.length, ...dropped.map(str)], answer);
}
const randSessions = () => many(3, () => ({ delegations: chance(0.1) ? undefined : many(3, () => chance(0.25) ? { id: one(IDS) } : randDeleg()) }));

// ---- build ----
function build() {
  // hand-picked
  workerCase('', ''); workerCase('a', 'b'); workerCase('a//b/', '/c'); workerCase('../x', 'y/../z'); workerCase('한글/é', 'x y');
  for (const [pickIdx, w] of [[0, { attempts: [att()] }], [0, { attempts: [att({ files: [] })] }], [0, { attempts: [att({ files: undefined })] }],
    [0, { attempts: [att({ filesError: 'x' })] }], [0, { attempts: [att({ blocked: 'b' })] }], [0, { attempts: [att({ reapFailed: true, blocked: 'b' })] }],
    [0, { attempts: [att()], ops: Array.from({ length: 40 }, () => 'o') }], [0, { attempts: [att()], ops: Array.from({ length: 39 }, () => 'o') }],
    [0, { attempts: [att(), att({ status: 'running' })] }], [1, { attempts: [att(), att()], outcome: { kind: 'applied' } }], [0, { attempts: [att()], outcome: { kind: 'discarded' } }]])
    applyCase({ status: 'completed' }, w, pickIdx);
  applyCase({ status: 'running' }, { attempts: [att()] }, 0);
  for (const a of [[], [att()], [att({ status: 'running' })], [att({ files: [] }), att({ place: undefined })]]) {
    for (const hasWrite of [true, false]) for (const outcome of [undefined, { kind: 'applied' }]) for (const scheduled of [false, true]) {
      waitCase(true, hasWrite, outcome, scheduled, a); applyWaitCase(true, hasWrite, false, outcome, scheduled, a); applyWaitCase(true, hasWrite, true, outcome, scheduled, a);
    }
    waitCase(false, true, undefined, false, a); applyWaitCase(false, true, false, undefined, false, a); liveCase(true, a); liveCase(false, a);
  }
  aggrCase([], false); aggrCase([], true);
  for (const s of STATUSES) { aggrCase([att({ status: s })], false); aggrCase([att({ status: s }), att({ status: s })], true); }
  for (const a of STATUSES) for (const b of STATUSES) for (const m of [false, true]) aggrCase([att({ status: a }), att({ status: b })], m);
  aggrCase([att({ status: 'interrupted' }), att({ status: 'unknown' })], true); aggrCase([att({ status: 'stopped' }), att({ status: 'interrupted' }), att({ status: 'unknown' })], true);
  // clip: exact boundaries, a pair cut at 4000 (KD-1), a long body at 70 000
  for (const u of [4000, 70000]) {
    clipCase('', u); clipCase('a'.repeat(u), u); clipCase('a'.repeat(u + 1), u); clipCase('한'.repeat(u), u); clipCase('한'.repeat(u + 1), u);
    clipCase('a'.repeat(u - 2) + '😀', u); clipCase('a'.repeat(u - 1) + '😀', u); clipCase('a'.repeat(u - 1) + '😀b', u); clipCase('😀'.repeat(u / 2 + 1), u);
    clipCase('é'.repeat(u - 1) + '😀' + '한', u);
  }
  settleCase({ unconfirmed: false, error: undefined, files: 0, blocked: false, ignoredNew: false, reapFailed: false, hasPlace: true });
  settleCase({ unconfirmed: false, error: undefined, files: 0, blocked: false, ignoredNew: true, reapFailed: false, hasPlace: true });
  settleCase({ unconfirmed: true, error: 'x', files: 0, blocked: true, ignoredNew: true, reapFailed: true, hasPlace: true });
  settleCase({ unconfirmed: false, error: '😀'.repeat(2500), files: undefined, blocked: false, ignoredNew: false, reapFailed: false, hasPlace: false });
  settleCase({ unconfirmed: false, error: 'a'.repeat(3999) + '😀' + 'b', files: 1, blocked: false, ignoredNew: false, reapFailed: false, hasPlace: true });
  pickCase([], true, false); pickCase([], false, true); pickCase([att()], true, false); pickCase([att()], true, true); pickCase([att(), att()], true, false);
  pickCase([att({ error: 'e' }), att({ error: 'e', status: 'failed' })], false, false); pickCase([att({ status: 'failed', error: 'e' }), att()], true, false);
  for (const n of [0, 1, 39, 40, 41, 42, 100]) cutCase(n);
  sweepCase([], []); sweepCase([{ delegations: undefined }], ['k']); sweepCase([{ delegations: [{ id: 'i0' }] }], ['i0', 'i0', 'i1']);
  sweepCase([{ delegations: [{ id: 'i0', write: { root: 'r0', attempts: [
    { id: 'a0', status: 'completed', place: { dir: 'd0' } }, { id: 'a1', status: 'running', place: { dir: 'd1' } }, { id: 'a2', status: 'failed', place: { dir: 'd2' }, workerStarted: true },
    { id: 'a0', status: 'failed', place: { dir: 'd3' }, startCheckpoint: 'c' }, { id: 'a1', status: 'failed', placeRemoved: { reason: 'x' } }, { id: 'a2', status: 'failed' }] } }] }], ['d0']);
  // random
  for (let i = 0; i < count; i += 1) {
    workerCase(randRel(), randRel());
    randApply();
    const wa = randAtts(4), outcome = randOutcome(), hasWrite = chance(0.85), wm = chance(0.9), sched = chance(0.2);
    waitCase(wm, hasWrite, outcome, sched, wa);
    applyWaitCase(wm, hasWrite, chance(0.25), outcome, sched, randAtts(4));
    liveCase(chance(0.9), randAtts(4));
    aggrCase(randAtts(5), chance(0.4));
    clipCase(randText(pick(3) === 0 ? 3990 + pick(20) : pick(40)), 4000);
    if (i % 10 === 0) clipCase(randText(69990 + pick(20)), 70000);
    settleCase(randSettle());
    pickCase(randAtts(5), chance(0.7), chance(0.25));
    cutCase(pick(120));
    sweepCase(randSessions(), many(3, () => one([...IDS, 'k0', 'k1'])));
  }
}

function buildPerf() {
  const big = n => Array.from({ length: n }, () => randAtt());
  const sessions = (m, per) => Array.from({ length: m }, (_, i) => ({ delegations: [{ id: 'item' + i, write: { root: 'root' + (i % 7), attempts: Array.from({ length: per }, (_, j) => ({ id: 'att' + j,
    status: one(['completed', 'failed', 'running', 'stopped']), place: chance(0.8) ? { dir: `/data/place/${i}/${j}` } : undefined, placeRemoved: chance(0.2) ? { reason: 'x' } : undefined,
    workerStarted: chance(0.4) ? true : undefined, startCheckpoint: chance(0.2) ? 'c' : undefined })) } }] }));
  sweepCase(sessions(100, 3), ['gone0', 'gone1'], 'sweep_M');
  sweepCase(sessions(2000, 3), ['gone0', 'gone1'], 'sweep_L');
  pickCase(big(50), true, false, 'pick_M');
  aggrCase(big(50), false, 'aggr_M');
  applyCase({ status: 'completed' }, { attempts: [att()], ops: [] }, 0, 'apply_T');
  applyWaitCase(true, true, false, undefined, false, [att(), att({ place: undefined })]);
  cases[cases.length - 1].name = 'wapply_T';
  settleCase({ unconfirmed: false, error: randText(8000), files: 1, blocked: false, ignoredNew: false, reapFailed: false, hasPlace: true }, 'settle_M');
}
if (mode === 'cases') build(); else buildPerf();
process.stdout.write(JSON.stringify(cases));

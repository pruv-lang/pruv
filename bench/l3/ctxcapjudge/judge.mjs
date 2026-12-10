import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [copy, seed, count] = process.argv.slice(2);
const hash = text => createHash('sha256').update(text).digest('hex');
function pinned(path, lines, prefix) {
  const text = readFileSync(join(copy, path), 'utf8');
  assert.equal(text.split('\n').length - 1, lines, path + ' line count');
  assert.equal(hash(text).slice(0, prefix.length), prefix, path + ' sha256');
  return text;
}
const context = pinned('src/backend/context-cap.ts', 130, 'bf56be371e51b3d6');
const limits = pinned('src/shared/context-limits.ts', 22, 'aefb1202fcf13515');

let measure;
const exportsList = [
  'CONTEXT_CAP_TOKENS', 'AUTO_COMPACT_LEGACY', 'AUTO_COMPACT_DEFAULT_TOKENS',
  'effectiveAutoCompact', 'layerStored', 'autoCompactToPhone', 'autoCompactFromPhone', 'autoCompactOfRequest',
  'contextLevel', 'contextReading', 'compactedAlready', 'restartAtCap', 'restartAfterCompaction',
  'startGuardedRestart', 'contextCapReached',
];
const code = (limits + context).replace(/^import .*\n/gm, '').replace(/^export /gm, '');
// The project of a session by path is host work; every case names it by id or not at all.
const policyProject = (session, projects) => projects.get(session.projectId);
const lair = new Function('restartLengthOf', 'logLine', 'message', 'policyProject',
  stripTypeScriptTypes(code) + '\nreturn {' + exportsList.join(',') + '};'
)((...args) => measure(...args), () => {}, String, policyProject);
const cases = [];
const encode = value => {
  if (Array.isArray(value)) return [value.length, ...value.flatMap(encode)];
  if (typeof value === 'string') return [Buffer.from(value).toString('hex') || '-'];
  return [Number(value)];
};
function add(op, args, expected, difference = null) {
  cases.push({input: [op, ...args.flatMap(encode)].join(' '), expected: String(Number(expected ?? -1)), difference});
}
// Chain packets are already flat numbers (`encode` would prefix every nested list with its length).
function addFlat(op, args, expected) {
  cases.push({input: [op, ...args].join(' '), expected: String(Number(expected ?? -1)), difference: null});
}

add('context_cap_tokens', [], lair.CONTEXT_CAP_TOKENS);
add('auto_compact_default', [], lair.AUTO_COMPACT_DEFAULT_TOKENS);
lair.AUTO_COMPACT_LEGACY.forEach(([percent, tokens], i) => {
  add('legacy_percent_' + i, [], percent);
  add('legacy_tokens_' + i, [], tokens);
});

const bits = [false, true];
const numbers = [-2, 0, 49, 50, 69, 70, 71, 149999, 150000, 150001, 199999, 200000, 200001, 249999, 250000, 250001];
function numeric(n) {
  for (const has of bits) {
    add('from_phone', [has, n], lair.autoCompactFromPhone(has ? n : null));
    add('of_request', [false, -1, has, n], lair.autoCompactOfRequest({percent: has ? n : null}));
    // Token counts are never negative; -1 in the packet means null.
    if (n < 0) continue;
    const tokens = has ? n : null;
    add('to_phone', [tokens ?? -1], lair.autoCompactToPhone(tokens));
    add('of_request', [true, tokens ?? -1, false, 0], lair.autoCompactOfRequest({tokens}));
    for (const threshold of [0, 150000, 200000, 250000, 250001]) {
      add('context_level', [n, has ? threshold : -1], ['ok', 'over', 'cap'].indexOf(lair.contextLevel(n, has ? threshold : null)));
    }
    measure = () => ({tokens: has ? n : undefined});
    add('cap_full', [tokens ?? -1], lair.contextCapReached({turns: []}, {}, () => '', () => true));
  }
}
numbers.forEach(numeric);

// A stored value in the packet: -1 unset (inherit), 0 off, else tokens.
const storedValues = [-1, 0, 150000, 200000, 250000];
const unset = value => value === -1 ? undefined : value;
const storedCode = value => value === undefined ? -1 : value;
for (const global of storedValues) {
  for (const layer of storedValues) {
    const expected = lair.effectiveAutoCompact(unset(global), {project: {autoCompactTokens: unset(layer)}});
    add('effective', [global, layer], expected);
    if (layer === -1) {
      assert.equal(lair.effectiveAutoCompact(unset(global)), expected);
      assert.equal(lair.effectiveAutoCompact(unset(global), {project: undefined}), expected);
    }
  }
}

// nodes: [parent, stored]; a parent outside 0..n is an id that sessionById does not find, -1 is no parent.
function chain(start, nodes, project, global = -1) {
  const sessions = new Map(nodes.map(([parent, stored], i) => ['s' + i, {
    id: 's' + i, autoCompactTokens: unset(stored), parent: parent < 0 ? undefined : {sessionId: 's' + parent},
    projectId: i === start && project !== -1 ? 'p' : undefined,
  }]));
  const target = {
    session: sessions.get('s' + start), sessionById: id => sessions.get(id),
    projects: new Map([['p', {autoCompactTokens: unset(project)}]]),
  };
  const flat = [start, nodes.length, ...nodes.flat(), project];
  addFlat('session_layer', flat, storedCode(lair.layerStored(target)));
  addFlat('session_effective', [global, ...flat], lair.effectiveAutoCompact(unset(global), target));
}

function readTurns(execution, sameSlot, hasMax) {
  // Distinct numeric maxima recover the selected index from the Lair result.
  const turns = execution.map((value, index) => ({
    execution: value ? {} : undefined,
    slot: sameSlot[index] ? '자리🙂' : 'other',
    context: {max: hasMax[index] ? index : 'not numeric'},
  }));
  let seen = -1;
  measure = (_, turn) => { seen = turns.indexOf(turn); return {tokens: undefined}; };
  assert.equal(lair.contextReading({turns}, turn => turn.slot, () => true, null), null);
  add('last_exec', [execution], seen);

  // Anchor the slot independently without introducing a numeric maximum.
  const anchor = {execution: {}, slot: '자리🙂'};
  measure = (_, turn) => {
    assert.equal(turn, anchor);
    return {tokens: 150000};
  };
  const reading = lair.contextReading({turns: [...turns, anchor]}, turn => turn.slot, () => true, 150000);
  if (reading) {
    assert.deepEqual({...reading, max: 0}, {tokens: 150000, max: 0, threshold: 150000, cap: lair.CONTEXT_CAP_TOKENS, level: 'over'});
  }
  add('last_max', [execution, sameSlot, hasMax], reading?.max);
}

function compact(threads, notSummary, after, failed, thread, turn, absent = false) {
  const compactions = threads.map((threadId, i) => ({
    threadId, kind: notSummary[i] ? 'compact' : 'summary', afterTurnId: after[i],
    trigger: failed[i] ? 'auto' : 'manual', status: 'failed',
  }));
  add('compacted_already', [threads, notSummary, after, failed, thread, turn],
    lair.compactedAlready({compactions: absent ? undefined : compactions}, {id: turn}, thread));
}

const flags = n => Array.from({length: 2 ** n}, (_, mask) => Array.from({length: n}, (_, i) => !!(mask & (1 << i))));
function deps(restarting = false, blocked = false) {
  const set = new Set(restarting ? ['session'] : []);
  return {
    restarting: () => set, blocked: () => blocked, slotOf: () => '', isUserTurn: () => true,
    begin: () => {}, isActive: () => true, live: () => undefined, drain: () => assert.fail('unexpected drain'),
  };
}

for (const args of flags(5)) {
  const [restarting, blocked, completed, isLast, capReached] = args;
  const turn = {id: 'turn', status: completed ? 'completed' : 'failed'};
  const session = {id: 'session', turns: isLast ? [turn] : [turn, {id: 'later'}]};
  measure = () => ({tokens: capReached ? 250000 : 249999});
  add('at_cap', args, lair.restartAtCap(session, turn, deps(restarting, blocked)));
}

for (const args of flags(7)) {
  const [auto, complete, failed, temporary, runAs, hasLast, lastIsAfter] = args;
  const last = {id: '끝', status: 'completed'};
  const session = {id: 'session', temporary, runAs: runAs ? 'role' : undefined, turns: hasLast ? [last] : []};
  const record = {trigger: auto ? 'auto' : 'manual', status: complete ? 'completed' : failed ? 'failed' : 'running',
    afterTurnId: lastIsAfter ? last.id : 'other'};
  measure = () => ({tokens: 250000});
  add('after_compaction', args, lair.restartAfterCompaction(session, record, deps()));
}

for (const args of flags(2)) {
  const [started, active] = args;
  const session = {id: 'session'};
  const live = {id: 'session'};
  const fake = deps();
  let drained = 0;
  let failures = 0;
  fake.isActive = () => active;
  fake.live = () => live;
  fake.drain = current => { assert.equal(current, live); drained++; };
  const result = lair.startGuardedRestart(fake, session, () => {
    assert(fake.restarting().has(session.id));
    if (!started) throw new Error('begin failed');
  }, () => { failures++; });
  assert.equal(result, started);
  assert.equal(failures, Number(!started));
  assert.equal(fake.restarting().size, 0);
  add('drain_now', args, drained);
}

function fast(args, tokens, after, completed, id, absent = false) {
  const [exec, hasTokens, isLast] = args;
  const turn = {id, execution: exec ? {} : undefined, context: {tokens: hasTokens ? tokens : undefined}};
  const compactions = after.map((afterTurnId, i) => ({
    afterTurnId, status: completed[i] ? 'completed' : 'failed',
  }));
  const session = {turns: isLast ? [turn] : [turn, {id: id + '!'}], compactions: absent ? undefined : compactions};
  let calls = 0;
  // A full verdict of true distinguishes falling through from early false.
  measure = () => { calls++; return {tokens: 250000}; };
  const reached = lair.contextCapReached(session, turn, () => '', () => true);
  assert.equal(calls, Number(reached));
  add('cap_fast_reject', [exec, hasTokens ? tokens : -1, isLast, after, completed, id], !reached);
}

for (const args of flags(3)) {
  for (const tokens of [0, 249999, 250000]) {
    fast(args, tokens, [], [], '끝', true);
    fast(args, tokens, ['끝', '끝', 'other'], [0, 1, 1], '끝');
    fast(args, tokens, ['끝', 'other'], [0, 1], '끝');
  }
}
readTurns([], [], []);
readTurns([0, 1, 1, 0, 1], [1, 1, 1, 1, 0], [1, 1, 1, 1, 1]);
compact([], [], [], [], '줄', '끝', true);
compact(['줄', '줄', '줄'], [1, 1, 0], ['끝', 'other', '끝'], [0, 0, 0], '줄', '끝');
compact(['줄', '다른'], [1, 1], ['other', '끝'], [1, 0], '줄', '끝');
compact(['줄'], [1], ['끝'], [0], '줄', '끝');

// Mismatched columns are a port-only host contract, checked separately.
add('last_max', [[1], [], [1]], -1, 'KD-1');
add('last_max', [[1], [1], []], -1, 'KD-1');
add('compacted_already', [['x'], [], ['y'], [1], 'x', 'y'], false, 'KD-1');
add('compacted_already', [['x'], [1], [], [1], 'x', 'y'], false, 'KD-1');
add('compacted_already', [['x'], [1], ['y'], [], 'x', 'y'], false, 'KD-1');
add('cap_fast_reject', [true, 0, true, ['x'], [], 'x'], false, 'KD-1');

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state * n / 2 ** 32);
}
const ids = ['', 'turn', '한글', '🙂', 'a b', 'e\u0301', 'é'];
const id = () => ids[pick(ids.length)];
const bit = () => pick(2);
for (let i = 0; i < Number(count); i++) {
  const n = pick(17);
  const column = f => Array.from({length: n}, f);
  const after = column(id);
  const status = column(bit);
  readTurns(column(bit), column(bit), column(bit));
  compact(column(id), column(bit), after, status, id(), id());
  fast([bit(), bit(), bit()], numbers[1 + pick(numbers.length - 1)], after, status, id());
  if (i % 20 === 0) numeric(pick(300002) - 1);
  randomChain();
}
function randomChain() {
  const n = 1 + pick(pick(4) ? 8 : 64);
  const shape = pick(5);
  const dense = pick(3) === 0;
  const loop = pick(n);
  const nodes = Array.from({length: n}, (_, i) => {
    // 0 any index, 1 straight line, 2 line closing into a cycle of 1..3, 3 missing parents, 4 self
    let parent = i + 1 < n ? i + 1 : -1;
    if (shape === 0) parent = pick(5) ? pick(n) : -1;
    if (shape === 2 && i === n - 1) parent = Math.max(0, n - 1 - pick(3));
    if (shape === 3 && pick(4) === 0) parent = pick(2) ? -1 : n + pick(3);
    if (shape === 4 && i === loop) parent = i;
    const stored = (dense ? pick(2) : pick(n + 2) === 0) ? storedValues[1 + pick(4)] : -1;
    return [parent, stored];
  });
  const start = pick(3) ? 0 : pick(n);
  chain(start, nodes, storedValues[pick(5)], storedValues[pick(5)]);
}

// Fixed cases (GAPS LMAPWXWY-T1).
const before = cases.length;
const odd = [...Array.from({length: 32}, (_, i) => String.fromCharCode(i)), '"', '\\', '\u2028', '\u2029', '\uFEFF'];
for (const c of ['', ...odd]) {
  compact([c], [1], [c], [0], c, c);
  compact([c, 'x' + c], [1, 1], [c, c], [0, 0], c, c);
  compact(['t' + c, c + 't'], [1, 1], ['a', 'a'], [1, 1], 't', 'a');
  compact(['t'], [1], [c + 'a'], [0], 't', 'a');
  compact(['t'], [1], ['a' + c], [0], 't', 'a');
  fast([1, 1, 1], 0, [c], [1], c);
  fast([1, 1, 1], 0, [c + 'a', 'a' + c], [1, 1], 'a');
}
compact([], [], [], [], '', '');
fast([1, 1, 1], 0, [], [], '');
readTurns([], [], []);
chain(0, [[0, -1]], 200000);
chain(0, [[0, -1]], -1);
chain(0, [[1, -1], [2, -1], [-1, -1]], 0, 250000);
chain(0, [[1, -1], [0, -1]], -1, 200000);
chain(0, [[1, -1], [2, -1], [0, -1]], 150000);
chain(0, [[1, -1], [2, -1], [1, 0]], 150000);
chain(0, [[1, -1], [-1, 0]], 250000);
chain(0, [[7, -1]], 200000);
chain(0, [[-1, 0]], 250000, 150000);
for (const n of [2, 8, 64]) {
  // The only value is on the last node of a straight line: the walk needs all n steps.
  chain(0, Array.from({length: n}, (_, i) => [i + 1 < n ? i + 1 : -1, i + 1 < n ? -1 : 200000]), 0);
}
for (const c of cases.slice(before)) c.fixed = true;

process.stdout.write(JSON.stringify(cases));

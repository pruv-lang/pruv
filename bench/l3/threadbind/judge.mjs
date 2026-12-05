import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [copy, config] = process.argv.slice(2);
const { seed, count } = JSON.parse(readFileSync(config, 'utf8'));
const engines = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];

function source(path, imports, declarations = []) {
  const lines = readFileSync(resolve(copy, 'src', path), 'utf8').split('\n');
  assert.deepEqual(lines.filter(line => line.startsWith('import ')), imports);
  for (const declaration of declarations) {
    assert(lines.includes(declaration), path + ' is missing ' + declaration);
  }
  return lines.filter(line => !imports.includes(line)).join('\n');
}

const binding = source('backend/engine-thread-binding.ts', [
  "import type { EngineThread, Session, Turn, Usage } from '../shared/contracts';",
  "import { WireError, wire } from '../shared/i18n/wire';",
  "import type { EngineRewind } from '../shared/send-cancel-types';",
], [
  'export function bindThread(session: Session, turn: Turn, slot: string, threadId: string): boolean {',
  'const EXTERNAL_FORKS_LIMIT = 20;',
  'export function assertNotForkPending(binding: EngineThread | undefined): string | undefined {',
  'export function withoutUsageTotal(binding: EngineThread | undefined): EngineThread {',
  'export function recordCost(session: Session, turn: Turn, slot: string, threadId: string, total: number, before: EngineThread | undefined, usageTotal?: Usage): void {',
]);
const summary = source('backend/summary-plan.ts', [
  "import { threadSlot, summarizesThread } from '../logic/records';",
  "import { ENGINE_LABELS, type EngineId, type Handoff, type HandoffPlan, type Session, type Turn } from '../shared/contracts';",
  "import { withJosa } from '../shared/i18n/core';",
  "import { wire, type WireText } from '../shared/i18n/wire';",
  "import { originLabel } from './engine-names';",
  "import { hasImportedRecord } from './handoff';",
], [
  '  const last = [...handed].reverse().find(turn => turn.execution && turn.dispatch !== \'pending\' && turn.interruption !== \'app-exit\');',
]);
const records = source('logic/records.ts', ["import type { EngineId } from '../shared/contracts';"]);
const summarizes = [
  'export function summarizesThread(engine: EngineId): boolean {',
  "  return engine === 'claude';",
  '}',
].join('\n');
assert(records.includes(summarizes));
const modulePath = resolve(config, '../oracle.mts');
writeFileSync(modulePath, [
  'const wire = (key, data) => ({ key, data });',
  'class WireError extends Error { constructor(text, message) { super(message); this.text = text; } }',
  'const withJosa = label => label;',
  'const ENGINE_LABELS = Object.fromEntries(' + JSON.stringify(engines) + '.map(engine => [engine, engine]));',
  'const originLabel = engine => engine;',
  'const hasImportedRecord = session => session.imported;',
  'const threadSlot = (engine, account) => account ? engine + ":" + account : engine;',
  binding, summary, summarizes, 'export { EXTERNAL_FORKS_LIMIT, threadSlot };',
].join('\n'));
const {
  EXTERNAL_FORKS_LIMIT, bindThread, threadInput, assertNotForkPending, withoutUsageTotal,
  recordCost, summaryPlanOf, summarizesThread, threadSlot,
} = await import(pathToFileURL(modulePath).href);

const slot = 'claude:slot';
const bit = Number;
const str = id => 's' + Buffer.from(id ?? '', 'utf8').toString('hex');
function emit(tag, expected, ...words) {
  console.log([tag, JSON.stringify(expected), [tag, ...words].join(' ')].join('\t'));
}
emit('limit', EXTERNAL_FORKS_LIMIT);

function bindCase(temporary, beforeId, newId, fork, sent, forks) {
  const before = { threadId: beforeId, fork, lastTurnId: 'old-turn', usageTotal: {} };
  const other = {};
  const session = { temporary, engineThreads: { [slot]: before, other },
    externalThread: forks && { forks, name: 'source' } };
  const external = session.externalThread;
  const changed = bindThread(session, { id: 'new-turn', dispatch: sent ? 'sent' : 'pending' }, slot, newId);
  const bound = session.engineThreads[slot];
  const last = [undefined, 'old-turn', 'new-turn'].indexOf(changed ? bound.lastTurnId : undefined);
  assert(last >= 0);
  const recorded = external !== session.externalThread;
  assert.equal(session.engineThreads.other, other);
  if (changed) {
    assert.deepEqual(bound, { threadId: newId, ...(last ? { lastTurnId: bound.lastTurnId } : {}), lastEffort: null });
  } else {
    assert.equal(bound, before);
    assert.equal(session.externalThread, external);
  }
  emit('bind', changed ? 1 + 2 * last + 8 * bit(recorded) : 0,
    bit(temporary), bit(typeof beforeId === 'string'), str(beforeId), str(newId), bit(fork), bit(sent), bit(!!forks));
  if (recorded) assert.deepEqual(session.externalThread, {
    name: 'source', forks: [...forks.filter(id => id !== newId), newId].slice(-EXTERNAL_FORKS_LIMIT),
  });
}
function forkCase(forks, newId) {
  const tagged = forks.map((id, i) => id === newId ? newId : 'index:' + i);
  assert(!tagged.some((id, i) => forks[i] !== newId && id === newId));
  const session = { engineThreads: { [slot]: { fork: true } }, externalThread: { forks: tagged } };
  assert(bindThread(session, {}, slot, newId));
  const result = session.externalThread.forks;
  assert.equal(result.at(-1), newId);
  emit('fork', result.slice(0, -1).map(id => {
    assert(id.startsWith('index:'));
    return Number(id.slice(6));
  }).reverse(), str(newId), ...forks.map(str));
}

function inputCase(binding) {
  const result = threadInput(binding);
  assert.equal(result.threadId, binding?.threadId);
  if (Object.hasOwn(result, 'rewind')) assert.equal(result.rewind, binding.rewind);
  const flags = [bit(!!binding?.fork), bit(!!binding?.rewind)];
  emit('input', bit(result.forkThread === true) + 2 * bit(Object.hasOwn(result, 'rewind')), ...flags);
  let gate = 0;
  try {
    assert.equal(assertNotForkPending(binding), binding?.threadId);
  } catch (error) {
    gate = ['wireWork.engineImport.compactForkPending', 'wireWork.engineImport.compactRewindPending']
      .indexOf(error.text?.key) + 1;
    assert(gate > 0);
  }
  emit('compact', gate, ...flags);
}

const fields = ['threadId', 'browserTools', 'browserToolsVersion', 'lastTurnId', 'costTotalUsd',
  'usageTotal', 'lastEffort', 'fork', 'rewind', 'sentContext'];
const mask = object => fields.reduce((sum, key, i) => sum + (Object.hasOwn(object, key) ? 2 ** i : 0), 0);
for (let bits = 0; bits < 1024; bits++) {
  const binding = Object.fromEntries(fields.flatMap((key, i) => bits & (1 << i) ? [[key, key]] : []));
  const rest = withoutUsageTotal(bits ? binding : undefined);
  for (const [key, value] of Object.entries(rest)) assert.equal(value, binding[key]);
  emit('strip', mask(rest), bits);
}

const keys = ['inputTokens', 'cachedInputTokens', 'outputTokens', 'cacheWriteTokens'];
const counts = usage => keys.map(key => usage?.[key] ?? 0);
const usage = values => Object.fromEntries(keys.flatMap((key, i) => values[i] === undefined ? [] : [[key, values[i]]]));
function costCase(beforeId, boundId, threadId, oldCost, total, prev, now) {
  const before = { threadId: beforeId, costTotalUsd: oldCost, usageTotal: prev };
  const args = [bit(!!beforeId), bit(beforeId === threadId)];
  const probe = {};
  const probeUsage = usage([8, 8, 8, 8]);
  recordCost({}, probe, slot, threadId, 8, {
    ...before, costTotalUsd: oldCost === undefined ? undefined : 3,
    usageTotal: prev === undefined ? undefined : usage([3, 3, 3, 3]),
  }, probeUsage);
  const costBase = [undefined, 8, 5].indexOf(probe.costUsd);
  const usageBase = [undefined, 8, 5].indexOf(probe.usage?.inputTokens);
  assert(costBase >= 0 && usageBase >= 0);
  emit('base', costBase, ...args, bit(oldCost !== undefined));
  emit('base', usageBase, ...args, bit(prev !== undefined));

  const bound = { threadId: boundId, lastTurnId: 'bound', usageTotal: { inputTokens: 99 } };
  const session = { engineThreads: { [slot]: bound } };
  const original = {};
  const turn = { usage: original };
  recordCost(session, turn, slot, threadId, total, before, now);
  const notSmaller = total >= (costBase === 2 ? oldCost : 0);
  emit('cost', Object.hasOwn(turn, 'costUsd'), costBase, bit(notSmaller));
  if (Object.hasOwn(turn, 'costUsd')) {
    assert.equal(turn.costUsd, Math.round((total - (costBase === 2 ? oldCost : 0)) * 1e6) / 1e6);
  }
  if (now) emit('usage', turn.usage === original ? [] : counts(turn.usage), usageBase, ...counts(now), ...counts(prev));
  const after = session.engineThreads[slot];
  const write = after === bound ? 0 : after.usageTotal === bound.usageTotal ? 1 : 3;
  if (write) assert.deepEqual(after, { ...bound, costTotalUsd: total, ...(now ? { usageTotal: now } : {}) });
  emit('write', write, bit(typeof boundId === 'string'), str(boundId), str(threadId), bit(!!now));
}

function summaryCase(handoff, turns, to, thread, imported, canFrom, canTo, toAccount = 'receiver') {
  const handed = turns.map(([engine, pending, exit, account], i) => ({
    execution: engine < 0 ? undefined : { engine: engines[engine], model: 'turn:' + i, account: { id: account } },
    dispatch: pending ? 'pending' : 'sent',
    interruption: exit ? 'app-exit' : undefined,
  }));
  const [hasExecution, pending, appExit] = [
    handed.map(turn => bit(!!turn.execution)),
    handed.map(turn => bit(turn.dispatch === 'pending')),
    handed.map(turn => bit(turn.interruption === 'app-exit')),
  ];
  // Observe the last index through the original-thread model, even for fixtures
  // whose actual engine would force a record plan or an unavailable reason.
  const probeTurns = handed.map(turn => ({ ...turn, execution: turn.execution && { ...turn.execution, engine: 'claude' } }));
  const probe = summaryPlanOf({
    handoffFor: () => ({ omitted: 1 }), handedFor: () => ({ handed: probeTurns, mode: 'full' }),
    canSummarize: engine => engine === 'claude',
  }, { turns: probeTurns, engineThreads: Object.fromEntries(probeTurns.flatMap(turn => turn.execution
    ? [[threadSlot('claude', turn.execution.account.id), { threadId: 'probe' }]] : [])) }, 'codex');
  const end = probe.plan ? Number(probe.plan.model.slice(5)) : -1;
  if (probe.plan) {
    assert.equal(probe.plan.source, 'thread');
    assert.equal(probe.plan.account, probeTurns[end].execution.account.id || undefined);
  } else {
    assert.equal(probe.reasonI18n.key, 'wireRequests.summary.unavailable');
  }
  emit('last', end, handed.length, ...hasExecution, ...pending, ...appExit);

  const from = turns[end]?.[0] ?? -1;
  const fromAccount = turns[end]?.[3];
  const deps = {
    handoffFor: () => handoff,
    handedFor: () => ({ handed, mode: 'delta' }),
    canSummarize: (engine, account) => engine === engines[to] && account === toAccount ? canTo : canFrom,
  };
  const session = { turns: handed, model: 'receiving-model', imported,
    engineThreads: from < 0 ? {} : { [threadSlot(engines[from], fromAccount)]: { threadId: thread } } };
  const result = summaryPlanOf(deps, session, engines[to], toAccount);
  const reason = ['sameThread', 'withinLimit', 'alreadySummarized', 'unavailable']
    .indexOf(result.reasonI18n?.key.replace('wireRequests.summary.', ''));
  assert(result.plan || reason >= 0);
  const code = result.plan || reason === 3 ? 3 : reason;
  const omitted = handoff?.omitted ?? 0;
  const covers = handoff?.summary?.covers ?? 0;
  const covered = result.plan?.covered ?? (code === 2 ? omitted : code === 3 ? omitted - result.reasonI18n.data.left : 0);
  const left = result.reasonI18n?.data?.left ?? omitted - covered;
  emit('reason', [code, covered, left], bit(!!handoff), omitted, covers);

  if (code !== 3) return;
  let choice;
  if (result.plan) {
    const plan = result.plan;
    assert.equal(plan.to, engines[to]);
    assert.equal(plan.omitted, omitted);
    assert.equal(plan.handed, handed);
    assert.equal(plan.mode, 'delta');
    if (plan.source === 'thread') {
      choice = 0;
      assert.equal(plan.by, engines[from]);
      assert.equal(plan.threadId, thread);
      assert.equal(plan.model, handed[end].execution.model);
      assert.equal(plan.account, fromAccount || undefined);
    } else {
      choice = 1;
      assert.equal(plan.source, 'record');
      assert.equal(plan.by, engines[to]);
      assert.equal(plan.model, session.model);
      assert.equal(plan.account, toAccount || undefined);
    }
  } else {
    const names = result.reasonI18n.data.namesEn.split(' and ');
    choice = names.length === 2 ? 2 : 3;
    assert.deepEqual(names, choice === 2 ? [engines[from], engines[to]] : [engines[to]]);
  }
  emit('plan', choice, from, to, bit(!!thread), bit(imported),
    bit(from >= 0 && deps.canSummarize(engines[from], fromAccount)), bit(canTo));
}

for (const [i, engine] of engines.entries()) emit('summarizes', summarizesThread(engine), i);
emit('summarizes', summarizesThread(undefined), -1);
inputCase(undefined);
for (const fork of [false, true]) for (const rewind of [0, { anchor: 'turn' }]) inputCase({ threadId: '', fork, rewind });
for (const n of [0, 18, 19, 20, 21, 40]) {
  for (const duplicates of [false, true]) {
    const list = Array.from({ length: n }, (_, i) => duplicates && i % 5 === 0 ? '' : '기록' + (i % 4));
    forkCase(list, '');
    bindCase(false, undefined, '', true, false, list);
  }
}
forkCase(['', '', ''], '');
for (const id of [undefined, '', 'same', 'other']) {
  for (const next of ['', 'same']) {
    for (const temporary of [false, true]) for (const fork of [false, true]) {
      for (const sent of [false, true]) bindCase(temporary, id, next, fork, sent, ['other', next]);
    }
    for (const oldCost of [undefined, 3]) {
      costCase(id, id, next, oldCost, 3, usage([4, 3, 2, 1]), usage([4, 3, 2, 1]));
      costCase(id, id, next, oldCost, 2.9, undefined, undefined);
    }
  }
}
for (let k = 0; k < 4; k++) {
  const lower = [4, 3, 2, 1];
  lower[k]--;
  costCase('id', 'id', 'id', 2, 2.0000006, usage([4, 3, 2, 1]), usage(lower));
}
costCase('id', 'id', 'id', 3, 3, usage([4, , 1]), usage([4, , 1]));
const lastTurns = [[1, false, false, 'old'], [1, false, false, 'sender'], [0, true, false], [1, false, true]];
summaryCase(undefined, [], 0, '', false, false, false);
summaryCase({ omitted: 0 }, [], 0, '', false, false, false);
for (const covers of [0, 3, 4, 5]) summaryCase({ omitted: 4, summary: { covers } }, lastTurns, 0, 't', false, true, false);
summaryCase({ omitted: 4 }, [[1, true, false], [1, false, true], [-1, false, false]], 0, 't', false, true, false);
summaryCase({ omitted: 4 }, lastTurns, 0, 't', true, true, true);
summaryCase({ omitted: 4 }, lastTurns, 0, '', false, true, false);
summaryCase({ omitted: 4 }, lastTurns, 1, 't', false, false, false);

let state = seed >>> 0;
function random(max) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 4294967296 * max);
}
const flag = () => !!random(2);
const id = () => ['', 'a', 'b', '🟢', '한글'][random(5)];
for (let i = 0; i < count; i++) {
  const next = id();
  const forks = Array.from({ length: random(45) }, id);
  forkCase(forks, next);
  bindCase(flag(), flag() ? id() : undefined, next, flag(), flag(), flag() ? forks : undefined);
  inputCase(flag() ? { threadId: next, fork: flag(), rewind: flag() ? {} : undefined } : undefined);
  costCase(flag() ? id() : undefined, flag() ? id() : undefined, next,
    flag() ? random(5) : undefined, random(8) / 2,
    flag() ? usage([random(5), random(5), random(5)]) : undefined,
    flag() ? usage([random(5), random(5), random(5), random(5)]) : undefined);
  const turns = Array.from({ length: random(9) }, () => [random(11) - 1, flag(), flag(), id()]);
  summaryCase(flag() ? { omitted: random(8), summary: { covers: random(8) } } : undefined,
    turns, random(10), id(), flag(), flag(), flag(), id());
}

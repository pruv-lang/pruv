import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [mode, dir, seedArg, countArg, ...runners] = process.argv.slice(2);
const commit = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const path = 'src/desktop/remote-door.ts';
const pin = '0762f9cbb3d9bc1761412c0748553ab72f769ea011b4a861d853f7e29a24a31f';
assert.ok(mode === '--lair' || mode === '--lair-copy');
const bytes = mode === '--lair'
  ? execFileSync('git', ['-C', dir, 'show', `${commit}:${path}`])
  : readFileSync(join(dir, path));
assert.equal(createHash('sha256').update(bytes).digest('hex'), pin, 'whole-file oracle pin');
const source = bytes.toString('utf8');
const assignment = 'state.registryEpoch = Math.max(state.registryEpoch, request.epoch + 1);';
assert.equal(source.split('\n')[178].trim(), assignment);
const rhs = source.split('\n')[178].trim().slice('state.registryEpoch = '.length, -1);
const scalarOracle = new Function('current', 'stale', `return ${rhs.replace('state.registryEpoch', 'current').replace('request.epoch', 'stale')};`);

function evaluate(text, advanceEpoch) {
  class CapturedHost {
    constructor(options) { this.cleanup = options.onRegistryEpochCleanup; }
  }
  const local = text.replace(/^import .+;$/gm, '').replace(/^export /gm, '');
  return new Function('RemoteHost', 'collectSshLinkInfo', 'advanceEpoch',
    `${stripTypeScriptTypes(local)}\nreturn {createRemoteDoor, createDoorEpochs};`)(CapturedHost, () => undefined, advanceEpoch);
}
function edit(before, after, text = source) {
  assert.equal(text.split(before).length, 2, before);
  return text.replace(before, after);
}
const original = evaluate(source);
const patch = edit(assignment, 'state.registryEpoch = advanceEpoch(state.registryEpoch, request.epoch);');
const max = Number.MAX_SAFE_INTEGER;
const max32 = 0xffffffff;
const pairs = new Map();
const key = (a, b) => `${a} ${b}`;

function adapter(native, limit = max) {
  return (current, stale) => {
    const admitted = Number.isSafeInteger(current) && current >= 0 && current <= limit
      && Number.isSafeInteger(stale) && stale >= 0 && stale < limit;
    return admitted ? native(current, stale) : Math.max(current, stale + 1);
  };
}

function setup(api, current, { closing = false, fail = false, replace = false } = {}) {
  const epochs = api.createDoorEpochs();
  epochs.start('door');
  const initial = epochs.state();
  initial.registryEpoch = current;
  const ops = [];
  let retry = fail;
  let replacement;
  const deferred = Promise.withResolvers();
  const snapshot = state => ({
    door: state.doorInstanceId, epoch: state.registryEpoch,
    barrier: state.cleanupBarrier && { ...state.cleanupBarrier },
    completed: [...state.cleanupDone], auth: [...state.deviceAuth],
    revision: state.lastAuthRevision, participants: [...state.participantGenerations],
  });
  const host = api.createRemoteDoor({
    doorEpochs: epochs,
    ipc: { handle: name => assert.equal(name, 'lair:remote-host') },
    backendFailure: () => '',
    backendClosing: () => closing,
    forgetCanvas: device => ops.push(['canvas', device]),
    forgetPicks: device => ops.push(['picks', device]),
    callBackend: async request => {
      ops.push(['backend', request]);
      if (replace && request.kind === 'watch-workspace') await deferred.promise;
      if (retry && request.kind === 'watch-file') {
        retry = false;
        throw new Error('synthetic rejection');
      }
    },
  });
  return {
    initial,
    async cleanup(epoch, devices = [], cleanupId = 'c', doorInstanceId = 'door') {
      ops.length = 0;
      const barrier = initial.cleanupBarrier;
      const job = host.cleanup({ doorInstanceId, cleanupId, epoch, devices: devices.map(deviceId => ({ deviceId })) });
      const pending = snapshot(initial);
      if (replace) {
        epochs.start('door');
        replacement = epochs.state();
        replacement.registryEpoch = 31;
        deferred.resolve();
      }
      const result = await job;
      const active = epochs.state();
      return {
        result, pending, initial: snapshot(initial), active: snapshot(active),
        sameState: active === initial, installedReplacement: !!replacement && active === replacement,
        sameBarrier: barrier === initial.cleanupBarrier, ops: ops.slice(),
      };
    },
  };
}

async function trace(api) {
  const cases = new Map();
  for (const [label, current, stale, devices, options] of [
    ['zero devices', 0, 0, []],
    ['stale below current', 9, 3, ['d1', 'd2']],
    ['stale equal to current', 4, 4, ['d1']],
    ['stale above current', 2, 5, ['d1', 'd2']],
    ['already closing', 3, 3, ['d1', 'd2'], { closing: true }],
    ['replacement on last device', 4, 8, ['d1'], { replace: true }],
    ['replacement before next device', 4, 8, ['d1', 'd2'], { replace: true }],
    ['max safe result', 2, max - 1, []],
    ['max safe stale fallback', 2, max, []],
    ['max safe current', max, 3, []],
    ['32-bit increment fallback', 3, max32, []],
    ['32-bit current fallback', max32 + 1, 3, []],
    ['fraction fallback', 2, 2.5, []],
    ['negative fallback', -3, -2, []],
    ['NaN fallback', 0, NaN, []],
    ['infinite fallback', Infinity, 0, []],
    ['negative zero', -0, -0, []],
  ]) {
    cases.set(label, await setup(api, current, options).cleanup(stale, devices));
  }
  cases.set('wrong door', await setup(api, 3).cleanup(5, ['d1'], 'c', 'other'));
  const repeats = setup(api, 0);
  cases.set('first', await repeats.cleanup(3, ['d1']));
  repeats.initial.cleanupBarrier = { cleanupId: 'previous', staleEpoch: 99 };
  cases.set('duplicate', await repeats.cleanup(3, ['d2']));
  cases.set('same cleanup ID, different epoch', await repeats.cleanup(4, ['d2']));
  const retry = setup(api, 2, { fail: true });
  cases.set('failed', await retry.cleanup(7, ['d1', 'd2']));
  cases.set('retry', await retry.cleanup(7, ['d1', 'd2']));
  return cases;
}

const expected = await trace(original);
const must = (caseName, wanted) => {
  const row = expected.get(caseName);
  for (const [name, value] of Object.entries(wanted)) assert.deepEqual(row[name], value, `${caseName}: ${name}`);
  return row;
};
const deviceOps = device => [['canvas', device], ['picks', device],
  ['backend', { kind: 'watch-workspace', scope: null, subscriber: device }],
  ['backend', { kind: 'watch-file', target: null, subscriber: device }]];
assert.equal(must('zero devices', { result: true, ops: [] }).active.epoch, 1);
assert.equal(must('stale below current', { result: true, ops: [...deviceOps('d1'), ...deviceOps('d2')] }).active.epoch, 9);
assert.equal(must('stale equal to current', { result: true }).active.epoch, 5);
assert.equal(must('stale above current', { result: true }).active.epoch, 6);
must('already closing', { result: true, ops: [['canvas', 'd1'], ['picks', 'd1'], ['canvas', 'd2'], ['picks', 'd2']] });
for (const label of ['replacement on last device', 'replacement before next device']) {
  const replaced = must(label, { result: false, sameState: false, installedReplacement: true, ops: deviceOps('d1') });
  assert.equal(replaced.active.epoch, 31);
  assert.deepEqual(replaced.active.completed, []);
  assert.equal(replaced.active.barrier, null);
  assert.equal(replaced.initial.epoch, 4);
  assert.deepEqual(replaced.initial.barrier, { cleanupId: 'c', staleEpoch: 8 });
}
must('wrong door', { result: false, sameState: true, sameBarrier: true, ops: [] });
const duplicate = must('duplicate', { result: true, sameBarrier: true, ops: [] });
assert.deepEqual(duplicate.active.barrier, { cleanupId: 'previous', staleEpoch: 99 });
assert.deepEqual(must('same cleanup ID, different epoch', { result: true }).active.completed, ['c:3', 'c:4']);
const failed = must('failed', { result: false, sameState: true, ops: deviceOps('d1') });
assert.deepEqual(failed.active.barrier, { cleanupId: 'c', staleEpoch: 7 });
assert.deepEqual(failed.active.completed, []);
assert.equal(failed.active.epoch, 2);
const retry = must('retry', { result: true, ops: [...deviceOps('d1'), ...deviceOps('d2')] });
assert.equal(retry.active.epoch, 8);
assert.equal(retry.active.barrier, null);
assert.deepEqual(retry.active.completed, ['c:7']);
assert.equal(expected.get('max safe stale fallback').active.epoch, 2 ** 53);

const probe = adapter((a, b) => {
  pairs.set(key(a, b), [a, b]);
  return scalarOracle(a, b);
});
assert.deepEqual(await trace(evaluate(patch, probe)), expected);
const ordered = `if (deps.doorEpochs.state(request.doorInstanceId) !== state) return false;
      state.cleanupDone.add(key);
      ${assignment}`;
const mutants = [
  ['missing increment', 'stale equal to current', edit(assignment, 'state.registryEpoch = Math.max(state.registryEpoch, request.epoch);')],
  ['regression', 'stale below current', edit(assignment, 'state.registryEpoch = request.epoch + 1;')],
  ['advance before final identity check', 'replacement on last device',
    edit(ordered, `${assignment}
      if (deps.doorEpochs.state(request.doorInstanceId) !== state) return false;
      state.cleanupDone.add(key);`)],
];
for (const [name, label, text] of mutants) {
  const mutated = await trace(evaluate(text));
  assert.notDeepEqual(mutated.get(label), expected.get(label), name);
}

const fixed = [[0, 0], [0, 1], [1, 0], [3, 3], [9, 2], [2, 9], [max, max - 1], [max, 0], [max32, max32 - 1]];
const count = Number(countArg);
let seed = Number(seedArg);
assert.ok(Number.isInteger(seed) && seed > 0 && seed <= 0xffffffff);
assert.ok(Number.isSafeInteger(count) && count >= 20000);
function word() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}
function wide() { return (word() & 0x1fffff) * 2 ** 32 + word(); }
const rows = fixed.slice();
for (let i = 0; i < count; i++) {
  const a = wide(), b = wide() % max;
  rows.push(i % 4 === 0 ? [a % 500, b % 500] : i % 4 === 1 ? [a, b] : i % 4 === 2 ? [b, b] : [b + 1, b]);
}

const fixture = [...rows, ...pairs.values()];
for (const runner of runners) {
  const input = fixture.map(([a, b]) => key(a, b)).join('\n') + '\n';
  const actual = execFileSync(runner, { input, encoding: 'utf8' }).trimEnd().split('\n');
  assert.equal(actual.length, fixture.length);
  for (const [i, [a, b]] of fixture.entries()) assert.equal(actual[i], String(scalarOracle(a, b)), `${runner} row ${i}`);
  const table = new Map(fixture.map(([a, b], i) => [key(a, b), Number(actual[i])]));
  const native = (a, b) => {
    assert.ok(table.has(key(a, b)), `unjudged callback pair ${key(a, b)}`);
    return table.get(key(a, b));
  };
  for (const limit of [max, max32]) {
    assert.deepEqual(await trace(evaluate(patch, adapter(native, limit))), expected, `${runner} host limit ${limit}`);
  }
}
console.error(`AJV oracle ${pin}; seed ${seedArg}; ${fixed.length} fixed + ${count} seeded + ${pairs.size} callback pairs; ${expected.size} callback traces; ${mutants.length}/3 mutants killed; ${runners.length} native lanes`);
console.log(JSON.stringify(rows.map(([a, b]) => [a, b, scalarOracle(a, b)])));

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { EventEmitter } from 'node:events';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const SEED = 0x7ba21601;
const lines = readFileSync(process.argv[2], 'utf8').split(/\r?\n/);
const constants = [lines[11], lines[12], lines[14]].join('\n');
const reset = lines[136];
const wait = lines[147];
const advance = lines[151];
assert.match(reset, /Date\.now\(\) - entry\.startedAt >= HEALTHY_MS/);
assert.match(wait, /const wait = entry\.delay/);
assert.match(advance, /entry\.delay = Math\.min\(/);

function transition(resetLine = reset, waitLine = wait, advanceLine = advance) {
  return new Function('delay', 'elapsed', `
    ${constants}
    const Date = { now: () => elapsed };
    const entry = { delay, startedAt: 0 };
    if (elapsed !== null) {
      ${resetLine}
    }
    ${waitLine}
    ${advanceLine}
    return [wait, entry.delay];
  `);
}
const reference = transition();

const waits = [5000, 10000, 20000, 40000, 80000, 160000, 300000, 300000];
const test = (name, delay, elapsed, scheduled, next) => ({ name, delay, elapsed, scheduled, next });
const fixed = [
  ...waits.map((delay, i) => test(`sequence step ${i + 1}`, delay, 1, delay, waits[i + 1] ?? 300000)),
  test('just below healthy', 300000, 59999, 300000, 300000),
  test('exactly healthy', 300000, 60000, 5000, 10000),
  test('above healthy', 300000, 60001, 5000, 10000),
  test('clock rollback', 80000, -1, 80000, 160000),
  test('lowest safe elapsed', 80000, Number.MIN_SAFE_INTEGER, 80000, 160000),
  test('highest safe elapsed', 80000, Number.MAX_SAFE_INTEGER, 5000, 10000),
  test('below cap threshold', 149999, null, 149999, 299998),
  test('exact cap threshold', 150000, null, 150000, 300000),
  test('above cap threshold', 150001, null, 150001, 300000),
  test('direct retry at cap', 300000, null, 300000, 300000),
];
const outcome = (fn, row) => fn(row.delay, row.elapsed).join('|');
const target = row => [row.scheduled, row.next].join('|');
for (const row of fixed) assert.equal(outcome(reference, row), target(row), row.name);
for (const [name, mutant] of [
  ['exclusive healthy threshold', transition(reset.replace('>=', '>'))],
  ['schedule doubled delay', transition(reset, wait.replace('entry.delay', 'entry.delay * 2'))],
  ['uncapped doubling', transition(reset, wait, advance.replace('Math.min(entry.delay * 2, RESTART_MAX_MS)', 'entry.delay * 2'))],
]) {
  const witness = fixed.find(row => outcome(mutant, row) !== target(row));
  assert.ok(witness, name);
  console.log(`MUTANT ${name} killed by ${witness.name}`);
}

let state = SEED;
function random(limit) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % limit;
}
const seeded = Array.from({ length: 20_000 }, (_, i) => {
  const delay = 5000 + random(295001);
  const elapsed = i % 4 === 0 ? null : random(240001) - 120000;
  return test(i, delay, elapsed);
});
const tests = [...fixed, ...seeded];
const expected = tests.map(row => outcome(reference, row));
const input = tests.map(({ delay, elapsed }) => [delay, elapsed ?? ''].join('|')).join('\n') + '\n';

function checkCallbacks(runner) {
  // Strip imports and inject fakes only. Hooks let the judge inspect the pending
  // state and drive the stale/stopped guards without opening a timer or process.
  let source = lines.slice(9, 184).join('\n')
    .replace('export function createConnectors', 'function createConnectors')
    .replace('return {\n    /**', 'return { entries, later,\n    /**');
  if (runner) {
    source = source.replace(reset, 'entry.delay = resetDelay(entry.delay, Date.now() - entry.startedAt);')
      .replace(advance, 'entry.delay = advanceDelay(entry.delay);');
  }
  let now = 1_000_000;
  let failSpawn = false;
  const children = [];
  const timers = [];
  const errors = [];
  const windows = [];
  const create = new Function(
    'Date', 'process', 'spawn', 'shellInvocation', 'setTimeout', 'clearTimeout', 'randomUUID',
    'resetDelay', 'advanceDelay', stripTypeScriptTypes(source) + '\nreturn createConnectors;',
  )(
    { now: () => now },
    { platform: 'linux', kill() { assert.fail('process kill invoked'); } },
    () => {
      if (failSpawn) throw new Error('synthetic spawn failure');
      const child = new EventEmitter();
      child.stdout = new EventEmitter();
      child.stdout.setEncoding = () => {};
      children.push(child);
      return child;
    },
    () => ({ shell: 'fake', args: [] }),
    (fire, delay) => {
      const timer = { fire, delay, active: true, unref() {} };
      timers.push(timer);
      return timer;
    },
    timer => { timer.active = false; },
    () => 'fake-down-id',
    (delay, elapsed) => Number(run(runner, `${delay}|${elapsed}\n`)[0].split('|')[0]),
    delay => Number(run(runner, `${delay}|\n`)[0].split('|')[1]),
  );
  let spec = { id: 'fixture', command: 'fake', cwd: '/', enabled: true };
  const connector = create({
    specs: () => [spec],
    spec: () => spec,
    env: () => ({}),
    line() { assert.fail('unexpected line'); },
    reportError: error => errors.push(error.message),
    down: (id, run) => windows.push([id, run.from, run.to]),
  });
  connector.start();
  const current = () => connector.entries.get(spec.id);
  const latest = () => children.at(-1);
  const pending = () => timers.at(-1);
  function judgeTimer(wait, next) {
    assert.equal(pending().delay, wait);
    assert.equal(current().delay, next);
    assert.deepEqual(windows.at(-1), [spec.id, now, now + wait]);
  }
  function fireTimer() {
    const timer = pending();
    assert.ok(timer.active);
    timer.active = false;
    now += timer.delay;
    timer.fire();
  }
  for (const [i, delay] of waits.entries()) {
    now += 1;
    latest().emit('close');
    judgeTimer(delay, waits[i + 1] ?? 300000);
    fireTimer();
  }
  now += 60000;
  latest().emit('close');
  judgeTimer(5000, 10000);
  // A direct retry has no healthy-close reset, even when the clock has
  // advanced past the old child's health threshold.
  failSpawn = true;
  now += 60000;
  fireTimer();
  assert.equal(pending().delay, 10000);
  assert.equal(current().delay, 20000);
  assert.deepEqual(errors, ['synthetic spawn failure']);
  failSpawn = false;
  fireTimer();
  const staleChild = latest();
  const staleEntry = current();
  spec = { ...spec, command: 'replacement' };
  connector.sync(spec.id);
  assert.notEqual(current(), staleEntry);
  const scheduled = timers.length;
  staleChild.emit('close');
  connector.later({ ...staleEntry, stopped: false });
  assert.equal(timers.length, scheduled, 'stale child or entry restarted');
  current().stopped = true;
  connector.later(current());
  assert.equal(timers.length, scheduled, 'stopped entry restarted');
  connector.close();
  connector.later(staleEntry);
  assert.equal(timers.length, scheduled, 'closed connector restarted');
  console.log(`PASS ${runner ?? 'original'} callbacks: retry sequence, healthy reset, spawn failure, stale, stopped, closed`);
}
checkCallbacks();

function run(runner, packets) {
  const result = spawnSync(runner, { input: packets, encoding: 'utf8', maxBuffer: 2 * 1024 * 1024 });
  assert.ifError(result.error);
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trimEnd().split('\n');
}
for (const runner of process.argv.slice(3)) {
  const actual = run(runner, input);
  assert.equal(actual.length, expected.length, runner);
  for (let i = 0; i < expected.length; i++) assert.equal(actual[i], expected[i], `${runner}: ${tests[i].name}`);
  checkCallbacks(runner);
  console.log(`PASS ${runner}: ${fixed.length} fixed + ${seeded.length} seeded, seed 0x${SEED.toString(16)}`);
}

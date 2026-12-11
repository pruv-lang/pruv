import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const lines = readFileSync(process.argv[2], 'utf8').split('\n');
const declaration = lines.slice(180, 208).join('\n');
const prefix = lines[192].trim();
assert.match(declaration, /function reloadCrashedPage/);
assert.match(prefix, /^while /);

const shiftPrefix = new Function('reloadTimes', 'now', prefix);

function runShift(history, now) {
  const reloadTimes = history.slice();
  let comparisons = 0;
  // A proxy counts the pinned loop's reads of the leading value. Shift itself
  // reads that slot too, so count only explicit reads outside the shift call.
  const watched = new Proxy(reloadTimes, {
    get(target, key) {
      if (key === 'shift') return target.shift.bind(target);
      if (key === '0') comparisons++;
      return target[key];
    },
  });
  shiftPrefix(watched, now);
  const count = history.length - reloadTimes.length;
  assert.equal(comparisons, count + Number(reloadTimes.length > 0));
  return [count, ...reloadTimes];
}

function makeDriver(source) {
  return new Function('return ' + stripTypeScriptTypes(`(function () {
    type WebContents = any;
    let now = 0;
    const Date = { now: () => now };
    const timers = [];
    const setTimeout = (run, delay) => { timers.push({ run, delay }); return run; };
    const reloadTimers = new Map();
    const reloadPending = new Set();
    const rendererReloadTimes = new Map();
    const logs = [];
    const deps = { quitting: () => false, closed: () => false, log: text => logs.push(text) };
    ${source}
    const a = { reloads: 0, reload() { this.reloads++; }, isDestroyed: () => false, isCrashed: () => true };
    const b = { ...a };
    function incident(target, at) {
      now = at;
      const before = target.reloads;
      reloadCrashedPage(target, 42);
      if (timers.length !== 1 || timers[0].delay !== 42) throw new Error('unexpected timer');
      timers.shift().run();
      reloadPending.delete(target);
      return [target.reloads - before, rendererReloadTimes.get(target).slice()];
    }
    function seededIncident(history, at) {
      rendererReloadTimes.set(a, history.slice());
      return incident(a, at);
    }
    return { a, b, incident, seededIncident };
  })`))()();
}

const admission = source => {
  const { a, b, incident } = makeDriver(source);
  return [incident(a, 0), incident(a, 2), incident(a, 4),
    incident(a, 60_000), incident(b, 60_000), incident(a, 60_001)];
};
const admissions = [[1, [0]], [1, [0, 2]], [1, [0, 2, 4]],
  [0, [0, 2, 4]], [1, [60_000]], [1, [2, 4, 60_001]]];
assert.deepEqual(admission(declaration), admissions);
assert.notDeepEqual(admission(declaration.replace('> 60000', '>= 60000')), admissions);
assert.notDeepEqual(admission(declaration.replace('reloadTimes.length >= 3', 'reloadTimes.length >= 2')), admissions);
const rollback = [20, -60_001, -70_000];
assert.deepEqual(makeDriver(declaration).seededIncident(rollback, 0), [0, rollback]);
const filterAll = declaration.replace(prefix,
  'for (let i = reloadTimes.length - 1; i >= 0; i--) if (now - reloadTimes[i] > 60000) reloadTimes.splice(i, 1);');
assert.notDeepEqual(makeDriver(filterAll).seededIncident(rollback, 0), [0, rollback]);
console.error('Callback admissions, independent targets and rollback pass; 3/3 mutants killed');

const fixed = [
  [0, []], [0, [1]], [0, [-60_000]], [0, [-60_001]],
  [0, [-60_001, -60_000, -60_002]], [0, rollback],
  [0, [-70_000, -80_000, -60_001]], [100, [-70_000, 200]],
  [1e15, [-1e15, 1e15]], [-1e15, [1e15, -1e15]],
];
let state = 0x9adea209;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
const evaluate = (now, history) => {
  const result = runShift(history, now);
  console.log([now, ...history].join(' ') + '\t' + result.join(' '));
};
for (const [now, history] of fixed) evaluate(now, history);
for (let n = 0; n < 20_000; n++) {
  const now = (next() % 2_000_000_001 - 1_000_000_000) * 100_000;
  const length = next() % 4;
  const history = Array.from({ length }, () => now - 60_000 + next() % 9 - 4);
  evaluate(now, history);
}
console.error('Seed 0x9adea209: 10 fixed + 20,000 seeded prefix/retained cases');

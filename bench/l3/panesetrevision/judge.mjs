import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { isDeepStrictEqual } from 'node:util';

const [path, count] = process.argv.slice(2);
const source = readFileSync(path, 'utf8');
const require = createRequire(import.meta.url);
const ts = require(process.env.GROK_TS_TRANSPILER || 'typescript');
const start = source.indexOf('export function createPaneSetRequests(');
const end = source.indexOf('export type PaneSetRequests', start);
assert(start >= 0 && end > start);
const assignment = source.slice(start, end).match(/^    revision = (.*);$/m)?.[1];
assert(assignment);
// These declarations are parsed from the pinned source. The adapter fixtures
// only reorder existing rows, so pruning, identity and record limits are unused.
const declarations = [
  source.slice(source.indexOf('function readRow('), start),
  source.slice(start, end).replace('export function', 'function'),
].join('\n');

function verifyAdapter(code) {
  const js = ts.transpileModule(code + '\nreturn createPaneSetRequests;', {
    compilerOptions: { target: ts.ScriptTarget.ES2022 },
  }).outputText;
  const unexpected = () => { throw new Error('unexpected dependency call'); };
  const create = Function('isDeepStrictEqual', 'pruneLayout', 'setIdentity', js)(
    isDeepStrictEqual, unexpected, unexpected);
  const rows = ['a', 'b'].map((id, position) => ({
    id, position, record: JSON.stringify({ id, layout: {} }),
  }));
  const reads = [-10, 25, -10, -12, -12, 3, 80, 80, 80, -5, 1000];
  const effects = [];
  let rejectWrite = false;
  let manager;
  manager = create({
    rows: () => rows.slice().sort((a, b) => a.position - b.position),
    now: () => {
      assert(reads.length > 0);
      const time = reads.shift();
      effects.push(['clock', time]);
      return time;
    },
    write: change => {
      effects.push(['write', change, manager.read().revision]);
      if (rejectWrite) throw new Error('transaction rejected');
      for (const update of change.put) {
        const row = rows.find(({ id }) => id === update.id);
        row.position = update.position;
      }
    },
    changed: () => effects.push(['notify', manager.read().revision]),
    deleted: unexpected,
  });
  assert.deepEqual(effects.splice(0), [['clock', -10]]);
  assert.equal(manager.read().revision, -10);
  assert.equal(manager.save([], [], ['a', 'b'], -10).revision, -10);
  assert.deepEqual(manager.save([], [], ['b', 'a'], -11), { ...manager.read(), conflict: true });
  assert.deepEqual(effects.splice(0), []);

  function successfulWrite(order, prior, writeTime, sample, revision) {
    const saved = manager.save([], [], order, prior);
    assert.equal(saved.revision, revision);
    assert.deepEqual(saved.sets.map(({ id }) => id), order);
    assert.deepEqual(effects.splice(0), [
      ['clock', writeTime],
      ['write', { put: order.map((id, position) => ({ id, position })), remove: [], now: writeTime }, prior],
      ['clock', sample],
      ['notify', revision],
    ]);
  }
  successfulWrite(['b', 'a'], -10, 25, -10, -9);
  successfulWrite(['a', 'b'], -9, -12, -12, -8);
  successfulWrite(['b', 'a'], -8, 3, 80, 80);
  successfulWrite(['a', 'b'], 80, 80, 80, 81);

  rejectWrite = true;
  assert.throws(() => manager.save([], [], ['b', 'a'], 81), /transaction rejected/);
  assert.deepEqual(effects, [
    ['clock', -5],
    ['write', { put: [{ id: 'b', position: 0 }, { id: 'a', position: 1 }], remove: [], now: -5 }, 81],
  ]);
  assert.deepEqual(reads, [1000]);
  assert.equal(manager.read().revision, 81);
  assert.deepEqual(manager.read().sets.map(({ id }) => id), ['a', 'b']);
}
verifyAdapter(declarations);
for (const [name, replacement] of [
  ['write timestamp', assignment.replace('deps.now()', 'writeTime')],
  ['missing increment', assignment.replace('revision + 1', 'revision')],
  ['minimum instead of maximum', assignment.replace('Math.max', 'Math.min')],
]) {
  assert.notEqual(replacement, assignment);
  let mutant = declarations.replace(assignment, replacement);
  if (name === 'write timestamp') {
    const write = 'deps.write({ ...change, now: deps.now() });';
    assert(mutant.includes(write));
    mutant = mutant.replace(write, 'const writeTime = deps.now(); deps.write({ ...change, now: writeTime });');
  }
  assert.throws(() => verifyAdapter(mutant), { code: 'ERR_ASSERTION' }, name);
  console.error('adapter mutant killed:', name);
}

const evaluate = Function('revision', 'deps', 'return ' + assignment);
const min = Number.MIN_SAFE_INTEGER;
const max = Number.MAX_SAFE_INTEGER;
const fixed = [
  [0, 0], [0, 1], [0, 2], [0, -1], [100, 99], [100, 100], [100, 101], [100, 102],
  [-100, -101], [-100, -100], [-100, -99], [-100, -98], [-1, -1],
  [min, min], [min, max], [min + 1, min], [max - 2, max - 2], [max - 2, max - 1],
  [max - 2, max], [max - 1, max - 1], [max - 1, max], [max - 1, min],
];
function emit(prior, sample) {
  assert(Number.isSafeInteger(prior) && prior < max);
  assert(Number.isSafeInteger(sample));
  const result = evaluate(prior, { now: () => sample });
  assert(Number.isSafeInteger(result) && result > prior);
  console.log(prior, sample, result);
  return result;
}
for (const [prior, sample] of fixed) emit(prior, sample);
let state = 0xa1bd0322;
function random() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
function epoch() {
  const sign = random() % 2 === 0 ? 1 : -1;
  return sign * ((random() & 0x1fffff) * 2 ** 32 + random());
}
let prior = 0;
for (let i = 0; i < Number(count); i++) {
  if (i % 16 === 0 || prior === max) prior = Math.min(max - 1, epoch());
  const samples = [prior, prior + 1, Math.max(min, prior - 1), epoch()];
  prior = emit(prior, samples[i % samples.length]);
}
console.error('pane-set adapter passed; seed=0xa1bd0322 fixed=' + fixed.length + ' generated=' + count);

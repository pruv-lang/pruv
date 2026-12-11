import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { join } from 'node:path';

const commit = '3ecb85021f435c41d8a8c5bc25848120702037f6';
const sourcePath = 'src/web/app.ts';
const sourceHash = '47080a0e4f7fb6e43b70fa885c2652e7af41426690c81c6b6b80ff0314b55981';
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

const [mode, dir, seedArg = '0x41494a01', countArg = '20000'] = process.argv.slice(2);
assert.ok(mode === '--lair' || mode === '--lair-copy');
const bytes = mode === '--lair-copy'
  ? readFileSync(join(dir, sourcePath))
  : execFileSync('git', ['-C', dir, 'show', `${commit}:${sourcePath}`]);
assert.equal(sha256(bytes), sourceHash, 'whole-file oracle pin');
const lines = bytes.toString('utf8').split('\n');
const timer = lines[330].match(/^\s*setTimeout\(\(\) => void tick\(\), (.+)\);$/);
assert.ok(timer, 'line 331 schedules the next tick');
const delay = (expression) => new Function('failures', `return (${expression});`);
const oracle = delay(timer[1]);

// The seven fixed inputs also give an independent expected-value check.
const fixed = [
  [0, 4000], [1, 8000], [2, 16000], [3, 30000], [4, 30000],
  [2 ** 32, 30000], [Number.MAX_SAFE_INTEGER, 30000],
];
for (const [failures, ms] of fixed) assert.equal(oracle(failures), ms);

const mutants = [
  ['exponent-off-by-one', 'Math.min(failures, 2)', 3, 16000],
  ['missing-final-cap', '4_000 * 2 ** Math.min(failures, 3)', 3, 32000],
  ['premature-saturation', 'failures >= 2 ? 30_000 : 4_000 * 2 ** failures', 2, 30000],
];
for (const [name, expression, witness, wrong] of mutants) {
  const mutate = name === 'exponent-off-by-one' ? timer[1].replace('Math.min(failures, 3)', expression) : expression;
  assert.equal(delay(mutate)(witness), wrong);
  assert.notEqual(wrong, oracle(witness));
}
assert.equal(delay(timer[1].replace('Math.min(failures, 3)', 'failures'))(Number.MAX_SAFE_INTEGER), 30000);

// Run the pinned caller itself. Strip only its two TypeScript type annotations.
const caller = lines.slice(321, 334).join('\n')
  .replace('startHostProbe(): void', 'startHostProbe()')
  .replace('async (): Promise<void>', 'async ()');
const runProbe = new Function('document', 'webFetch', 'setTimeout', `${caller}\nstartHostProbe();`);
let active = false;
let event = '';
let requests = 0;
const queue = [];
const document = {
  hidden: false,
  body: { classList: { contains: (name) => {
    assert.equal(name, 'lair-web-work-active');
    return active;
  } } },
};
const webFetch = (path) => {
  assert.equal(path, '/lair/web/session');
  assert.ok(event === 'F' || event === 'S', 'only visible inactive ticks dispatch a request');
  requests++;
  return event === 'F' ? Promise.reject(new Error('synthetic failure')) : Promise.resolve();
};
// The oracle callback discards tick's promise. Flush its single await before reading the queued timer.
const schedule = (callback, ms) => queue.push({ callback, ms });
runProbe(document, webFetch, schedule);
assert.deepEqual(queue.map(({ ms }) => ms), [4000]);
const events = 'FHFFHFSHFSFA';
const delays = [8000, 8000, 16000, 30000, 30000, 30000, 4000, 4000, 8000, 4000, 8000, null];
const trace = [];
for (const [index, next] of [...events].entries()) {
  event = next;
  document.hidden = event === 'H';
  active = event === 'A';
  assert.equal(queue.length, 1);
  const before = requests;
  queue.shift().callback();
  await Promise.resolve();
  assert.equal(queue.length, active ? 0 : 1);
  const ms = queue[0]?.ms ?? null;
  assert.equal(ms, delays[index]);
  trace.push([requests - before, ms]);
}

const seed = Number(seedArg);
const count = Number(countArg);
assert.ok(Number.isInteger(seed) && seed > 0 && seed <= 0xffffffff);
assert.ok(Number.isSafeInteger(count) && count >= 20000);
let state = seed;
function word() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}

// Alternate small, medium-width and full JS safe integer inputs.
const rows = fixed.map(([failures]) => failures);
for (let i = 0; i < count; i++) {
  const low = word();
  const high = word() & 0x1fffff;
  rows.push(i % 3 === 0 ? low % 8 : i % 3 === 1 ? low : high * 2 ** 32 + low);
}
const corpus = { rows: rows.map((failures) => [failures, oracle(failures)]), initial: 4000, events, trace };
const payload = JSON.stringify(corpus);
console.error(`oracle ${sourceHash}; corpus ${sha256(payload)}; seed ${seedArg}; ${fixed.length} fixed + ${count} seeded; ${trace.length} caller ticks; 3/3 output mutants killed`);
console.log(payload);

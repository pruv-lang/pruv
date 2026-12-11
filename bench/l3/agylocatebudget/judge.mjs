import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const [dir, mode, replayFile] = process.argv.slice(2);
const read = file => readFileSync(join(dir, 'src/backend', file), 'utf8');
const worker = read('agy-worker.ts');
const locator = read('engine-locate.ts');
const contract = read('engine-contract.ts');

function declaration(source, pattern) {
  const match = source.match(pattern);
  assert.ok(match, String(pattern));
  return match[1];
}

const cap = declaration(locator, /^export const (LOCATE_RUN_BUDGET_MS = 5_000;)/m);
const model = declaration(worker, /^(const MODEL = .+;)$/m);
const checkFullOnly = declaration(worker, /^(const CHECK_FULL_ONLY = .+;)$/m);
const abort = declaration(worker, /^(function abortError\(\): Error \{.*\})$/m)
  .replace('(): Error', '()');
const timeout = declaration(contract, /^export (class WorkerTimeoutError extends WireError \{[\s\S]*?^\})/m)
  .replace('minutes: number', 'minutes');
const span = worker.split('\n').slice(63, 76).join('\n').replace(
  /^export async function runAgyWorker\(input: WorkerInput, dataDir: string\): Promise<WorkerResult> \{/,
  'return async function runAgyWorker(input, dataDir) {',
);
assert.ok(span.startsWith('return async function'));
assert.ok(span.endsWith('const prepared = await prepareAgyHome(dataDir, input.account);'));
const expression = declaration(span, /^  const budget = (.+);$/m);
const pure = new Function('input', 'startedAt', 'Date', `const ${cap} return ${expression};`);

function prefix(expr = expression, condition = 'budget <= 0') {
  const source = span.replace(expression, expr).replace('budget <= 0', condition);
  return new Function('Date', 'WireError', 'wire', 'findAgyBinaryForRun', 'prepareAgyHome', 'candidate',
    `const ${cap}\n${model}\n${checkFullOnly}\n${abort}\n${timeout}\n${source}\n}`);
}

class WireError extends Error {
  constructor(details, message) {
    super(message);
    this.details = details;
  }
}
const wire = (key, params) => ({ key, params });
const finderExit = Symbol('stop at the first discovery call');

async function observe(factory, fixture, candidate) {
  const { timeout, start, now, cancelled } = fixture;
  const signal = new AbortController().signal;
  const input = {
    signal: cancelled ? AbortSignal.abort() : signal,
    timeoutMs: timeout,
    model: 'gemini-3-pro',
    mode: 'research',
  };
  const clock = [start, now];
  let reads = 0;
  let findCalls = 0;
  let budget;
  const date = { now() {
    assert.ok(reads < clock.length, 'unexpected clock read');
    return clock[reads++];
  } };
  const finder = async (actualSignal, onAbort, value) => {
    assert.equal(actualSignal, input.signal);
    assert.equal(typeof onAbort, 'function');
    findCalls++;
    budget = value;
    throw finderExit;
  };
  const noPrepare = () => { throw new Error('fixture crossed the discovery boundary'); };
  const run = factory(date, WireError, wire, finder, noPrepare, candidate);
  try {
    await run(input, 'synthetic');
    throw new Error('missing prefix outcome');
  } catch (error) {
    if (error === finderExit) return { kind: 'find', budget, reads, findCalls };
    if (error.name === 'WorkerTimeoutError') {
      return { kind: 'timeout', key: error.details.key, minutes: error.details.params.minutes, reads, findCalls };
    }
    if (error.name === 'AbortError') return { kind: 'abort', key: error.details.key, reads, findCalls };
    throw error;
  }
}

const fixed = [-1, 0, 1, 4999, 5000, 5001].map(remainder => [60000, 200, 60200 - remainder]);
const limit = 1000000000000000;
fixed.push(
  [120000, 7, 1000000],    // overspent
  [7, -4, -4],            // identical samples
  [0, 20, 18],            // rollback allows discovery even with zero initial timeout
  [limit, limit, -limit], // large rollback and cap
  [limit, -limit, limit], // large negative remainder
  [limit, 0, limit - 1],  // exact large timeout with one millisecond left
  [1, 0, 0, true],       // cancellation suppresses the second sample
);
let seed = 0xa72d4253;
const next = () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0);
const exact = modulus => Number(((BigInt(next()) << 32n) | BigInt(next())) % BigInt(modulus));
const random = Array.from({ length: 20000 }, (_, index) => {
  if (index % 2) return [exact(limit + 1), exact(2 * limit + 1) - limit, exact(2 * limit + 1) - limit];
  const timeout = exact(1000000);
  const start = exact(2 * (limit - 2000000) + 1) - (limit - 2000000);
  return [timeout, start, start + timeout + exact(15001) - 7500];
});
const fixtures = [...fixed, ...random].map(([timeout, start, now, cancelled = false]) =>
  ({ timeout, start, now, cancelled }));
const original = prefix();
const calculate = ({ timeout, start, now }, entry = pure) => entry({ timeoutMs: timeout }, start, { now: () => now });
const answers = fixtures.map(fixture => calculate(fixture));

function expectedOutcome(fixture, value) {
  if (fixture.cancelled) {
    return { kind: 'abort', key: 'wireExtra.agy.workerStopped', reads: 1, findCalls: 0 };
  }
  if (value <= 0) {
    return { kind: 'timeout', key: 'wireEngine.worker.timeout',
      minutes: Math.round(fixture.timeout / 60000), reads: 2, findCalls: 0 };
  }
  return { kind: 'find', budget: value, reads: 2, findCalls: 1 };
}

const outcomes = [];
for (const [index, fixture] of fixtures.entries()) {
  const outcome = await observe(original, fixture);
  assert.deepEqual(outcome, expectedOutcome(fixture, answers[index]), `original fixture ${index}`);
  outcomes.push(outcome);
}

if (mode === 'cases') {
  assert.deepEqual(answers.slice(0, 6), [-1, 0, 1, 4999, 5000, 5000]);
  const floor = new Function('input', 'startedAt', 'Date', `const ${cap} return Math.max(0, ${expression});`);
  assert.notEqual(calculate(fixtures[0], floor), answers[0], 'negative floor must change pure result');
  assert.notDeepEqual(await observe(prefix(expression, 'budget < 0'), fixtures[1]), outcomes[1],
    'rejecting only negatives must call finder for zero');
  const capFirst = 'Math.min(LOCATE_RUN_BUDGET_MS, input.timeoutMs) - (Date.now() - startedAt)';
  assert.notDeepEqual(await observe(prefix(capFirst), fixtures[2]), outcomes[2],
    'capping timeout before subtracting elapsed must lose the positive budget');
  const rows = fixtures.map(({ timeout, start, now }, index) => [`${timeout} ${start} ${now}`, answers[index]]);
  console.log(JSON.stringify({ rows, fixed: fixed.length, random: random.length,
    mutants: ['floor negative', 'reject only negative', 'cap before elapsed'] }));
} else if (mode === 'replay') {
  const actual = readFileSync(replayFile, 'utf8').trimEnd().split('\n');
  assert.deepEqual(actual, answers.map(String), 'complete pure results');
  const substituted = prefix('candidate(input.timeoutMs, startedAt, Date.now())');
  for (const [index, fixture] of fixtures.entries()) {
    let calls = 0;
    const candidate = (timeout, start, now) => {
      calls++;
      assert.deepEqual([timeout, start, now], [fixture.timeout, fixture.start, fixture.now]);
      return Number(actual[index]);
    };
    assert.deepEqual(await observe(substituted, fixture, candidate), outcomes[index], `fixture ${index}`);
    assert.equal(calls, fixture.cancelled ? 0 : 1);
  }
  console.log(`${outcomes.length} full worker-prefix outcomes`);
} else {
  throw new Error('expected cases or replay');
}

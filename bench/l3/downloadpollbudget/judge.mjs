import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const lines = readFileSync(process.argv[2], 'utf8').split('\n');
const cap = lines[14].replace(/^export /, '');
const declaration = lines.slice(52, 104).join('\n').replace(/^export /, '');
const deadlineLine = lines[60].trim();
const timerLine = lines[62].trim();
assert.match(cap, /^const DOWNLOAD_RESULT_WAIT_MS/);
assert.match(deadlineLine, /^const waitUntil/);
assert.match(timerLine, /^await new Promise/);

const scalarDeadline = new Function('Date', 'ctx', 'limit', `
  ${cap}
  ${deadlineLine}
  return waitUntil;
`);
const scalarDelay = new Function('return ' + stripTypeScriptTypes(`(async function (Date, waitUntil, pollMs) {
    let captured;
    const setTimeout = (done, delay) => { captured = delay; done(); };
    ${timerLine}
    return captured;
  })
`))();

function bindAnnotate(source) {
  return new Function('return ' + stripTypeScriptTypes(`(function (Date, setTimeout) {
    type AnnotateTab = any;
    type AnnotateDeps<T, N> = any;
    type BrowserResult = any;
    ${cap}
    const RT = { downloadStarted: 'started', downloadsBlocked: 'blocked' };
    const engineText = key => name => '|' + key + ':' + name;
    const redactAgentText = text => text;
    const READ_OUTPUT_BYTES = 8192;
    ${source}
    return annotateResult;
  })`))();
}

const unreachable = () => { throw new Error('fixture unexpectedly used a shown tab'); };

async function drive(bind, fixture) {
  const clocks = fixture.clocks.slice();
  const running = (fixture.running ?? [true, false, false]).slice();
  const aborted = (fixture.aborted ?? [false]).slice();
  const waits = [];
  function next(script) {
    assert.ok(script.length, 'unexpected observation');
    return script.shift();
  }
  const annotate = bind({ now: () => next(clocks) }, (done, delay) => {
    waits.push(delay);
    queueMicrotask(done);
  });
  const { armedAt = 0, limit = 10, pollMs = 4, ids = ['id'], events = [] } = fixture;
  const result = await annotate({
    ctx: {
      armedAt,
      language: 'en',
      controller: { signal: { get aborted() { return next(aborted); } } },
      run: { started: ['file'], startedIds: ids },
    },
    call: { action: { op: 'downloads' }, sessionId: 'synthetic', projectKey: '', language: 'en' },
    limit, pollMs,
    anyRunning: ids => {
      assert.deepEqual(ids, ['id']);
      return next(running);
    },
    drainEvents: () => events.slice(),
    text8k: text => text,
    tabOf: unreachable,
    allTabs: unreachable,
    remoteShown: unreachable,
    isVisible: unreachable,
    viewportNotice: unreachable,
    shownText: unreachable,
    evalIso: unreachable,
  }, { outcome: 'done', text: 'body' });
  return { waits, result, readsLeft: [clocks.length, running.length, aborted.length] };
}

const fixtures = [
  { name: 'no IDs', clocks: [0], running: [], aborted: [], ids: [], waits: [], notice: true },
  { name: 'cancelled', clocks: [0], running: [true, true], aborted: [true], waits: [], notice: true },
  { name: 'exact expiry', clocks: [0, 10], running: [true, true], waits: [], notice: true },
  { name: 'remainder one', clocks: [0, 8, 9], waits: [1] },
  { name: 'remainder equals poll', clocks: [0, 5, 6], waits: [4] },
  { name: 'remainder exceeds poll', clocks: [0, 4, 5], waits: [4] },
  { name: 'one second deadline', clocks: [0, 998, 999], limit: 5000, waits: [1] },
  { name: 'late timer sample', clocks: [0, 8, 20], waits: [1] },
  { name: 'wall clock rollback', clocks: [0, 9, -5], waits: [4] },
  { name: 'completion after two polls', clocks: [0, 1, 2, 7, 8], waits: [4, 2],
    running: [true, true, false, false], aborted: [false, false], events: ['complete'] },
  { name: 'cancelled after a poll', clocks: [0, 1, 2], waits: [4],
    running: [true, true, true], aborted: [false, true], notice: true },
];

const original = bindAnnotate(declaration);
for (const fixture of fixtures) {
  const expected = { outcome: 'done', text: 'body' + (fixture.notice ? '|started:file' : '') };
  if (fixture.events) {
    expected.text += '\n' + fixture.events.join('\n');
    expected.events = fixture.events;
  }
  assert.deepEqual(await drive(original, fixture),
    { waits: fixture.waits, result: expected, readsLeft: [0, 0, 0] }, fixture.name);
}

const mutants = [
  ['deadline max', declaration.replace('Math.min(Date.now()', 'Math.max(Date.now()'), 3],
  ['reused guard sample', declaration.replace(deadlineLine, 'let guard; ' + deadlineLine)
    .replace('Date.now() < waitUntil', '(guard = Date.now()) < waitUntil')
    .replace('waitUntil - Date.now()', 'waitUntil - guard'), 3],
  ['dropped floor', declaration.replace('Math.max(1, Math.min(pollMs, waitUntil - Date.now()))',
    'Math.min(pollMs, waitUntil - Date.now())'), 7],
];
for (const [name, mutant, index] of mutants) {
  const fixture = fixtures[index];
  assert.notDeepEqual((await drive(bindAnnotate(mutant), fixture)).waits, fixture.waits, name);
}
console.error('11 complete annotation fixtures agree; 3/3 mutants killed');

let state = 0x9adea20a;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}

const maxClock = 1e15;
const maxBudget = 1e12;
const clock = () => (next() % 2_000_000_001 - 1_000_000_000) * 1_000_000;
const sample = now => ({ now: () => now });

function deadline(initial, armed, limit) {
  const expected = scalarDeadline(sample(initial), { armedAt: armed }, limit);
  console.log(`deadline ${initial} ${armed} ${limit}\tdeadline ${expected}`);
}
async function delay(poll, end, timer) {
  const expected = await scalarDelay(sample(timer), end, poll);
  console.log(`delay ${poll} ${end} ${timer}\tdelay ${expected}`);
}

for (const test of [
  [0, 0, 0], [0, 0, 999], [0, 0, 1000], [0, 0, 1001],
  [maxClock, maxClock, maxBudget], [-maxClock, -maxClock, maxBudget],
  [maxClock, -maxClock, maxBudget], [-maxClock, maxClock, 0],
]) deadline(...test);
for (const test of [
  [4, 10, 11], [4, 10, 10], [4, 10, 9], [4, 10, 6], [4, 10, 5],
  [maxBudget, maxClock + 1000, -maxClock], [maxBudget, -maxClock, maxClock], [1, 0, -1],
]) await delay(...test);

for (let n = 0; n < 20_000; n++) {
  const initial = clock();
  const limit = n % 3 === 0 ? maxBudget : next() % 3000;
  const armed = n % 2 === 0 ? clock() : Math.max(-maxClock, Math.min(maxClock, initial - limit + 998 + next() % 5));
  deadline(initial, armed, limit);

  const poll = n % 5 === 0 ? maxBudget : 1 + next() % 200;
  const end = clock();
  const timer = n % 7 === 0 ? clock()
    : Math.max(-maxClock, Math.min(maxClock, end - poll + next() % (2 * poll + 1)));
  await delay(poll, end, timer);
}
console.error('Seed 0x9adea20a: 8 fixed + 20,000 seeded cases per scalar entry');

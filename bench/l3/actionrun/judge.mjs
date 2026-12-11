// Run the hash-checked Lair fc7754176 runner (src/backend/automation/action-runner.ts) with deterministic dependencies.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const COMMIT = 'fc7754176';
const SOURCE = 'src/backend/automation/action-runner.ts';

const flags = new Map();
for (let i = 2; i < process.argv.length; i += 2) {
  const flag = process.argv[i];
  assert(['--lair-copy', '--lair-ts', '--prepare', '--seed', '--random'].includes(flag));
  assert(process.argv[i + 1] !== undefined, `missing value for ${flag}`);
  flags.set(flag, process.argv[i + 1]);
}

const sections = [
  [16, 25, 'd40bbbe64b5ed3c59bf3987050c51c5a511f5245eace022846886ed6ff0345ad'],
  [26, 42, '6d250e86d89aa4677e52fe8c469d2a14bc0e2e91c55265cea3f689c010c79f00'],
  [43, 89, '54d849b57c96e09e58c91b5abf41bb413575375162cf7b75d7001293f47ea848'],
  [90, 137, '063ee4c345a53b0bec20f9ab34a5fcf2e2fa5fbf97fe0c0815d0a1f7e14c5425'],
  [138, 162, '75dbd40647497434c4ac9086b262de9c2591a9efae4dcd839d9163b55845b4e6'],
  [165, 171, '1ea132bfa1fa99c41690d3d203843fe30022d762b5fd971df54f7b65877266f7'],
  [177, 212, '720677b3ef551c4802b6b3f961d68bfba74b903b42e86132cfd4d20c9968a3f1'],
  [215, 225, '04b5d54f1e986facefc1b4db05f3cfb190da8feebc482fe1ead888db68d13847'],
  [228, 287, 'f592db6a5514ceed2f4cc7044522f2663ac41989de4c54b7bc121686eede7498'],
  [289, 348, '4acd5747b2dc11fa615d7f9de1e9e93c7ea351a6cfed7a18d2470f6949c05e05'],
  [350, 363, 'd1ca0d594706f74323ce31d2d7d529a5bc3380f9545e1f9aafee70fff4a6a4ca'],
  [366, 370, '9c9953d7fff411a26aaeb414d6d0f3bf9eb85c3bb19c3f51a537d96adf8d63a6'],
  [373, 384, '7d6b9b1967c3a6d1e5bce6cc927cd5ac89600e1f4e579a86c756d1692ae5cf26'],
  [16, 599, '50828394b2e226e728141a29ac7f11ea35a83cab70119b5d4cb08b82e47d6ac5'],
];

function checkedBody(lines, path) {
  for (const [first, last, hash] of sections) {
    const actual = createHash('sha256').update(lines.slice(first - 16, last - 15).join('\n')).digest('hex');
    assert.equal(actual, hash, `${path} lines ${first}-${last}`);
  }
  assert.equal(lines.slice(584).join('').trim(), '');
  return lines.join('\n');
}
// Expose the closure and tap the fulfilled launch outcome before filtering.
// Each checked source line is retained, including internal calls.
function editOnce(source, pattern, replacement) {
  assert.equal([...source.matchAll(new RegExp(pattern.source, pattern.flags + 'g'))].length, 1, `fixture edit: ${pattern}`);
  return source.replace(pattern, replacement);
}
const header = `import { randomUUID } from 'node:crypto';
import { basename } from 'node:path';
const TASK_ACTION_RANGES = { retryDelaySeconds: { max: 3600 } };
const TASK_TRACE_STEPS = 30;
const wire = (key, data) => ({ key: key.split('.').at(-1), data });
class WireError extends Error {}
const taskOpsExchange = { releaseNative: id => globalThis.actionrunNative(id) };
const taskFramesExchange = { release() {} };
const withinPath = (outer, inner) => inner === outer || inner.startsWith(outer + '/');
`;
function checkedSource() {
  const dir = flags.get('--lair-copy');
  let path = `${COMMIT}:${SOURCE}`;
  let text;
  if (dir) {
    const nested = join(dir, SOURCE);
    path = existsSync(nested) ? nested : join(dir, 'action-runner.ts');
    text = readFileSync(path, 'utf8');
  } else {
    const repo = process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair');
    text = execFileSync('git', ['-C', repo, 'show', path], { encoding: 'utf8', maxBuffer: 1 << 24 });
  }
  return header + checkedBody(text.split(/\r?\n/).slice(15), path);
}
if (flags.has('--prepare')) {
  writeFileSync(flags.get('--prepare'), checkedSource());
  process.exit(0);
}
const prepared = flags.get('--lair-ts');
let ts = prepared ? readFileSync(prepared, 'utf8') : checkedSource();
if (prepared) {
  assert(ts.startsWith(header), 'unexpected lair.ts fixture header');
  ts = header + checkedBody(ts.slice(header.length).split('\n'), prepared);
}
// Add a `test` member to the returned object, and report each fulfilled launch outcome.
const exposed = editOnce(ts, /^ {2}return \{\n(?= {4}engine\b)/m, found => `${found}    test: { slotOf, pump, arm, launch, settle, commit, closeUnsaved, comeBack, epochs,
      setClosed(value) { closed = value; } },\n`) + '\nexport { runTrace, RETRY_LATER_MS, TASK_TRACE_STEPS };';
const instrumented = editOnce(exposed, /\.then\(\s*outcome\s*=>\s*\{/, found => `${found}\n        deps.observeOutcome(outcome);`);
const lair = await import('data:text/javascript;base64,' +
  Buffer.from(stripTypeScriptTypes(instrumented)).toString('base64'));

const ID = 'job';
const STATES = ['pending', 'waiting', 'closed'];
const RESULTS = ['unchanged', 'done', 'judge', 'human', 'retry'];
const CAUSES = ['time', 'resume', 'boot', 'manual'];
const RUN_RESULTS = ['ok', 'fail', 'timeout', 'empty'];
// Variant names of the port's enums, in the order of the string lists above.
const STATE = ['Pending', 'Waiting', 'Closed'];
const RESULT = ['Unchanged', 'Done', 'Judge', 'Human', 'Retry'];
const CAUSE = ['Time', 'Resume', 'Boot', 'Manual'];
const RUN_RECORD = ['Ok', 'Fail', 'Timeout', 'Empty'];
const GATE = ['Stop', 'Mark', 'Go'];
const HEAD = ['NoHead', 'Interrupted', 'Hold', 'WaitDue', 'Blocked', 'Launch', 'RewriteLaunch', 'RewriteBlocked'];
const LAUNCH_HEAD = ['Aborted', 'Deliver', 'Direct'];
const LAUNCH_TAIL = ['DeliverFailed', 'Aborted', 'ClaimRun', 'Run'];
const KIND = ['Closed', 'Done', 'Judge', 'Exhausted', 'Human', 'GaveUp', 'Retry'];
const BACK = ['Pump', 'Rerun', 'RerunByPerson'];
const named = (names, index) => {
  assert(index >= 0 && index < names.length, `variant ${index} of ${names}`);
  return names[index];
};
// Rust `Debug` text of the port's records and options.
const record = (name, fields) => `${name} { ${Object.entries(fields).map(([k, v]) => `${k}: ${v}`).join(', ')} }`;
const some = value => value === undefined ? 'None' : `Some(${value})`;
const NOW = 1_800_000_000_000;
const iso = ms => new Date(ms).toISOString();
const event = (fields = {}) => ({ id: 'event', at: iso(NOW), state: 'pending', attempts: 0, ...fields });
const outcome = (fields = {}) => ({ result: 'unchanged', steps: [], ...fields });
const step = (ok = true) => ({ op: 'test', detail: 'detail', ok });
const realNow = Date.now;
const { setTimeout: realSetTimeout, clearTimeout: realClearTimeout } = globalThis;

function fixture(o = {}) {
  const calls = [];
  const log = (name, value) => calls.push({ name, value });
  const entries = name => calls.filter(call => call.name === name).map(call => call.value);
  const saw = name => entries(name).length !== 0;
  const last = name => entries(name).at(-1);
  const timers = new Set();
  Date.now = () => o.now ?? NOW;
  globalThis.setTimeout = (callback, delay) => {
    const timer = { callback, delay, unref() {} };
    timers.add(timer);
    return timer;
  };
  globalThis.clearTimeout = timer => timers.delete(timer);
  globalThis.actionrunNative = id => log('native', id);
  const settings = { command: 'test', retryDelaySeconds: 5, retryMax: 1, ...o.settings };
  const task = { id: ID, name: 'Test', cwd: '/fixture', enabled: true, ...o.task };
  const deps = {
    actions: {
      settings: () => { log('settings'); return o.noSettings ? undefined : settings; },
      openEvent: () => { log('open'); return o.head && { ...o.head }; },
      updateEvent: saved => {
        log('save', { ...saved });
        if (o.saveFails) throw new Error('fixture save failure');
      },
      closeEvents: (_id, states, note) => log('closeEvents', { states, note }),
    },
    observeOutcome: value => log('outcome', value),
    run: async input => { log('run', input); return o.run ? o.run(input) : outcome(); },
    task: () => { log('task'); return o.noTask ? undefined : task; },
    closed: o.noClosedCallback ? undefined : saved => log('closed', saved),
    judge: (_id, lines) => log('judge', lines),
    finished: () => log('finished'),
    notify: (_id, notice) => log('notify', notice),
    record: effect => log('record', effect),
    recordRun: (_id, cause, startedAt, result, trace) => log('recordRun', { cause, startedAt, result, trace }),
    calm: id => { assert.equal(id, ID); log('calm'); },
    returnTab: () => log('returnTab'),
    releaseIdle: () => log('releaseIdle'),
    closing: () => { log('closing'); return o.closing ?? false; },
    changed: () => log('changed'),
    reportError: error => log('error', error),
    deliver: o.deliver && (async (...args) => { log('deliver'); return o.deliver(...args); }),
  };
  const runner = lair.createActionRunner(deps);
  runner.useBlocked(() => { log('blocked'); return o.blocked ?? false; });
  return { ...runner.test, runner, settings, task, calls, saw, entries, last, timers };
}

async function launched(f, head, configure = () => {}) {
  const slot = f.slotOf(ID);
  f.launch(ID, head);
  const pending = slot.running?.done;
  configure(slot);
  await pending;
}

const rows = new Map();
const fixed = new Set();
let inFixed = false;
// Input words: booleans 0/1, text as hex, `{ word }` as is, `opt(x)` as `none` / `some <x>`.
const hex = value => Buffer.from(value).toString('hex') || '-';
const word = w => ({ word: w });
const opt = value => ({ option: value });
function encode(input) {
  if (input && typeof input === 'object') {
    if ('word' in input) return input.word;
    return input.option === undefined ? 'none' : `some ${encode(input.option)}`;
  }
  return typeof input === 'string' ? hex(input) : typeof input === 'boolean' ? String(Number(input)) : String(input);
}
function add(name, inputs, expected) {
  assert(typeof expected === 'boolean' || typeof expected === 'string' || Number.isSafeInteger(expected), `${name} ${inputs}: ${expected}`);
  const line = `${name}:${inputs.map(encode).join(' ')}`;
  if (rows.has(line)) assert.equal(rows.get(line).expected, String(expected), line);
  else rows.set(line, { input: line, expected: String(expected) });
  if (inFixed) fixed.add(line);
}

const B = [false, true];
const range = n => Array.from({ length: n }, (_, i) => i);
function* product(...domains) {
  if (!domains.length) { yield []; return; }
  for (const value of domains[0]) {
    for (const rest of product(...domains.slice(1))) yield [value, ...rest];
  }
}
let seed = Number(flags.get('--seed') ?? 1) >>> 0;
const random = Number(flags.get('--random') ?? 1000);
assert(Number.isSafeInteger(random) && random >= 0, 'invalid --random');
function pick(n) {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
  return Math.floor(seed / 2 ** 32 * n);
}
assert.equal(lair.RETRY_LATER_MS, 5000);
assert.equal(lair.TASK_TRACE_STEPS, 30);
add('retry_later_ms', [], lair.RETRY_LATER_MS);
add('trace_steps', [], lair.TASK_TRACE_STEPS);
{
  const f = fixture({ head: event({ nextAt: iso(NOW + 1) }), blocked: true });
  f.pump(ID, true);
  const cause = CAUSES.indexOf(f.last('save').cause);
  assert.equal(cause, 3);
  add('manual_cause', [], named(CAUSE, cause));
}
for (const [has, cause] of product(B, range(CAUSES.length))) {
  const causeValue = has ? CAUSES[cause] : undefined;
  const interrupted = fixture({ head: event({ claimed: true, cause: causeValue }) });
  interrupted.pump(ID);
  const launchedRun = fixture();
  await launched(launchedRun, event({ cause: causeValue }));
  for (const f of [interrupted, launchedRun]) {
    add('run_cause', [opt(has ? word(CAUSE[cause]) : undefined)], named(CAUSE, CAUSES.indexOf(f.last('recordRun').cause)));
  }
}

// Lair keeps a note whole: it reaches the saved event and the run trace unchanged (no row; the port has no cut).
function noteWhole(text) {
  const f = fixture();
  f.settle(ID, event(), f.settings, f.task, outcome({ result: 'judge', note: text }));
  assert.equal(f.last('save').note ?? '', text);
  assert.equal(JSON.parse(lair.runTrace(outcome({ result: 'judge', note: text }))).note ?? '', text);
}

for (const args of product(B, B, B)) {
  const [closed, closing, running] = args;
  const f = fixture({ closing });
  f.setClosed(closed);
  const slot = f.slotOf(ID);
  if (running) slot.running = {};
  f.pump(ID);
  add('pump_gate', args, named(GATE, slot.woken !== undefined ? 1 : f.saw('settings') ? 2 : 0));
}
for (const args of product(B, B)) {
  const [first, second] = args;
  const f = fixture({ saveFails: !first });
  const slot = f.slotOf(ID);
  slot.unsaved = { event: event(), finish: false };
  if (second) slot.waiting = 'event';
  f.pump(ID);
  add('pump_hold', args, !f.saw('settings'));

  const ready = fixture({ noSettings: !first, noTask: !second });
  ready.pump(ID);
  add('pump_ready', args, ready.saw('open'));
  const launch = fixture({ noSettings: !first, noTask: !second });
  await launched(launch, event());
  add('launch_ready', args, launch.saw('run'));
}

async function pumpHead(args) {
  const [has, claimed, state, manual, hasNext, at, now, blocked] = args;
  const f = fixture({ now, blocked, head: has ? event({
    claimed, state: STATES[state], ...(hasNext ? { nextAt: iso(at) } : {}),
  }) : undefined });
  const slot = f.slotOf(ID);
  const oldTimer = setTimeout(() => {}, 123);
  slot.timer = oldTimer;
  f.pump(ID, manual);
  const saves = f.entries('save');
  const rewrite = saves.some(saved => saved.cause === 'manual' && !('nextAt' in saved));
  let verdict;
  if (f.last('recordRun')?.result === 'fail') {
    assert.equal(saves[0].state, 'closed');
    assert.equal(saves[0].note, 'interrupted');
    verdict = 1;
  } else if (slot.waiting !== undefined) {
    assert(!f.timers.has(oldTimer));
    verdict = 2;
  } else if (slot.running) {
    const done = slot.running.done;
    await done;
    assert(f.saw('run'));
    verdict = rewrite ? 6 : 5;
  } else if (slot.timer) {
    assert(!f.timers.has(oldTimer));
    verdict = f.saw('blocked') ? (rewrite ? 7 : 4) : 3;
  } else {
    assert(!f.timers.has(oldTimer));
    verdict = 0;
  }
  add('pump_head', [opt(has ? word(STATE[state]) : undefined), claimed, manual, opt(hasNext ? at : undefined), now, blocked],
    named(HEAD, verdict));
}
for (const [has, claimed, state, manual, next, delta, blocked] of
  product(B, B, range(3), B, B, [-1, 0, 1], B)) {
  await pumpHead([has, claimed, state, manual, next, NOW + delta, NOW, blocked]);
}

function armRow(args) {
  const [closed, at, now] = args;
  const f = fixture({ now });
  f.setClosed(closed);
  const slot = f.slotOf(ID);
  const oldTimer = setTimeout(() => {}, 123);
  slot.timer = oldTimer;
  f.arm(ID, at);
  assert(!f.timers.has(oldTimer));
  add('arm_plan', args, some(slot.timer?.delay));
}
for (const args of product(B, [0, NOW - 1, NOW, NOW + 1, 1e15], [0, NOW, 1e15])) armRow(args);

for (const args of product(B, B, B, B)) {
  const [aborted, closing, session, deliver] = args;
  const f = fixture({ closing, settings: { deliver: { sessionId: session ? 'session' : '' } },
    deliver: deliver ? () => true : undefined });
  await launched(f, event(), slot => { if (aborted) slot.running.controller.abort(); });
  add('launch_head', args, named(LAUNCH_HEAD, f.saw('deliver') ? 1 : f.saw('run') ? 2 : 0));
}
for (const args of product(B, B, B, B)) {
  const [delivered, aborted, closing, scheduled] = args;
  const options = { settings: { deliver: { sessionId: 'session' } }, deliver() {
    if (aborted) f.slotOf(ID).running.controller.abort();
    options.closing = closing;
    return delivered;
  } };
  const f = fixture(options);
  await launched(f, event({ scheduled }));
  assert(f.saw('deliver'));
  const value = f.last('outcome');
  let verdict;
  if (f.saw('run')) {
    const claimedAt = f.calls.findIndex(call => call.name === 'save' && call.value.claimed);
    const runAt = f.calls.findIndex(call => call.name === 'run');
    assert(claimedAt < runAt);
    verdict = claimedAt >= 0 ? 2 : 3;
  } else {
    assert.equal(value.result, 'retry');
    assert(value.aborted || value.note === 'deliver-failed');
    verdict = value.note === 'deliver-failed' ? 0 : 1;
  }
  add('launch_tail', args, named(LAUNCH_TAIL, verdict));
}

async function completionRows(has, closed, genNow, genStart, aborted) {
  const options = { run() {
    f.setClosed(closed);
    f.slotOf(ID).gen = genNow;
    return has ? outcome({ aborted }) : undefined;
  } };
  const f = fixture(options);
  f.slotOf(ID).gen = genStart;
  await launched(f, event());
  add('launch_keep', [opt(has ? aborted : undefined), closed, genNow, genStart], f.saw('recordRun'));
}
for (const args of product(B, B, [0, 1], [0, 1], B)) await completionRows(...args);

async function runResultRow(timedOut, res) {
  const f = fixture({ run: () => outcome({ timedOut, result: RESULTS[res] }) });
  await launched(f, event());
  add('run_result', [timedOut, word(RESULT[res])], named(RUN_RECORD, RUN_RESULTS.indexOf(f.last('recordRun').result)));
}
for (const args of product(B, range(5))) await runResultRow(...args);

async function crash(closed, genNow, genStart, attempts) {
  const f = fixture({ run() {
    f.setClosed(closed);
    f.slotOf(ID).gen = genNow;
    throw new Error('fixture run failure');
  } });
  f.slotOf(ID).gen = genStart;
  await launched(f, event({ attempts }));
  assert(f.saw('error'));
  const saved = f.last('save');
  if (saved) {
    assert.equal(saved.state, 'closed');
    assert.equal(JSON.parse(f.last('recordRun').trace).crashed, true);
  }
  return saved;
}
for (const args of product(B, [0, 1], [0, 1])) add('crash_keep', args, Boolean(await crash(...args, 0)));
for (const attempts of [0, 1, 2, 999_999_999, 1e9]) {
  add('crash_attempts', [attempts], (await crash(false, 0, 0, attempts)).attempts);
}

async function finallyRow(args) {
  const [hasWoken, woken, genNow, genStart, enabled] = args;
  const f = fixture({ task: { enabled }, run() {
    Object.assign(f.slotOf(ID), { gen: genNow, woken: hasWoken ? woken : undefined });
    f.calls.length = 0;
    return outcome({ aborted: true });
  } });
  f.slotOf(ID).gen = genStart;
  await launched(f, event());
  assert(f.saw('releaseIdle'));
  add('finally_plan', [opt(hasWoken ? woken : undefined), genNow, genStart, enabled],
    record('FinallyPlan', { pump: f.saw('closing'), release_native: f.saw('native') }));
}
for (const args of product(B, [0, 1], [0, 1], [0, 1], B)) await finallyRow(args);

function settleFixture(res, attempts, retryMax, deliverFailed) {
  const f = fixture({ settings: { retryMax } });
  f.settle(ID, event({ attempts }), f.settings, f.task,
    outcome({ result: RESULTS[res], note: deliverFailed ? 'deliver-failed' : undefined }));
  return f;
}
function settleKind(f) {
  if (f.saw('finished')) return 1;
  if (f.saw('judge')) return f.last('judge').some(line => line.key === 'judgeRetryExhausted') ? 3 : 2;
  if (f.last('save').state === 'waiting') return 4;
  if (f.last('notify')?.key === 'retryExhausted') return 5;
  if (f.last('save').nextAt) return 6;
  return 0;
}
function settleRow(args) {
  const [res, attempts, retryMax, deliverFailed] = args;
  const f = settleFixture(...args);
  const kind = settleKind(f);
  const inputs = [word(RESULT[res]), attempts, retryMax, deliverFailed];
  add('settle_kind', inputs, named(KIND, kind));
  add('settle_exhausted', inputs, kind === 3);
  add('settle_state', [word(KIND[kind])], named(STATE, STATES.indexOf(f.last('save').state)));
}
for (const args of product(range(5), range(4), range(5), B)) settleRow(args);

function retryRow(delay, attempts) {
  const f = fixture({ settings: { retryDelaySeconds: delay, retryMax: attempts } });
  f.settle(ID, event({ attempts: attempts - 1 }), f.settings, f.task, outcome({ result: 'retry' }));
  add('retry_after_ms', [delay, attempts], Date.parse(f.last('save').nextAt) - Date.now());
}
for (const args of product([1, 2, 5, 1199, 1200, 1201, 3599, 3600], [...range(12).slice(1), 1e9])) retryRow(...args);

for (const args of product(['', '/one/a.png', '/two/a.png', '한.png'], ['', '/one/a.png', '/two/a.png', '한.png'])) {
  const [firstShot, shot] = args;
  const trace = JSON.parse(lair.runTrace(outcome({ result: 'judge', evidence: { firstShot, shot } })));
  add('first_differs', args, 'firstShot' in trace);
}

function failedStepRow(recent, n, length) {
  const steps = Array.from({ length }, () => step(false));
  const f = fixture();
  f.settle(ID, event(), f.settings, f.task, outcome({
    result: 'judge', steps, recent: recent ? [{ ...step(false), n }] : [],
  }));
  add('failed_step_n', [opt(recent ? n : undefined), length], f.last('judge').find(line => line.key === 'judgeFailedStep').data.n);
}
for (const n of [0, 1, 17, 1e9]) {
  for (const length of [1, 2, 30, 31]) failedStepRow(false, n, length);
  for (const length of [0, 1, 2, 30, 31]) failedStepRow(true, n, length);
}

const judgeKeys = ['judgeTask', 'judgeRetryExhausted', 'judgeStartUrl', 'judgeReadUrl',
  'judgeReadText', 'judgeFirstShot', 'judgeShot', 'judgeFailedStep', 'judgeNote'];
const judgeFields = ['task', 'exhausted', 'start_url', 'read_url', 'read_text', 'first_shot', 'shot', 'failed_step', 'note'];
function evidence(differs, hasShot) {
  const shot = hasShot ? '/shots/current.png' : undefined;
  return { shot, firstShot: differs ? '/shots/first.png' : shot };
}
for (const args of product(...Array(8).fill(B))) {
  const [exhausted, url, read, text, firstDiff, shot, failed, note] = args;
  const f = fixture({ task: { url: url ? 'https://example.test/start' : undefined }, settings: { retryMax: 0 } });
  f.settle(ID, event(), f.settings, f.task, outcome({
    result: exhausted ? 'retry' : 'judge', steps: [step(!failed)], note: note ? 'note' : undefined,
    evidence: { ...evidence(firstDiff, shot),
      ...(read ? { read: { url: 'https://example.test/read', text: text ? 'text' : '' } } : {}) },
  }));
  const keys = f.last('judge').map(line => line.key);
  for (const key of keys) assert(judgeKeys.includes(key), key);
  add('judge_mask', args, record('JudgeLines', Object.fromEntries(judgeFields.map((field, i) => [field, keys.includes(judgeKeys[i])]))));
}

const traceKeys = ['failed', 'crashed', 'note', 'firstShot', 'shot'];
const traceFields = ['failed', 'crashed', 'note', 'first_shot', 'shot'];
for (const args of product(range(5), ...Array(5).fill(B))) {
  const [res, failed, crashed, note, firstDiff, shot] = args;
  const raw = lair.runTrace(outcome({ result: RESULTS[res], steps: [step(!failed)],
    note: note ? 'note' : undefined, evidence: evidence(firstDiff, shot) }), crashed);
  const trace = raw && JSON.parse(raw);
  add('trace_plan', [word(RESULT[res]), failed, crashed, note, firstDiff, shot], some(trace
    ? record('TracePlan', Object.fromEntries(traceFields.map((field, i) => [field, traceKeys[i] in trace]))) : undefined));
}
function traceStart(recent, length) {
  const steps = Array.from({ length }, (_, i) => ({ ...step(), detail: i }));
  const trace = JSON.parse(lair.runTrace(outcome({ result: 'judge', steps,
    recent: recent ? steps.map((s, n) => ({ ...s, n })) : undefined })));
  add('trace_start', [opt(recent ? length : undefined), length], trace.steps[0]?.detail ?? 0);
}
function traceNumber(recent, n, index) {
  const steps = Array.from({ length: index + 1 }, () => step());
  const trace = JSON.parse(lair.runTrace(outcome({ result: 'judge', steps,
    recent: recent ? [{ ...step(), n }] : undefined })));
  add('trace_n', [opt(recent ? n : undefined), index], trace.steps.at(-1).n);
}
for (const args of product(B, [0, 1, 29, 30, 31, 60, 100])) traceStart(...args);
for (const args of product(B, [0, 1, 17, 1e9], [0, 1, 29, 30, 31, 99])) traceNumber(...args);

// `result` is -1 (no result) or an index of RESULTS.
function commitRow(work, hasEvent, state, result, closedCallback, judge, closed, finish) {
  const f = fixture({ noClosedCallback: !closedCallback });
  f.setClosed(closed);
  const slot = f.slotOf(ID);
  if (work) slot.unsaved = {
    event: hasEvent ? event({ state: STATES[state], result: result < 0 ? undefined : RESULTS[result] }) : undefined,
    judge: judge ? { eventId: 'event', lines: [] } : undefined, finish,
  };
  assert(f.commit(ID, slot));
  const plan = { save: f.saw('save'), calm: f.saw('calm'), closed_cb: f.saw('closed'), judge: f.saw('judge'), finish: f.saw('finished') };
  add('commit_plan', [work, hasEvent, word(STATE[state]), opt(result < 0 ? undefined : word(RESULT[result])), closedCallback, judge, closed, finish],
    record('CommitPlan', plan));
  return plan;
}
for (const args of product(B, B, range(3), range(6).map(i => i - 1), B, B, B, B)) commitRow(...args);
for (const reported of B) {
  const f = fixture({ saveFails: true });
  const slot = f.slotOf(ID);
  slot.unsaved = { event: event(), finish: false, reported };
  assert.equal(f.commit(ID, slot), false);
  add('commit_report', [reported], f.saw('error'));
  assert.equal(slot.timer.delay, lair.RETRY_LATER_MS);
}
for (const [work, hasEvent, state, mask, closed] of product(B, B, range(3), range(8), B)) {
  const f = fixture();
  f.setClosed(closed);
  const slot = f.slotOf(ID);
  const pending = work ? { event: hasEvent ? event({ state: STATES[state],
    nextAt: iso(NOW + 1), result: 'retry' }) : undefined, finish: false } : undefined;
  slot.unsaved = pending;
  const states = STATES.map((_, i) => Boolean(mask & (1 << i)));
  f.closeUnsaved(ID, slot, STATES.filter((_, i) => states[i]), 'test-close');
  const saved = f.last('save') ?? pending?.event;
  const rewrite = saved?.note === 'test-close';
  if (rewrite) {
    assert.equal(saved.state, 'closed');
    assert(!('nextAt' in saved) && !('result' in saved));
  }
  add('close_unsaved_plan', [work, opt(hasEvent ? word(STATE[state]) : undefined), ...states, closed],
    record('CloseUnsavedPlan', { rewrite, commit: work && !slot.unsaved }));
}

for (const args of product(B, B)) {
  const [hasSlot, closed] = args;
  const f = fixture();
  f.setClosed(closed);
  let slot, controller, oldTimer, inspected = false;
  if (hasSlot) {
    slot = f.slotOf(ID);
    controller = new AbortController();
    slot.running = { controller };
    oldTimer = setTimeout(() => {}, 123);
    slot.timer = oldTimer;
    Object.defineProperty(slot, 'unsaved', { get() { inspected = true; } });
  }
  f.runner.engine.stop(ID);
  assert.equal(f.runner.epoch(ID), 1);
  assert(f.saw('native'));
  const bumped = slot?.gen === 1 && controller.signal.aborted && !f.timers.has(oldTimer);
  add('stop_plan', args, record('StopPlan', { bump_slot: Boolean(bumped), close_events: f.saw('closeEvents'), close_unsaved: inspected }));
}
function genRow(epoch) {
  const f = fixture();
  f.epochs.set(ID, epoch);
  f.slotOf(ID).gen = epoch;
  f.runner.engine.stop(ID);
  assert.equal(f.slotOf(ID).gen, f.runner.epoch(ID));
  add('gen_bump', [epoch], f.runner.epoch(ID));
}
for (const epoch of [0, 1, 2, 999_999_999]) genRow(epoch);

for (const args of product(B, ['', 'e1', '한'], B, ['', 'e1', '한'], B)) {
  const [hasHead, id, waiting, waitingId, person] = args;
  const f = fixture({ head: hasHead ? event({ id, state: 'waiting', attempts: 3,
    nextAt: iso(NOW + 1), claimed: true, judgeVoid: true }) : undefined });
  const slot = f.slotOf(ID);
  if (waiting) slot.waiting = waitingId;
  // Suppress the follow-up pump after rerun so only rerun's save is observed.
  Object.defineProperty(slot, 'running', { get: () => ({}) });
  f.comeBack(ID, slot, { kind: person ? 'person' : 'task' });
  assert(f.saw('returnTab') && f.saw('releaseIdle'));
  const saved = f.last('save');
  if (saved) {
    assert.equal(saved.cause, 'manual');
    assert.equal(saved.state, 'pending');
    assert.equal(saved.attempts, 0);
    assert(!('nextAt' in saved) && !('claimed' in saved) && !('judgeVoid' in saved));
  }
  add('come_back_verdict', [opt(hasHead ? id : undefined), opt(waiting ? waitingId : undefined), person],
    named(BACK, saved ? (saved.resumed?.by === 'person' ? 2 : 1) : 0));
}

for (let i = 0; i < random; i++) {
  const now = pick(1e15);
  const at = Math.max(0, Math.min(1e15, now + pick(10001) - 5000));
  await pumpHead([B[pick(2)], B[pick(2)], pick(3), B[pick(2)], B[pick(2)], at, now, B[pick(2)]]);
  armRow([B[pick(2)], pick(1e15), now]);
  const attempts = pick(1e9);
  const max = i % 2 ? attempts + pick(2) : pick(1e9);
  settleRow([pick(5), attempts, max, B[pick(2)]]);
  retryRow(1 + pick(3600), i % 2 ? 1 + pick(25) : 1 + pick(1e9));
  genRow(pick(1e9));
  const gen = pick(1e9);
  await finallyRow([B[pick(2)], i % 2 ? gen : pick(1e9), gen, i % 3 ? gen : pick(1e9), B[pick(2)]]);
  traceStart(B[pick(2)], pick(128));
  traceNumber(B[pick(2)], pick(1e9), pick(128));
  failedStepRow(B[pick(2)], pick(1e9), 1 + pick(128));
  const alphabet = ['a', 'é', '한', '😀', '\n', '\u0000'];
  noteWhole(Array.from({ length: pick(2100) }, () => alphabet[pick(alphabet.length)]).join(''));
  await runResultRow(B[pick(2)], pick(5));
  commitRow(B[pick(2)], B[pick(2)], pick(3), pick(6) - 1, B[pick(2)], B[pick(2)], B[pick(2)], B[pick(2)]);
}

// Fixed cases, counted separately.
inFixed = true;
const noteLengths = [0, 1, 500, 501, 2000];
for (const length of noteLengths) {
  noteWhole('a'.repeat(length));
  noteWhole('한'.repeat(length));
}
noteWhole('a'.repeat(499) + '😀');
for (const timedOut of B) await runResultRow(timedOut, RESULTS.indexOf('unchanged'));
const closedState = STATES.indexOf('closed');
for (const closed of B) {
  const plan = commitRow(true, true, closedState, RESULTS.indexOf('unchanged'), true, false, closed, false);
  assert.equal(plan.calm, !closed);
}
{
  const done = commitRow(true, true, closedState, RESULTS.indexOf('done'), true, false, false, false);
  assert(done.closed_cb && !done.calm);
  const pending = commitRow(true, true, STATES.indexOf('pending'), RESULTS.indexOf('unchanged'), true, false, false, false);
  assert(!pending.closed_cb && !pending.calm);
  const none = commitRow(false, true, closedState, RESULTS.indexOf('unchanged'), true, true, false, true);
  assert(Object.values(none).every(value => !value));
}
inFixed = false;

Date.now = realNow;
globalThis.setTimeout = realSetTimeout;
globalThis.clearTimeout = realClearTimeout;
delete globalThis.actionrunNative;

const counts = {};
const output = [];
for (const { input, expected } of rows.values()) {
  const name = input.split(':', 1)[0];
  counts[name] = (counts[name] ?? 0) + 1;
  output.push(`${input}\t${expected}\n`);
}
writeFileSync(1, output.join(''));
writeFileSync(2, `fixed cases: ${fixed.size} rows, ${2 * noteLengths.length + 1} whole-note checks\n${JSON.stringify(counts)}\n`);
process.exit(0);

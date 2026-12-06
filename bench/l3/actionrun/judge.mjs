// Run the hash-checked Lair runner with deterministic dependencies.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const flags = new Map();
for (let i = 2; i < process.argv.length; i += 2) {
  const flag = process.argv[i];
  assert(['--lair-copy', '--lair-ts', '--prepare', '--seed', '--random'].includes(flag));
  assert(process.argv[i + 1] !== undefined, `missing value for ${flag}`);
  flags.set(flag, process.argv[i + 1]);
}

const sections = [
  [16, 26, 'b89b9baa9c2127ee'],
  [27, 43, 'f12c017790dc3b2d'],
  [44, 88, '1a013b38c0d8e872'],
  [89, 136, '063ee4c345a53b0b'],
  [137, 160, '37c3646500c948eb'],
  [163, 169, '1ea132bfa1fa99c4'],
  [175, 210, '720677b3ef551c48'],
  [213, 223, '04b5d54f1e986fac'],
  [226, 284, 'da6d41553093eb8b'],
  [286, 345, '6486c4417795479b'],
  [347, 360, 'd1ca0d594706f743'],
  [363, 367, '9c9953d7fff411a2'],
  [370, 381, '7d6b9b1967c3a6d1'],
  [16, 596, 'f5ea5f9d86066898'],
];

function checkedBody(lines, path) {
  for (const [first, last, hash] of sections) {
    const actual = createHash('sha256').update(lines.slice(first - 16, last - 15).join('\n')).digest('hex');
    assert.equal(actual.slice(0, 16), hash, `${path} lines ${first}-${last}`);
  }
  assert.equal(lines.slice(581).join('').trim(), '');
  return lines.join('\n');
}
// Expose the closure and tap the fulfilled launch outcome before filtering.
// Each checked source line is retained, including internal calls.
function replaceOnce(source, old, replacement) {
  assert.equal(source.split(old).length, 2, `fixture anchor: ${old}`);
  return source.replace(old, replacement);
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
  const nested = dir && join(dir, 'src/backend/automation/action-runner.ts');
  const path = dir ? (existsSync(nested) ? nested : join(dir, 'action-runner.ts'))
    : '/tmp/lmapor_lair/action-runner.ts';
  const lines = readFileSync(path, 'utf8').split(/\r?\n/);
  return header + checkedBody(lines.slice(15), path);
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
const exposed = replaceOnce(ts,
  '  return {\n    engine,', `  return {
    test: { slotOf, pump, arm, launch, settle, commit, closeUnsaved, comeBack, epochs,
      setClosed(value) { closed = value; } },
    engine,`) + '\nexport { runTrace, NOTE_MAX, RETRY_LATER_MS, TASK_TRACE_STEPS };';
const instrumented = replaceOnce(exposed, '      .then(outcome => {',
  '      .then(outcome => {\n        deps.observeOutcome(outcome);');
const lair = await import('data:text/javascript;base64,' +
  Buffer.from(stripTypeScriptTypes(instrumented)).toString('base64'));

const ID = 'job';
const STATES = ['pending', 'waiting', 'closed'];
const RESULTS = ['unchanged', 'done', 'judge', 'human', 'retry'];
const CAUSES = ['time', 'resume', 'boot', 'manual'];
const RUN_RESULTS = ['ok', 'fail', 'timeout'];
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
let kd = 0;
const hex = value => Buffer.from(value).toString('hex') || '-';
function add(name, inputs, expected) {
  assert(typeof expected === 'boolean' || Number.isSafeInteger(expected), `${name} ${inputs}: ${expected}`);
  const args = inputs.map(input => typeof input === 'string' ? hex(input)
    : typeof input === 'boolean' ? Number(input) : input);
  const line = `${name}:${args.join(' ')}`;
  if (rows.has(line)) assert.equal(rows.get(line).expected, String(expected), line);
  else {
    rows.set(line, { input: line, expected: String(expected) });
    return true;
  }
  return false;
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
function cutRow(name, cut, args) {
  const last = cut.charCodeAt(cut.length - 1);
  const lone = last >= 0xd800 && last <= 0xdbff;
  const added = add(name, args, Buffer.byteLength(lone ? cut.slice(0, -1) : cut));
  if (added && lone) kd++;
}

assert.equal(lair.NOTE_MAX, 500);
assert.equal(lair.RETRY_LATER_MS, 5000);
assert.equal(lair.TASK_TRACE_STEPS, 30);
add('note_max', [], lair.NOTE_MAX);
add('retry_later_ms', [], lair.RETRY_LATER_MS);
add('trace_steps', [], lair.TASK_TRACE_STEPS);
{
  const f = fixture({ head: event({ nextAt: iso(NOW + 1) }), blocked: true });
  f.pump(ID, true);
  const cause = CAUSES.indexOf(f.last('save').cause);
  assert.equal(cause, 3);
  add('manual_cause', [], cause);
}
for (const args of product(B, range(CAUSES.length))) {
  const [has, cause] = args;
  const causeValue = has ? CAUSES[cause] : undefined;
  const interrupted = fixture({ head: event({ claimed: true, cause: causeValue }) });
  interrupted.pump(ID);
  const launchedRun = fixture();
  await launched(launchedRun, event({ cause: causeValue }));
  for (const f of [interrupted, launchedRun]) {
    add('run_cause', args, CAUSES.indexOf(f.last('recordRun').cause));
  }
}

function noteRow(text) {
  const f = fixture();
  f.settle(ID, event(), f.settings, f.task, outcome({ note: text }));
  const trace = JSON.parse(lair.runTrace(outcome({ result: 'judge', note: text })));
  const cut = f.last('save').note ?? '';
  assert.equal(trace.note ?? '', cut);
  cutRow('note_cut', cut, [text]);
}
const texts = ['', 'a', 'é한😀', '\n\t\u0000界🚀', 'e\u0301😀', '😀😀'];
for (const text of texts) {
  for (const max of range(text.length + 2)) cutRow('cut_units', text.slice(0, max), [text, max]);
}
for (const prefix of [0, 498, 499, 500, 501]) {
  for (const suffix of ['', 'é한', '😀z']) noteRow('a'.repeat(prefix) + suffix);
}

for (const args of product(B, B, B)) {
  const [closed, closing, running] = args;
  const f = fixture({ closing });
  f.setClosed(closed);
  const slot = f.slotOf(ID);
  if (running) slot.running = {};
  f.pump(ID);
  add('pump_gate', args, slot.woken !== undefined ? 1 : f.saw('settings') ? 2 : 0);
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
  add('pump_head', args, verdict);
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
  add('arm_plan', args, slot.timer?.delay ?? -1);
}
for (const args of product(B, [0, NOW - 1, NOW, NOW + 1, 1e15], [0, NOW, 1e15])) armRow(args);

for (const args of product(B, B, B, B)) {
  const [aborted, closing, session, deliver] = args;
  const f = fixture({ closing, settings: { deliver: { sessionId: session ? 'session' : '' } },
    deliver: deliver ? () => true : undefined });
  await launched(f, event(), slot => { if (aborted) slot.running.controller.abort(); });
  add('launch_head', args, f.saw('deliver') ? 1 : f.saw('run') ? 2 : 0);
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
  add('launch_tail', args, verdict);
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
  add('launch_keep', [has, closed, genNow, genStart, aborted], f.saw('recordRun'));
}
for (const args of product(B, B, [0, 1], [0, 1], B)) await completionRows(...args);

for (const args of product(B, range(5))) {
  const [timedOut, res] = args;
  const f = fixture({ run: () => outcome({ timedOut, result: RESULTS[res] }) });
  await launched(f, event());
  add('run_result', args, RUN_RESULTS.indexOf(f.last('recordRun').result));
}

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
  add('finally_plan', args, Number(f.saw('closing')) + 2 * Number(f.saw('native')));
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
  const f = settleFixture(...args);
  const kind = settleKind(f);
  add('settle_kind', args, kind);
  add('settle_exhausted', args, kind === 3);
  add('settle_state', [kind], STATES.indexOf(f.last('save').state));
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
  add('failed_step_n', [recent, n, length], f.last('judge').find(line => line.key === 'judgeFailedStep').data.n);
}
for (const n of [0, 1, 17, 1e9]) {
  for (const length of [1, 2, 30, 31]) failedStepRow(false, n, length);
  for (const length of [0, 1, 2, 30, 31]) failedStepRow(true, n, length);
}

const judgeKeys = ['judgeTask', 'judgeRetryExhausted', 'judgeStartUrl', 'judgeReadUrl',
  'judgeReadText', 'judgeFirstShot', 'judgeShot', 'judgeFailedStep', 'judgeNote'];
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
  let mask = 0;
  for (const { key } of f.last('judge')) {
    const index = judgeKeys.indexOf(key);
    assert(index >= 0, key);
    mask |= 1 << index;
  }
  add('judge_mask', args, mask);
}

const traceKeys = ['failed', 'crashed', 'note', 'firstShot', 'shot'];
for (const args of product(range(5), ...Array(5).fill(B))) {
  const [res, failed, crashed, note, firstDiff, shot] = args;
  const raw = lair.runTrace(outcome({ result: RESULTS[res], steps: [step(!failed)],
    note: note ? 'note' : undefined, evidence: evidence(firstDiff, shot) }), crashed);
  const trace = raw && JSON.parse(raw);
  add('trace_plan', args, trace ? traceKeys.reduce((mask, key, i) => mask | (key in trace ? 1 << i : 0), 0) : -1);
}
function traceStart(recent, length) {
  const steps = Array.from({ length }, (_, i) => ({ ...step(), detail: i }));
  const trace = JSON.parse(lair.runTrace(outcome({ result: 'judge', steps,
    recent: recent ? steps.map((s, n) => ({ ...s, n })) : undefined })));
  add('trace_start', [recent, length], trace.steps[0]?.detail ?? 0);
}
function traceNumber(recent, n, index) {
  const steps = Array.from({ length: index + 1 }, () => step());
  const trace = JSON.parse(lair.runTrace(outcome({ result: 'judge', steps,
    recent: recent ? [{ ...step(), n }] : undefined })));
  add('trace_n', [recent, n, index], trace.steps.at(-1).n);
}
for (const args of product(B, [0, 1, 29, 30, 31, 60, 100])) traceStart(...args);
for (const args of product(B, [0, 1, 17, 1e9], [0, 1, 29, 30, 31, 99])) traceNumber(...args);

for (const args of product(B, B, range(3), B, B, B, B, B)) {
  const [work, hasEvent, state, result, closedCallback, judge, closed, finish] = args;
  const f = fixture({ noClosedCallback: !closedCallback });
  f.setClosed(closed);
  const slot = f.slotOf(ID);
  if (work) slot.unsaved = {
    event: hasEvent ? event({ state: STATES[state], result: result ? 'done' : undefined }) : undefined,
    judge: judge ? { eventId: 'event', lines: [] } : undefined, finish,
  };
  assert(f.commit(ID, slot));
  add('commit_plan', args, ['save', 'closed', 'judge', 'finished']
    .reduce((mask, name, i) => mask | (f.saw(name) ? 1 << i : 0), 0));
}
for (const reported of B) {
  const f = fixture({ saveFails: true });
  const slot = f.slotOf(ID);
  slot.unsaved = { event: event(), finish: false, reported };
  assert.equal(f.commit(ID, slot), false);
  add('commit_report', [reported], f.saw('error'));
  assert.equal(slot.timer.delay, lair.RETRY_LATER_MS);
}
for (const args of product(B, B, range(3), range(8), B)) {
  const [work, hasEvent, state, mask, closed] = args;
  const f = fixture();
  f.setClosed(closed);
  const slot = f.slotOf(ID);
  const pending = work ? { event: hasEvent ? event({ state: STATES[state],
    nextAt: iso(NOW + 1), result: 'retry' }) : undefined, finish: false } : undefined;
  slot.unsaved = pending;
  f.closeUnsaved(ID, slot, STATES.filter((_, i) => mask & (1 << i)), 'test-close');
  const saved = f.last('save') ?? pending?.event;
  const rewrite = saved?.note === 'test-close';
  if (rewrite) {
    assert.equal(saved.state, 'closed');
    assert(!('nextAt' in saved) && !('result' in saved));
  }
  add('close_unsaved_plan', args, Number(rewrite) + 2 * Number(work && !slot.unsaved));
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
  add('stop_plan', args, Number(bumped) + 2 * Number(f.saw('closeEvents')) + 4 * Number(inspected));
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
  add('come_back_verdict', args, saved ? (saved.resumed?.by === 'person' ? 2 : 1) : 0);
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
  const text = Array.from({ length: pick(550) }, () => alphabet[pick(alphabet.length)]).join('');
  const limit = pick(text.length + 2);
  cutRow('cut_units', text.slice(0, limit), [text, limit]);
  noteRow(text);
}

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
writeFileSync(2, `kd rows: ${kd}\n${JSON.stringify(counts)}\n`);
process.exit(0);

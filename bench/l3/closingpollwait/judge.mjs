import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [, , sourceDir, out, lanePath] = process.argv;
const source = readFileSync(join(sourceDir, 'backend-link.ts'), 'utf8');
const constants = source.split('\n').slice(30, 32).join('\n');
const expression = 'Math.min(ENDING_POLL_MS, left)';
assert.ok(source.includes(expression));

const scalar = new Function('left', `${constants}\nreturn ${expression};`);
const isolated = source.replace(/^import .*;\n/gm, '').replace(/^export /gm, '')
  .replace(' { super(message); } }', ' { super(message); this.code = code; } }')
  .replace("readonly code?: 'timeout'", "code?: 'timeout'");
function bind(body) {
  return new Function('Date', 'setTimeout', 'clearTimeout', 'randomUUID', 'pollWait', stripTypeScriptTypes(`
    type SentFrom = unknown;
    const REQUEST_POLICY = {};
    const BACKEND_CLOSE_RESPONSE_LIMIT_MS = 20000;
    const t = key => key;
    const wireOf = message => message.i18n;
    ${body}
  `) + '\nreturn createBackendLink;');
}

const ending = { active: 2, ending: 2, delegations: 0, storageError: 'pending', temporary: 3 };
const idle = { active: 0, ending: 0, delegations: 0, storageError: '', temporary: 0 };
const rejected = { error: 'synthetic refusal', code: 'fixture', i18n: { key: 'synthetic' } };
const fixtures = [
  ...[1, 99, 100, 101, 5000, 0, 5100, 1.5, Number.MAX_SAFE_INTEGER + 1].map(left => ({
    name: `remaining ${left}`, left, replies: [{ value: idle }],
    waits: left > 0 ? [Math.min(left, 100)] : [], result: left > 0 ? idle : ending,
  })),
  { name: 'elapsed', left: -1, replies: [], waits: [], result: ending },
  { name: 'no ending work', initial: idle, replies: [], waits: [], result: idle },
  ...[{ active: 3 }, { delegations: 1 }].map(extra => ({
    name: Object.keys(extra)[0], initial: { ...ending, ...extra }, replies: [],
    waits: [], result: { ...ending, ...extra },
  })),
  { name: 'idle on third reply', left: 101, replies: [{ value: ending }, { value: idle }],
    waits: [100, 1], result: idle },
  { name: 'no second reply', left: 20, replies: [null], waits: [20], result: ending },
  { name: 'reject before expiry', left: 101, replies: [{ ...rejected, delay: 0.5 }],
    waits: [100], error: { name: 'Error', message: rejected.error, code: rejected.code, i18n: rejected.i18n } },
  { name: 'reject after expiry', left: 101, replies: [{ ...rejected, delay: 2 }],
    waits: [100], result: ending },
];

async function drive(makeLink, fixture, pollWait) {
  let now = 0;
  let reads = 0;
  let serial = 0;
  const timers = new Map();
  const events = [];
  const waits = [];
  const replies = [{ value: fixture.initial ?? ending }, ...fixture.replies];
  function schedule(kind, callback, delay) {
    const id = ++serial;
    events.push(['set', kind, id, delay]);
    timers.set(id, { kind, callback, at: now + delay });
    return id;
  }
  function cancel(id) {
    events.push(['clear', id, timers.delete(id)]);
  }
  let requestId = 0;
  const link = makeLink({ now() {
    if (++reads === 2) now = 5000 - (fixture.left ?? 5000);
    events.push(['read-clock', now]);
    return now;
  } }, (callback, delay) => {
    const kind = delay === 15000 ? 'backend' : Function.prototype.toString.call(callback).includes('[native code]') ? 'sleep' : 'race';
    if (kind === 'sleep') waits.push(delay);
    return schedule(kind, callback, delay);
  }, cancel, () => String(++requestId), pollWait)({
    backend: () => ({
      postMessage({ id, request }) {
        events.push(['post', id, request]);
        const reply = replies.shift();
        if (reply == null) return;
        function respond() {
          events.push(['reply', id]);
          link.respond(id, reply);
        }
        if (reply.delay) schedule('reply', respond, reply.delay);
        else respond();
      },
    }),
    failure: () => '',
    showFailure: text => events.push(['failure', text]),
    closing: () => false,
    setClosing: value => events.push(['closing', value]),
    markClosedNormally: () => events.push(['closed']),
    log: text => events.push(['log', text]),
  });
  link.markReady();
  let outcome;
  link.statusForClose().then(
    result => { outcome = { result }; events.push(['return', result]); },
    error => {
      const { name, message, code, i18n } = error;
      outcome = { error: { name, message, code, i18n } };
      events.push(['throw', outcome.error]);
    },
  );
  // Drain all promise jobs before selecting the next timer, including ties at zero.
  for (let step = 0; step < 20; step++) {
    await new Promise(setImmediate);
    if (outcome && !timers.size) return { outcome, waits, events };
    const candidates = [...timers].sort(([, a], [, b]) => a.at - b.at);
    assert.ok(candidates.length, fixture.name);
    const [id, timer] = candidates[0];
    timers.delete(id);
    now = Math.max(now, timer.at);
    events.push(['fire', timer.kind, id]);
    timer.callback();
  }
  throw new Error(`schedule limit: ${fixture.name}`);
}

const original = bind(isolated);
const patched = bind(isolated.replace(expression,
  `Number.isSafeInteger(left) ? pollWait(left) : ${expression}`));
const snapshots = [];
const hostRows = [];
for (const fixture of fixtures) {
  const snapshot = await drive(original, fixture);
  assert.deepEqual(snapshot.waits, fixture.waits, fixture.name);
  assert.deepEqual(snapshot.outcome, fixture.error ? { error: fixture.error } : { result: fixture.result }, fixture.name);
  snapshots.push(snapshot);
  if (!lanePath) {
    assert.deepEqual(await drive(patched, fixture, left => {
      const result = scalar(left);
      hostRows.push([left, result]);
      return result;
    }), snapshot, fixture.name);
  }
}

if (lanePath) {
  const mixedCount = 20_000;
  const lane = readFileSync(lanePath, 'utf8').trimEnd().split('\n').map(Number);
  let index = mixedCount + fixedCases().length;
  for (const [i, fixture] of fixtures.entries()) {
    assert.deepEqual(await drive(patched, fixture, left => {
      assert.ok(index < lane.length, 'native host results exhausted');
      return lane[index++];
    }), snapshots[i], fixture.name);
  }
  assert.equal(index, lane.length);
  console.log(`PASS ${lanePath}: ${fixtures.length} complete host scenarios`);
} else {
  const mutants = [
    ['constant wait', isolated.replace(expression, 'ENDING_POLL_MS'), 0, 'waits'],
    ['one millisecond expired', isolated.replace('left <= 0', 'left <= 1'), 0, 'outcome'],
    ['reset deadline', isolated.replace('const deadline =', 'let deadline =')
      .replace('      const next = readStatus();', '      deadline = Date.now() + ENDING_WAIT_MS;\n      const next = readStatus();'),
      fixtures.findIndex(fixture => fixture.name === 'reject after expiry'), 'outcome'],
  ];
  for (const [name, mutant, i, field] of mutants) {
    assert.notEqual(mutant, isolated, name);
    assert.notDeepEqual((await drive(bind(mutant), fixtures[i]))[field], snapshots[i][field], name);
  }
  let seed = 0x7a91b26d;
  function next() {
    seed ^= seed << 13;
    seed ^= seed >>> 17;
    seed ^= seed << 5;
    return seed >>> 0;
  }
  const mixed = Array.from({ length: 20_000 }, () => next() % 2 ? 1 + next() % 101 : 101 + next() % 5000);
  const cases = [...fixedCases(), ...mixed].map(left => [left, scalar(left)]).concat(hostRows);
  const write = (name, values) => writeFileSync(join(out, name), values.join('\n') + '\n');
  write('input.txt', cases.map(([left]) => left));
  write('expected.txt', cases.map(([, result]) => result));
  write('mixed.txt', mixed);
  const sets = snapshots.map(({ events }) => events.filter(event => event[0] === 'set').length);
  const clears = snapshots.map(({ events }) => events.filter(event => event[0] === 'clear').length);
  const posts = snapshots.map(({ events }) => events.filter(event => event[0] === 'post').length);
  console.log(`PASS ${fixtures.length} fixed host scenarios, 3/3 mutants killed; timers set [${sets}], clear [${clears}], posts [${posts}]`);
  console.log('SEED 0x7a91b26d; 20000 mixed scalar inputs');
}

function fixedCases() {
  return [Number.MIN_SAFE_INTEGER, -1, 0, 1, 99, 100, 101, 5000, Number.MAX_SAFE_INTEGER];
}

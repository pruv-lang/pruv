import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [file, ...runners] = process.argv.slice(2);
const source = readFileSync(file, 'utf8');
const target = 'Math.min(Math.max(targetCursor, base), base + entries.length)';
const offset = 'entries[number - base]';

function patch(text, before, after, count) {
  assert.equal(text.split(before).length - 1, count, before);
  return text.replaceAll(before, () => after);
}

function load(text) {
  const js = stripTypeScriptTypes(text.replace(/^export /gm, ''));
  return new Function('seekTarget', 'entryOffset', js + `
    return { seekTo, recordNav, setNavProbe, navCursor, navBase, navEnd, canNav,
      onNavChange, onNavPush, invalidateNav };
  `);
}

const seek = (requested, base, retained) => Math.min(Math.max(requested, base), base + retained);
const index = (number, base) => number - base;
const isUnsigned = number => Number.isSafeInteger(number) && number >= 0;

function replay(instantiate, steps, seekTarget = seek, entryOffset = index) {
  const nav = instantiate(seekTarget, entryOffset);
  const trace = [];
  const panes = new Map(['p0', 'p1', 'p2'].map(pane => [pane, null]));
  const nonchat = new Set();
  const dead = new Set();
  let activeSet = 'first';
  nav.setNavProbe({
    paneExists: pane => panes.has(pane),
    isChatPane: pane => !nonchat.has(pane),
    sessionLive: session => !dead.has(session),
    currentSet: () => activeSet,
    shownInOtherPane: (session, pane) => [...panes].some(([other, current]) => pane !== other && current === session),
    apply: (pane, session) => {
      trace.push(['apply', pane, session]);
      panes.set(pane, session);
    },
    focus: pane => trace.push(['focus', pane]),
  });
  const state = () => [nav.navCursor(), nav.navBase(), nav.navEnd()];
  nav.onNavChange(() => trace.push(['change', ...state()]));
  nav.onNavPush(cursor => trace.push(['push', cursor]));
  for (const [kind, ...args] of steps) {
    switch (kind) {
      case 'record':
        panes.set(args[0], args[2]);
        nav.recordNav(...args);
        break;
      case 'seek':
        trace.push(['result', nav.seekTo(args[0])]);
        break;
      case 'set':
        activeSet = args[0];
        nav.invalidateNav();
        break;
      case 'hide':
        panes.delete(args[0]);
        nav.invalidateNav();
        break;
      case 'nonchat':
        nonchat.add(args[0]);
        nav.invalidateNav();
        break;
      case 'dead':
        dead.add(args[0]);
        nav.invalidateNav();
        break;
      case 'show':
        panes.set(args[0], args[1]);
        nav.invalidateNav();
        break;
      default: throw new Error(kind);
    }
    const availability = direction => {
      try { return nav.canNav(direction); }
      catch (error) {
        if (kind !== 'seek' || Number.isInteger(args[0]) || !Number.isFinite(args[0])) throw error;
        assert.ok(error instanceof TypeError);
        return error.name;
      }
    };
    trace.push(['state', ...state(), availability('back'), availability('forward')]);
  }
  return trace;
}

const transition = i => ['record', 'p0', 'before' + i, 'after' + i];
const fixed = [
  [['seek', 100], ['seek', -100], ['seek', NaN]], // Empty and NaN.
  [transition(0), ['seek', 0], ['seek', 1], ['seek', 1]], // One entry in both directions.
  [...Array.from({ length: 55 }, (_, i) => transition(i)),
    ['seek', 0], ['seek', 5], ['seek', 6], ['seek', 55], ['seek', 999],
    ['seek', -Infinity], ['seek', Infinity], ['seek', 52], transition(55), ['seek', 55]],
  [['record', 'p0', 'x', 'y'], ['record', 'p1', 'u', 'v'],
    ['show', 'p2', 'u'], ['seek', 0], ['seek', 2], ['show', 'p2', 'z'],
    ['dead', 'y'], ['seek', 0], ['hide', 'p1'], ['seek', 2], ['nonchat', 'p0'], ['seek', 0]],
  [['record', 'p0', 'old', 'new'], ['set', 'second'], ['record', 'p1', 'a', 'b'],
    ['seek', 0], ['seek', 2]],
  [['record', 'p1', 'old', 'x'], ['record', 'p0', 'x', 'y'], ['seek', 0]],
  // A fractional cursor stays in JS; do not perform a later array access at that cursor.
  [transition(0), ['seek', 0.5]],
];
const oracle = load(source);
const expected = fixed.map(steps => replay(oracle, steps));
assert.deepEqual(expected[0].filter(row => row[0] === 'result'), [['result', 0], ['result', 0], ['result', 0]]);
assert.deepEqual(expected[1].filter(row => row[0] === 'apply'), [
  ['apply', 'p0', 'before0'], ['apply', 'p0', 'after0'],
]);
assert.deepEqual(expected[2].filter(row => row[0] === 'state').slice(54, 60), [
  ['state', 55, 5, 55, true, false], ['state', 5, 5, 55, false, true],
  ['state', 5, 5, 55, false, true], ['state', 6, 5, 55, true, true],
  ['state', 55, 5, 55, true, false], ['state', 55, 5, 55, true, false],
]);
assert.deepEqual(expected[5].filter(row => row[0] === 'apply'),
  [['apply', 'p1', 'old'], ['apply', 'p0', 'x']]);

const seed = 0x414b5401;
let randomState = seed;
function random(modulus) {
  randomState = (Math.imul(randomState, 1664525) + 1013904223) >>> 0;
  return (randomState >>> 8) % modulus;
}
for (let session = 0; session < 200; session++) {
  const steps = Array.from({ length: 51 + random(24) }, (_, i) =>
    ['record', 'p' + random(3), 'before' + i, 'after' + i]);
  const retainedEnd = steps.length;
  for (let i = 0; i < 100; i++) {
    if (i % 23 === 0) steps.push(['show', 'p2', 'before' + random(retainedEnd)]);
    if (i % 31 === 0) steps.push(['dead', 'after' + random(retainedEnd)]);
    steps.push(['seek', random(retainedEnd + 23) - 11]);
  }
  fixed.push(steps);
  expected.push(replay(oracle, steps));
}

let candidate = patch(source, target, 'seekTarget(targetCursor, base, entries.length)', 1);
candidate = patch(candidate, 'const entry = ' + offset, 'const entry = entries[entryOffset(number, base)]', 2);
for (const direction of ['from', 'to']) {
  candidate = patch(candidate, `want(${offset}, ${offset}.${direction});`,
    `{ const entry = entries[entryOffset(number, base)]; want(entry, entry.${direction}); }`, 1);
}
const traced = load(candidate);
const keys = new Map();
function remember(operation, args, result) {
  const key = [operation, ...args].join(' ');
  keys.set(key, result);
  return result;
}
function exactSeek(...args) {
  const [requested, base, retained] = args;
  const result = seek(...args);
  if (!args.every(isUnsigned) || !isUnsigned(base + retained)) return result;
  return remember('S', args, result);
}
function exactOffset(...args) {
  const [number, base] = args;
  const result = index(...args);
  return args.every(isUnsigned) && number >= base ? remember('O', args, result) : result;
}
for (const [i, steps] of fixed.entries()) {
  assert.deepEqual(replay(traced, steps, exactSeek, exactOffset), expected[i]);
}

const max = Number.MAX_SAFE_INTEGER;
for (const args of [[0, 0, 0], [max, max - 50, 50], [max - 1, max, 0],
  [max, max - 150, 50], [max - 100, max - 150, 50]]) exactSeek(...args);
exactOffset(max, 0);
exactOffset(max, max);
for (let i = 0; i < 20000; i++) {
  const base = random(1 << 23);
  const retained = random(51);
  exactSeek(Math.max(0, base + random(151) - 50), base, retained);
  if (retained > 0) exactOffset(base + random(retained), base);
}

const payload = [...keys.keys()].join('\n') + '\n';
for (const runner of runners) {
  const run = spawnSync(runner, [], { input: payload, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 });
  if (run.error) throw run.error;
  assert.equal(run.status, 0, run.stderr);
  const actual = run.stdout.trim().split('\n').map(Number);
  assert.deepEqual(actual, [...keys.values()], runner);
  const output = new Map([...keys.keys()].map((key, i) => [key, actual[i]]));
  function nativeSeek(...args) {
    if (!args.every(isUnsigned) || !isUnsigned(args[1] + args[2])) return seek(...args);
    return output.get(['S', ...args].join(' '));
  }
  function nativeOffset(...args) {
    if (!args.every(isUnsigned) || args[0] < args[1]) return index(...args);
    return output.get(['O', ...args].join(' '));
  }
  for (const [i, steps] of fixed.entries()) {
    assert.deepEqual(replay(traced, steps, nativeSeek, nativeOffset), expected[i], runner);
  }
}

const mutants = [
  ['absolute-index', patch(source, offset, 'entries[number]', 6), 2],
  ['clip-end', patch(source, target, 'Math.min(Math.max(targetCursor, base), base + entries.length - 1)', 1), 1],
  ['replay-target', patch(source, 'number < target; number += 1', 'number <= target; number += 1', 1), 2],
];
for (const [name, mutant, fixture] of mutants) {
  let outcome;
  try {
    outcome = replay(load(mutant), fixed[fixture]);
  } catch (error) {
    assert.ok(error instanceof TypeError, name);
    outcome = error.name;
  }
  assert.notDeepEqual(outcome, expected[fixture], name);
}
console.log(`AKT seed=${seed} fixed=7 seeded=20000 unique-scalar=${keys.size} lanes=${runners.length} mutants=${mutants.length}/${mutants.length}`);

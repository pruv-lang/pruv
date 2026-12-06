import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [copy, casesPath] = process.argv.slice(2);
const read = path => readFileSync(path, 'utf8');
const sections = read(new URL('lair-lines.ts', import.meta.url)).split(/^\/\/ @source /m);
assert.equal(sections.shift(), '');
const source = sections.map(section => {
  assert.ok(section.endsWith('\n'));
  const lines = section.slice(0, -1).split('\n');
  const [, path, first, last] = lines.shift().match(/^(\S+) (\d+)-(\d+)$/);
  const start = Number(first);
  const end = Number(last);
  const pinned = read(join(copy, path)).split(/\r?\n/);
  assert.equal(lines.length, end - start + 1);
  lines.forEach((line, i) => assert.equal(line, pinned[start + i - 1], `${path}:${start + i}`));
  return lines.join('\n');
}).join('\n');

let now = 0;
let timers = [];
let cleared = [];
const compiled = stripTypeScriptTypes(source.replace(/^export /gm, '') +
  '\n({startGiveBack, stopGiveBack, noteGiveBackInput})', { mode: 'strip' });
const api = runInNewContext(compiled, {
  Date: { now: () => now },
  setTimeout(callback, delay) {
    const timer = { callback, delay };
    timers.push(timer);
    return timer;
  },
  clearTimeout(timer) { cleared.push(timer); },
});

function start(last, touched = false) {
  now = last;
  timers = [];
  cleared = [];
  const tab = { closed: false, info: {} };
  const changes = [];
  const returned = [];
  api.startGiveBack(tab, touched, {
    changed(target) { assert.equal(target, tab); changes.push(target.info.giveBackAt); },
    giveBack(target, auto) { assert.equal(target, tab); returned.push(auto); },
  });
  assert.equal(timers.length, 1);
  assert.deepEqual([cleared, changes, returned], [[], [], []]);
  return { tab, changes, returned, timer: timers[0], due: tab.info.giveBackAt };
}

function setPublished(tab, hasPublished, published) {
  if (hasPublished) tab.info.giveBackAt = published;
  else delete tab.info.giveBackAt;
}

function fire(isCurrent, closed, last, at, hasPublished, published, touched) {
  const { tab, changes, returned, timer, due } = start(last, Boolean(touched));
  setPublished(tab, hasPublished, published);
  tab.closed = Boolean(closed);
  if (!isCurrent) api.stopGiveBack(tab);
  timers = [];
  cleared = [];
  now = at;
  timer.callback();
  if (!isCurrent) {
    assert.deepEqual([timers, cleared, changes, returned], [[], [], [], []]);
    assert.equal(Object.hasOwn(tab.info, 'giveBackAt'), false);
    return { code: 0 };
  }
  if (timers.length) {
    assert.equal(timers.length, 1);
    assert.deepEqual([cleared, returned], [[], []]);
    const delay = timers[0].delay;
    assert.ok(delay > 0);
    assert.equal(delay, due - at);
    assert.equal(tab.info.giveBackAt, due);
    assert.deepEqual(changes, changes.length ? [due] : []);
    return { code: changes.length ? 3 : 2, delay };
  }
  assert.deepEqual(cleared, [timer]);
  assert.deepEqual(changes, []);
  assert.equal(Object.hasOwn(tab.info, 'giveBackAt'), false);
  if (!returned.length) {
    assert.ok(tab.closed);
    return { code: 1 };
  }
  assert.equal(returned.length, 1);
  assert.ok(returned[0] === 'idle' || returned[0] === 'untouched');
  return { code: returned[0] === 'idle' ? 4 : 5 };
}

function input(hasPublished, published, last) {
  const { tab, changes, returned, due } = start(0);
  setPublished(tab, hasPublished, published);
  now = last;
  api.noteGiveBackInput(tab, false);
  assert.equal(timers.length, 1);
  assert.deepEqual([cleared, returned], [[], []]);
  if (changes.length) {
    assert.deepEqual(changes, [last + due]);
    assert.equal(tab.info.giveBackAt, changes[0]);
    return 1;
  }
  assert.equal(tab.info.giveBackAt, hasPublished ? published : undefined);
  return 0;
}

function publishStep() {
  const { due } = start(0);
  let lo = 0;
  let hi = due;
  assert.equal(input(1, 0, 0), 1);
  while (lo < hi) {
    const mid = Math.floor((lo + hi) / 2);
    if (input(1, due - mid, 0)) hi = mid;
    else lo = mid + 1;
  }
  return lo;
}

function evaluate(entry, args) {
  switch (entry) {
    case 'idle_ms': {
      const { due, timer } = start(0);
      assert.equal(timer.delay, due);
      return timer.delay;
    }
    case 'publish_step_ms': return publishStep();
    case 'due_at': return start(args[0]).due;
    case 'rearm_after': {
      const [last, at] = args;
      const { code, delay } = fire(1, 0, last, at, 0, 0, 0);
      assert.equal(code, 3);
      return delay;
    }
    case 'fire_step': return fire(...args).code;
    case 'input_verdict': return input(...args);
    default: throw new Error(`Unknown entry: ${entry}`);
  }
}

const results = JSON.parse(read(casesPath)).map(([entry, ...args]) => evaluate(entry, args));
process.stdout.write(results.join('\n') + '\n');

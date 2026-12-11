import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join, posix } from 'node:path';

const pin = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const sourceSha = 'c92d99e5268998175ad030acd7b8e6850c40072473239c73ef78740d7744ee84';
const limitsSha = 'dae09dd2bd67b16aa810bf2742c1688726a8435da2c7c8e9b5911ee810e23077';
const [copy, runner, seed, count] = process.argv.slice(2);
function pinned(path, sha) {
  const blob = copy ? readFileSync(join(copy, path)) : execFileSync('git', [
    '-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'), 'show', `${pin}:${path}`
  ]);
  assert.equal(createHash('sha256').update(blob).digest('hex'), sha, path);
  return blob.toString('utf8');
}
const source = pinned('src/desktop/host-folder-browser.ts', sourceSha)
  .split('\n').slice(13, 84).join('\n');
assert.match(source, /^export async function browseHostFolder\(/);
const constants = pinned('src/host/remote-channels/files.ts', limitsSha)
  .match(/^export const (?:ARCHIVE_FILE_EXTENSIONS|HOST_BROWSE_LIMITS) = .*;$/gm);
assert.equal(constants.length, 2);
const declarations = constants.map(line => line.replace(/^export /, '')).join('\n');
const { ARCHIVE_FILE_EXTENSIONS, HOST_BROWSE_LIMITS } = new Function(
  stripTypeScriptTypes(declarations) + '\nreturn { ARCHIVE_FILE_EXTENSIONS, HOST_BROWSE_LIMITS };'
)();
assert.equal(HOST_BROWSE_LIMITS.readEntries, 20_000);

function patch(code, before, after) {
  assert.equal(code.split(before).length, 2, before);
  return code.replace(before, after);
}

const ending = 'checks.slice(index, index + 64)';
const advance = 'index += 64';
const adapted = patch(patch(source, ending, 'checks.slice(index, nextBatch(index))'),
  advance, 'index = nextBatch(index)');
const bind = code => new Function('deps', `
  const { dirname, extname, isAbsolute, join, sep, app, readdirAsync, realpathAsync, statAsync,
    Date, setTimeout, clearTimeout, wire, doorRefusal, nextBatch, partialInfos,
    ARCHIVE_FILE_EXTENSIONS, HOST_BROWSE_LIMITS } = deps;
  ${stripTypeScriptTypes(code.replace(/^export /, ''))}
  return browseHostFolder;
`);
const original = bind(source);
const port = bind(adapted);

const folder = '/root/selected';
const file = size => ({ isFile: () => true, isDirectory: () => false, size });
const directory = { isFile: () => false, isDirectory: () => true };

function fixture(count, { stall = null, reject = null, mixed = false, purpose = 'files', salt = 0 } = {}) {
  const dirents = [];
  const stats = new Map();
  const eligible = [];
  function add(name, kind, info) {
    dirents.push({
      name,
      isDirectory: () => kind === 'dir',
      isSymbolicLink: () => kind === 'link',
      isFile: () => kind === 'file',
    });
    if (info) stats.set(name, info);
  }
  for (let i = 0; i < count; i++) {
    if (mixed && (i === 0 || i === 62 || i === 63 || i === 64 || i === 127)) {
      add(`.hidden-${i}.md`, 'file', file(i));
      add(`ordinary-dir-${i}`, 'dir');
    }
    const name = `entry-${String(count - i).padStart(5, '0')}.md`;
    const kind = mixed && i % 11 === 0 ? 'link' : 'file';
    const info = kind === 'link' && i % 22 === 0 ? directory : file(i * 29 + salt);
    add(name, kind, info);
    if (dirents.length <= HOST_BROWSE_LIMITS.readEntries) eligible.push(name);
  }
  return { dirents, stats, eligible, stall, rejected: eligible[reject], purpose };
}

async function trace(make, fixture, nextBatch) {
  const { dirents, stats, stall, rejected, purpose } = fixture;
  const requested = [];
  const completed = [];
  const calls = [];
  const timers = new Map();
  const settled = new Map();
  let now = 1000;
  let pending = [];
  let finishLate;

  function resolve(request) {
    const { name, fulfill, refuse, done } = request;
    assert.equal(done, false);
    request.done = true;
    completed.push(name);
    if (name === rejected) {
      settled.set(name, null);
      refuse(new Error('stat failed'));
    } else {
      assert(stats.has(name), name);
      settled.set(name, stats.get(name));
      fulfill(stats.get(name));
    }
  }

  function dispatch() {
    const index = requested.length;
    const batch = pending;
    pending = [];
    requested.push(batch.map(request => request.name));
    const reversed = batch.slice().reverse();
    if (stall === index) {
      const [last, ...ready] = reversed;
      ready.forEach(resolve);
      finishLate = () => resolve(last);
      now += HOST_BROWSE_LIMITS.readMs;
      assert.equal(timers.size, 1);
      for (const [token, timer] of timers) {
        assert.equal(timer.at, now);
        timers.delete(token);
        timer.callback();
      }
    } else {
      reversed.forEach(resolve);
    }
  }

  const browse = make({
    ...posix, ARCHIVE_FILE_EXTENSIONS, HOST_BROWSE_LIMITS,
    app: { getPath: () => '/home/mock' },
    wire: key => key,
    doorRefusal: (kind, key) => new Error(`${kind}: ${key}`),
    realpathAsync: async path => {
      calls.push(['realpath', path]);
      return folder;
    },
    readdirAsync: async (path, options) => {
      calls.push(['readdir', path, options]);
      return dirents;
    },
    statAsync: path => {
      if (path === folder) {
        calls.push(['stat', path]);
        return Promise.resolve(directory);
      }
      assert.equal(posix.dirname(path), folder);
      if (pending.length === 0) queueMicrotask(dispatch);
      return new Promise((fulfill, refuse) => {
        pending.push({ name: posix.basename(path), fulfill, refuse, done: false });
      });
    },
    Date: { now: () => now },
    setTimeout: (callback, delay) => {
      const token = Symbol();
      timers.set(token, { callback, at: now + delay });
      return token;
    },
    clearTimeout: token => timers.delete(token),
    nextBatch,
    partialInfos: batch => batch.map(item => settled.get(item.name)),
  });
  const result = await browse(folder, purpose, null);
  assert.equal(timers.size, 0);
  const beforeLate = finishLate && structuredClone(result);
  const requestedBeforeLate = requested.length;
  const completedBeforeLate = completed.length;
  if (finishLate) {
    finishLate();
    await Promise.resolve();
    await Promise.resolve();
    assert.deepEqual(result, beforeLate, 'late stat mutated returned entries');
    assert.equal(requested.length, requestedBeforeLate, 'late stat started a new batch');
  }
  return { result, calls, requested, completed, completedBeforeLate, elapsed: now - 1000 };
}

const cases = [0, 1, 63, 64, 65, 127, 128, 129].map(n =>
  fixture(n, { mixed: true, reject: n > 5 ? 3 : null, salt: 17 }));
cases.push(
  fixture(65, { mixed: true, stall: 1 }),
  fixture(129, { mixed: true, stall: 2 }),
  fixture(131, { mixed: true, stall: 2 }),
  fixture(512, { mixed: true, reject: 63, purpose: 'archive' }),
  fixture(20_001),
);
const fixed = cases.length;
const fixedTraces = [];
for (const [i, c] of cases.entries()) {
  const observed = await trace(original, c);
  const expectedGroups = [];
  for (let start = 0; start < c.eligible.length; start += 64) {
    expectedGroups.push(c.eligible.slice(start, start + 64));
    if (c.stall === expectedGroups.length - 1) break;
  }
  assert.deepEqual(observed.requested, expectedGroups, `fixed groups ${i}`);
  assert.equal(observed.result.path, folder);
  assert.equal(observed.result.parent, '/root');
  if (c.stall !== null) {
    const names = new Set(observed.result.entries.map(entry => entry.name));
    assert.equal(observed.elapsed, HOST_BROWSE_LIMITS.readMs);
    assert.equal(observed.completed.length - observed.completedBeforeLate, 1);
    assert.equal(observed.result.truncated, true);
    assert(expectedGroups.at(-1).every(name => !names.has(name)));
  }
  fixedTraces.push(observed);
}
assert.deepEqual(fixedTraces[2].completed, fixedTraces[2].requested[0].slice().reverse());
const mixedTrace = fixedTraces[4].result.entries;
assert(mixedTrace.some(entry => entry.name === cases[4].eligible[0] && entry.kind === 'dir'));
assert(!mixedTrace.some(entry => entry.name === cases[4].rejected));
for (const [i, name] of cases[4].eligible.entries()) {
  const info = cases[4].stats.get(name);
  if (name !== cases[4].rejected && info.isFile()) {
    assert.deepEqual(mixedTrace.find(entry => entry.name === name), {
      name, path: posix.join(folder, name), kind: 'file', size: i * 29 + 17,
    });
  }
}
for (const at of [11, 12]) {
  assert.equal(fixedTraces[at].result.entries.length, HOST_BROWSE_LIMITS.shown);
  assert(fixedTraces[at].result.truncated);
}

const mutants = [
  ['take-63-advance-64', patch(source, ending, 'checks.slice(index, index + 63)'), 4],
  ['take-65-advance-64', patch(source, ending, 'checks.slice(index, index + 65)'), 4],
  ['expose-partial-timeout', patch(
    patch(source, 'if (infos === LATE) { late = true; break; }', 'if (infos === LATE) late = true;'),
    'const info = infos[at];', 'const info = (infos === LATE ? partialInfos(batch) : infos)[at];'), 10],
];
for (const [name, changed, i] of mutants) {
  const observed = await trace(bind(changed), cases[i]);
  if (name === 'expose-partial-timeout') assert.notDeepEqual(observed.result, fixedTraces[i].result);
  else assert.notDeepEqual(observed.requested, fixedTraces[i].requested);
  console.error(`mutant killed: ${name}`);
}

let state = Number(seed) >>> 0;
const random = limit => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * limit);
};
const prepared = Array.from({ length: 128 }, (_, i) => {
  const count = i % 4 === 0 ? 60 + random(80) : 1 + random(12);
  const stall = i % 7 === 0 ? Math.floor((count - 1) / 64) : null;
  return fixture(count, { mixed: i % 3 === 0, stall, reject: random(count), salt: random(1000) });
});
for (let i = 0; i < Number(count); i++) cases.push(prepared[random(prepared.length)]);
const expected = fixedTraces.concat(await Promise.all(prepared.map(c => trace(original, c))));
const expectedByFixture = new Map([...cases.slice(0, fixed), ...prepared].map((c, i) => [c, expected[i]]));

const inputs = [];
for (const [i, c] of cases.entries()) {
  let calls = 0;
  const baseline = expectedByFixture.get(c);
  const observed = await trace(port, c, index => {
    assert.equal(index, 64 * Math.floor(calls / 2), `JS index ${i}:${calls}`);
    calls++;
    inputs.push(index);
    return index + 64;
  });
  assert.deepEqual(observed, baseline, `JS host trace ${i}`);
  assert.equal(calls, baseline.requested.length * 2 - (c.stall === null ? 0 : 1));
}
const hostCalls = inputs.length;
inputs.push(0, 63, 64, 65, 127, 128, 129, 19_968, 20_000, (1n << 64n) - 65n);
for (let i = 0; i < Number(count); i++) inputs.push(random(HOST_BROWSE_LIMITS.readEntries));
const payload = inputs.join('\n') + '\n';

if (runner) {
  for (const lane of ['hand', 'port']) {
    const results = execFileSync(runner, [lane], { input: payload, encoding: 'utf8', maxBuffer: 8 << 20 })
      .trimEnd().split('\n');
    assert.equal(results.length, inputs.length);
    for (const [i, index] of inputs.entries()) {
      assert.equal(BigInt(results[i]), BigInt(index) + 64n, `${lane} batch end ${i}`);
    }
    let cursor = 0;
    for (const [i, c] of cases.entries()) {
      const result = await trace(port, c, index => {
        assert.equal(index, inputs[cursor], `${lane} call ${cursor}`);
        return Number(results[cursor++]);
      });
      assert.deepEqual(result, expectedByFixture.get(c), `${lane} host trace ${i}`);
    }
    assert.equal(cursor, hostCalls);
  }
}
console.error(`AKH ${copy ? 'copy' : 'git'} ${sourceSha}; limits ${limitsSha}; seed ${seed}; ${fixed} fixed + ${count} seeded host cases; ${hostCalls} host calls and ${inputs.length - hostCalls} scalar inputs; lanes ${runner ? 'JS, hand, port' : 'JS'}`);
process.stdout.write(payload);

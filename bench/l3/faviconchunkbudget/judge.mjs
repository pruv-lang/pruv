import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { setImmediate } from 'node:timers/promises';

const [source, ...runners] = process.argv.slice(2);
const program = readFileSync(source, 'utf8').replace(/^export /gm, '');
const addition = 'total += value.byteLength;';
assert.equal(program.split(addition).length, 2);
const adapted = program.replace(addition, 'total = project(total, value);');
function compile(body) {
  return new Function('project', stripTypeScriptTypes(body) + '\nreturn { readLimited, createFavicon };');
}

const original = compile(program)();
const port = compile(adapted);
const sum = (total, chunkBytes) => total + chunkBytes;
const projection = native => (total, value) => native(total, value.byteLength);
const web = 'https://fixture.invalid/icon';
const inline = 'data:image/png;base64,AQ==';

function response(fixture, log, label) {
  const { sizes, declared = null, type = 'Image/PNG; fixture=yes', noBody = false, ok = true } = fixture;
  // Vary the bytes by chunk and fill bytes outside each view with a distinct value.
  const chunks = sizes.map((item, i) => {
    const [size, prefix, suffix] = typeof item === 'number' ? [item, 0, 0] : item;
    const backing = new Uint8Array(prefix + size + suffix).fill(0xee);
    return backing.subarray(prefix, prefix + size).fill((i + 1) & 255);
  });
  let next = 0;
  return {
    ok,
    headers: { get(name) {
      log.push([label, 'header', name]);
      return name === 'content-length' ? declared : type;
    } },
    body: noBody ? null : { getReader() {
      log.push([label, 'acquire']);
      return {
        async read() {
          log.push([label, 'read']);
          return next < chunks.length ? { done: false, value: chunks[next++] } : { done: true };
        },
        async cancel() {
          log.push([label, 'cancel']);
          if (fixture.cancelRejects) throw new Error('synthetic cancellation failure');
        },
      };
    } },
  };
}

async function exercise({ readLimited, createFavicon }, fixture) {
  const log = [];
  const applied = [];
  const bytes = await readLimited(response(fixture, log, 'direct'));
  let releaseOld;
  const old = fixture.stale ? new Promise(resolve => { releaseOld = resolve; }) : null;
  let closed = false;
  const favicon = createFavicon({
    async fetchIcon(url, init) {
      assert.equal(url, web);
      assert.equal(init.credentials, 'omit');
      assert(init.signal instanceof AbortSignal);
      log.push(['update', 'fetch', url]);
      if (old) await old;
      return response(fixture, log, 'update');
    },
    isClosed() {
      log.push(['update', 'closed?', closed]);
      return closed;
    },
    apply(icon) { applied.push(icon); },
  });
  favicon.update([web]);
  if (fixture.close) closed = true;
  if (fixture.stale) {
    favicon.update([inline]);
    releaseOld();
  }
  // Scripted I/O resolves via microtasks. The next immediate observes every
  // continuation, including the host's void update promise and cancel catch.
  await setImmediate();
  if (fixture.repeat) {
    favicon.clear();
    favicon.update([web]);
    await setImmediate();
  }
  return { bytes: bytes && Buffer.from(bytes), log, applied };
}

const fixed = [
  { sizes: [8191] },
  { sizes: [8192] },
  { sizes: [8193] },
  { sizes: [4096, 4096, 1, 3], cancelRejects: true },
  { sizes: [8192, 0] },
  { sizes: [[8192, 2, 7]] },
  { sizes: [2], declared: '8193' },
  { sizes: [8193], declared: '1' },
  { sizes: [2], declared: 'not-a-number' },
  { sizes: [2], declared: '8192' },
  { sizes: [], noBody: true },
  { sizes: [0, 0] },
  { sizes: [4], stale: true },
  { sizes: [4], close: true },
  { sizes: [3], type: '', repeat: true },
  { sizes: [3], type: 'text/plain' },
  { sizes: [3], ok: false },
  { sizes: [] },
];
const fixedExpected = await Promise.all(fixed.map(fixture => exercise(original, fixture)));
const direct = index => fixedExpected[index].log.filter(([lane]) => lane === 'direct').map(([, op]) => op);
assert.equal(fixedExpected[0].bytes.length, 8191);
assert.equal(fixedExpected[1].bytes.length, 8192);
assert.deepEqual(direct(1), ['header', 'acquire', 'read', 'read']);
assert.equal(fixedExpected[2].bytes, null);
assert.deepEqual(direct(3), ['header', 'acquire', 'read', 'read', 'read', 'cancel']);
assert.deepEqual(direct(4), ['header', 'acquire', 'read', 'read', 'read']);
assert.deepEqual(fixedExpected[5].bytes, Buffer.alloc(8192, 1));
assert.deepEqual(direct(6), ['header']);
assert(!fixedExpected[6].log.some(([, op]) => op === 'acquire'));
assert.equal(fixedExpected[7].bytes, null);
assert.deepEqual(direct(10), ['header']);
assert.deepEqual(fixedExpected[11].bytes, Buffer.alloc(0));
assert.deepEqual(fixedExpected[12].applied, [inline]);
assert.deepEqual(fixedExpected[13].applied, []);
assert.deepEqual(fixedExpected[14].applied, ['data:image/x-icon;base64,AQEB', undefined, 'data:image/x-icon;base64,AQEB']);
assert.equal(fixedExpected[14].log.filter(([, op]) => op === 'fetch').length, 1);
for (const index of [6, 10, 17]) {
  await exercise(port(() => assert.fail('projected before receiving a chunk')), fixed[index]);
}

const mutants = [
  ['reject equality', adapted.replace('if (total > FAVICON_MAX_BYTES)', 'if (total >= FAVICON_MAX_BYTES)')],
  ['count backing storage', adapted.replace('total = project(total, value);', 'total = project(total, new Uint8Array(value.buffer));')],
  ['count only latest chunk', adapted.replace('total = project(total, value);', 'total = project(0, value);')],
  ['read past overflow', adapted.replace('void reader.cancel()', 'await reader.read(); void reader.cancel()')],
];
for (const [name, body] of mutants) {
  assert.notEqual(body, adapted, name);
  const mutant = compile(body)(projection(sum));
  const results = await Promise.all(fixed.map(fixture => exercise(mutant, fixture)));
  assert.notDeepEqual(results, fixedExpected, name);
}

const seed = 0x414b5a01;
let state = seed;
function pick(bound) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % bound;
}
const seeded = Array.from({ length: 20000 }, () => {
  const sizes = Array.from({ length: pick(5) }, () => [pick(48), pick(8), pick(8)]);
  if (pick(8) === 0) sizes.push([8192 + pick(3) - 1, pick(8), pick(8)]);
  return {
    sizes, declared: [null, '1', '8192', '8193', 'invalid'][pick(5)],
    noBody: pick(20) === 0, stale: pick(16) === 0, close: pick(12) === 0,
  };
});

const cases = [...fixed, ...seeded];
const expected = [];
const pairs = new Map();
const recording = port(projection((total, chunkBytes) => {
  assert(Number.isSafeInteger(total) && total >= 0 && total <= 8192);
  assert(Number.isSafeInteger(chunkBytes) && chunkBytes >= 0);
  pairs.set(`${total} ${chunkBytes}`, sum(total, chunkBytes));
  return sum(total, chunkBytes);
}));
for (const [index, test] of cases.entries()) {
  expected.push(index < fixed.length ? fixedExpected[index] : await exercise(original, test));
  assert.deepEqual(await exercise(recording, test), expected[index], `adapter case ${index}`);
}

const input = [...pairs.keys()].join('\n') + '\n';
for (const [lane, runner] of runners.entries()) {
  const output = execFileSync(runner, { input, encoding: 'utf8' }).trimEnd().split('\n');
  assert.deepEqual(output, [...pairs.values()].map(String), `scalar lane ${lane}`);
  const outputs = new Map([...pairs.keys()].map((key, index) => [key, Number(output[index])]));
  const replay = port(projection((total, chunkBytes) => {
    const key = `${total} ${chunkBytes}`;
    assert(outputs.has(key), `unexpected projection ${key}`);
    return outputs.get(key);
  }));
  for (const [index, test] of cases.entries()) {
    assert.deepEqual(await exercise(replay, test), expected[index], `lane ${lane} case ${index}`);
  }
}
console.log(`AKZ seed=0x${seed.toString(16)} fixed=${fixed.length} seeded=${seeded.length} scalar_pairs=${pairs.size} lanes=${runners.length} mutants=4/4`);

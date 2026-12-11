import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, executable, seedText, countText] = process.argv.slice(2);
const revision = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const path = 'src/web/bridge-files.ts';
const digest = '7b7313223ebda10a267e0de03dfcffc02ded42a63b978fc8cd74f3728e98d1a9';
const sha256 = value => createHash('sha256').update(value).digest('hex');
const bytes = copy ? readFileSync(join(copy, path)) : execFileSync('git', [
  '-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'), 'show', revision + ':' + path,
]);
assert.equal(sha256(bytes), digest);
const source = bytes.toString().split('\n').slice(85, 120).join('\n');
assert.ok(source.startsWith('async function uploadChunks<R>'));
const code = stripTypeScriptTypes(source);
const chunkLine = '    const chunk = ';
const original = code.split('\n').find(line => line.startsWith(chunkLine)).slice(chunkLine.length).trimEnd();
const scalar = new Function('started', `return ${original}`);
const withCandidate = code.replace(chunkLine + original, chunkLine + 'choose(started);');
assert.notEqual(withCandidate, code);
const resumeLine = 'started.received === file.size ? file.size : 0';
assert.ok(withCandidate.includes(resumeLine));
const withPartialResume = withCandidate.replace(resumeLine, 'started.received ?? 0');

const lo = 65_536;
const hi = 8_388_608;
const fallback = 1_048_576;
const i64Edge = 2 ** 63;

function candidate(started) {
  const wire = Number(started.chunkSize);
  if (Number.isNaN(wire)) return 0n;
  // An integer outside i64, infinity and a fractional wire value keep
  // the exact original JS calculation at this boundary.
  if (!Number.isInteger(wire) || wire < -i64Edge || wire >= i64Edge) return undefined;
  return BigInt(wire);
}

async function trace(fixture, program, choose = scalar) {
  const { size, started, acknowledgements = [], failAt, cleanup = false } = fixture;
  const calls = [];
  let puts = 0;
  const okay = data => ({ ok: true, json: async () => data });
  const commit = { id: 'committed' };
  const mutateFetch = async (url, request) => {
    calls.push(['fetch', request.method, url, request.body?.size ?? request.body ?? null]);
    if (url === '/lair/web/upload' && request.method === 'POST') {
      return okay({ uploadId: 'synthetic', ...started });
    }
    if (request.method === 'PUT') {
      assert.ok(puts < 16, 'fixture failed to make progress');
      const put = puts++;
      const { start, size: sent } = request.body;
      assert.equal(url, `/lair/web/upload/synthetic?offset=${start}`);
      if (put === failAt) return { ok: false };
      return okay({ received: acknowledgements[put] ?? start + sent });
    }
    if (url === '/lair/web/upload/synthetic/commit' && request.method === 'POST') return okay(commit);
    if (url === '/lair/web/upload/synthetic' && request.method === 'DELETE') return okay(null);
    throw new Error(`unexpected request ${request.method} ${url}`);
  };
  const file = {
    size,
    slice(start, end) {
      const actual = Math.max(0, Math.min(size, Math.trunc(end)) - Math.min(size, Math.trunc(start)));
      calls.push(['slice', start, end, actual]);
      return { start, size: actual };
    },
  };
  class WebUiError extends Error {}
  const upload = new Function('mutateFetch', 'refusalOf', 't', 'WebUiError', 'choose',
    `${program}\nreturn uploadChunks;`)(mutateFetch, async () => null, key => key, WebUiError, choose);
  try {
    const result = await upload(file, { size }, value => value === commit, 'commit-failed',
      cleanup, sent => calls.push(['progress', sent]));
    return { calls, result };
  } catch (error) {
    if (!(error instanceof WebUiError)) throw error;
    return { calls, error: error.message };
  }
}

const values = [
  undefined, 0, -0, -1, 'not a number', '65537', lo - 1, lo, lo + 1,
  fallback - 1, fallback, fallback + 1, 3_000_000, hi - 1, hi, hi + 1,
  lo + 0.75, hi - 0.75, -Infinity, Infinity, -i64Edge, i64Edge,
];
const sizeWitnesses = values.map(chunkSize => ({
  name: `wire:${Object.is(chunkSize, -0) ? '-0' : String(chunkSize)}`,
  size: hi + 1,
  // Use an explicit acknowledgement to keep each policy fixture to one PUT.
  acknowledgements: [hi + 1],
  started: chunkSize === undefined ? {} : { chunkSize },
}));
const fixture = (name, size, rest = {}) => ({ name, size, started: { chunkSize: lo }, ...rest });
const flowWitnesses = [
  fixture('exact-multiple', 2 * lo),
  fixture('one-byte-tail', 2 * lo + 1),
  fixture('empty', 0),
  fixture('matching-received', lo, { started: { chunkSize: lo, received: lo } }),
  fixture('partial-initial-received', lo + 1, { started: { chunkSize: lo, received: 5 } }),
  fixture('partial-put-ack', 2 * lo, { acknowledgements: [9] }),
  fixture('failed-second-put', 2 * lo + 1, { failAt: 1, cleanup: true }),
];
const witnesses = [...sizeWitnesses, ...flowWitnesses];
const expectedTraces = await Promise.all(witnesses.map(item => trace(item, code)));
const callsOf = (name, kind) => expectedTraces[witnesses.findIndex(item => item.name === name)]
  .calls.filter(call => call[0] === kind);
const offsets = name => callsOf(name, 'fetch').filter(([, method]) => method === 'PUT')
  .map(([, , url]) => Number(new URL(url, 'http://synthetic').searchParams.get('offset')));
const commitCount = name => callsOf(name, 'fetch').filter(([, , url]) => url.endsWith('/commit')).length;

for (const item of sizeWitnesses) {
  const end = scalar(item.started);
  assert.deepEqual(callsOf(item.name, 'slice'), [['slice', 0, end, Math.trunc(end)]]);
  assert.deepEqual(callsOf(item.name, 'progress'), [['progress', item.size]]);
}
assert.deepEqual(offsets('exact-multiple'), [0, lo]);
assert.deepEqual(callsOf('one-byte-tail', 'slice').at(-1), ['slice', 2 * lo, 3 * lo, 1]);
assert.deepEqual(offsets('empty'), []);
assert.deepEqual(offsets('matching-received'), []);
assert.deepEqual(offsets('partial-initial-received'), [0, lo]);
assert.deepEqual(offsets('partial-put-ack'), [0, 9, lo + 9]);
assert.deepEqual(callsOf('partial-put-ack', 'progress'), [['progress', 9], ['progress', lo + 9], ['progress', 2 * lo]]);
assert.deepEqual(offsets('failed-second-put'), [0, lo]);
assert.deepEqual(callsOf('failed-second-put', 'progress'), [['progress', lo]]);
assert.equal(expectedTraces.at(-1).error, 'web.files.uploadInterrupted');
assert.equal(callsOf('failed-second-put', 'fetch').at(-1)[1], 'DELETE');
for (const item of witnesses) assert.equal(commitCount(item.name), item.failAt === undefined ? 1 : 0);

for (const [name, witness, program, choose] of [
  ['clamp-before-default', 'wire:0', withCandidate, started => Math.min(hi, Math.max(lo, Number(started.chunkSize))) || fallback],
  ['wrong-upper-cap', `wire:${hi + 1}`, withCandidate, started => Math.min(hi + 1, Math.max(lo, Number(started.chunkSize) || fallback))],
  ['accept-partial-initial-offset', 'partial-initial-received', withPartialResume, scalar],
]) {
  const i = witnesses.findIndex(item => item.name === witness);
  assert.notDeepEqual(await trace(witnesses[i], program, choose), expectedTraces[i], name);
  console.error(`killed ${name} in ${witness}`);
}

let seed = Number(seedText);
const count = Number(countText);
assert.ok(Number.isInteger(seed) && seed > 0 && seed <= 0xffffffff);
assert.ok(Number.isInteger(count) && count >= 20_000);
function next() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}
const fixed = [...new Set(values.map(chunkSize => candidate({ chunkSize })).filter(value => value !== undefined)),
  -(1n << 63n) + 1n, (1n << 63n) - 1n];
const random = Array.from({ length: count }, () => {
  const tag = next() % 8;
  if (tag === 0) return 0n;
  if (tag <= 2) return BigInt.asIntN(64, BigInt(next()) << 32n | BigInt(next()));
  if (tag === 3) return BigInt(lo + next() % 257 - 128);
  if (tag === 4) return BigInt(hi + next() % 257 - 128);
  return BigInt(1 + next() % (hi * 2));
});
const cases = [...fixed, ...random];
const payload = cases.join('\n') + '\n';
const expected = cases.map(value => String(scalar({ chunkSize: value })));
console.error(`oracle ${digest}; fixtures ${sha256(JSON.stringify({ payload, expected, expectedTraces }))}; seed ${seedText}`);
if (executable) {
  for (const lane of ['hand', 'port']) {
    const actual = execFileSync(executable, [lane], { input: payload, encoding: 'utf8', maxBuffer: 8 << 20 })
      .trimEnd().split('\n');
    assert.equal(actual.length, cases.length, lane);
    for (const [i, value] of actual.entries()) assert.equal(value, expected[i], `${lane}, scalar row ${i}`);
    const outputs = new Map(cases.map((value, i) => [value, Number(actual[i])]));
    const choose = started => {
      const input = candidate(started);
      if (input === undefined) return scalar(started);
      assert.ok(outputs.has(input), String(input));
      return outputs.get(input);
    };
    const traces = await Promise.all(witnesses.map(item => trace(item, withCandidate, choose)));
    for (const [i, actualTrace] of traces.entries()) assert.deepEqual(actualTrace, expectedTraces[i], witnesses[i].name);
    console.error(`${lane}: ${cases.length} scalar results and ${witnesses.length} upload traces, zero differences`);
  }
}
process.stdout.write(payload);

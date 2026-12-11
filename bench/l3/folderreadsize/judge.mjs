import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { constants, readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, executable, seedText, countText] = process.argv.slice(2);
const revision = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const path = 'src/backend/transfer/folder.ts';
const digest = '111bc55ca1dd72fc21ea67da5df6807a10451f04187d8105438bf80124557f98';
const sha256 = value => createHash('sha256').update(value).digest('hex');
const bytes = copy ? readFileSync(join(copy, path)) : execFileSync('git', [
  '-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'), 'show', revision + ':' + path,
]);
assert.equal(sha256(bytes), digest);
const source = bytes.toString().split('\n');
const declaration = name => {
  const line = source.find(row => row.startsWith(name));
  assert.ok(line, name);
  return line;
};
const code = stripTypeScriptTypes([
  declaration('const CHUNK ='), declaration('const cancelled ='),
  ...source.slice(125, 128), ...source.slice(133, 165),
].join('\n')).replace('export async function', 'async function');
const expression = 'Math.min(CHUNK, blob.bytes - done)';
assert.ok(code.includes(expression));
const CHUNK = new Function(declaration('const CHUNK =') + 'return CHUNK;')();
const original = new Function('CHUNK', 'blob', 'done', 'return ' + expression);
const scalar = (total, done) => original(CHUNK, { bytes: total }, done);
const candidate = code.replace(expression, 'choose(blob.bytes, done)');

function contents(size, salt) {
  const pattern = Buffer.from(Array.from({ length: 251 }, (_, i) => (i * 13 + salt) % 256));
  return Buffer.alloc(size, pattern);
}

async function trace(fixture, program, choose) {
  const calls = [];
  const writes = [];
  const signal = { aborted: false };
  let archive = Buffer.alloc(0);
  let renders = 0;
  const blobs = fixture.files.map(({ total }, i) => ({
    abs: String(i), blob: { bytes: total, sha256: '0'.repeat(64) },
  }));
  const render = () => {
    renders++;
    calls.push(['render', renders]);
    return Buffer.from(blobs.map(({ blob }) => blob.sha256).join('|') +
      '\n' + (fixture.badHeader && renders === 2 ? '!' : ''));
  };
  const open = async (path, flags, mode) => {
    calls.push(['open', path, flags, mode]);
    const close = async () => { calls.push(['close', path]); };
    if (path === 'archive') return {
      close,
      async write(buffer, offset, requested, position) {
        const actual = Math.min(requested, fixture.writeLimit ?? requested);
        const chunk = Buffer.from(buffer.subarray(offset, offset + actual));
        if (position + actual > archive.length) {
          const grown = Buffer.alloc(position + actual);
          archive.copy(grown);
          archive = grown;
        }
        chunk.copy(archive, position);
        writes.push(chunk);
        calls.push(['write', offset, requested, position, actual]);
        return { bytesWritten: actual };
      },
    };
    const item = fixture.files[Number(path)];
    let reads = 0;
    return {
      close,
      async stat() {
        calls.push(['stat', path]);
        return { isFile: () => !item.notFile, size: item.size ?? item.data.length };
      },
      async read(buffer, offset, requested, position) {
        assert.ok(reads < 20, 'fixture exceeded expected read count');
        const allowed = item.readLimits?.[reads++] ?? requested;
        const actual = Math.max(0, Math.trunc(Math.min(requested, item.data.length - position, allowed)));
        item.data.copy(buffer, offset, position, position + actual);
        calls.push(['read', path, offset, requested, position, actual]);
        if (item.abortAfterRead) signal.aborted = true;
        return { bytesRead: actual };
      },
    };
  };
  const run = new Function('open', 'constants', 'createHash', 'choose', program + '\nreturn writeFolderBlobs;');
  let error;
  try {
    await run(open, constants, createHash, choose)('archive', blobs, render, signal);
  } catch (reason) {
    if (!['missing-file', 'cancelled', 'transfer-invalid-header'].includes(reason.message)) throw reason;
    error = reason.message;
  }
  return { calls, archive, writes, digests: blobs.map(({ blob }) => blob.sha256), error };
}

const file = (total, size = total, extra = {}) => ({ total, data: contents(size, total % 251), ...extra });
const witnesses = [
  { name: 'empty-archive', files: [] },
  { name: 'empty-file', files: [file(0)] },
  { name: 'one', files: [file(1)], lengths: [1] },
  { name: 'chunk-minus-one', files: [file(CHUNK - 1)], lengths: [CHUNK - 1] },
  { name: 'chunk', files: [file(CHUNK)], lengths: [CHUNK] },
  { name: 'chunk-plus-one', files: [file(CHUNK + 1)], lengths: [CHUNK, 1] },
  { name: 'multiple-files', files: [file(2 * CHUNK + 7), file(2), file(0)], lengths: [CHUNK, CHUNK, 7, 2] },
  { name: 'declared-prefix', files: [file(3, 9)], lengths: [3] },
  { name: 'short-read-and-write', files: [file(12, 16, { readLimits: [3, 2] })], writeLimit: 17, lengths: [12, 9, 7] },
  { name: 'zero-after-progress', files: [file(12, 14, { readLimits: [3, 0] })], error: 'missing-file' },
  { name: 'cancel-between-reads', files: [file(12, 14, { readLimits: [3], abortAfterRead: true }), file(1)], error: 'cancelled' },
  { name: 'short-stat', files: [file(4, 3)], error: 'missing-file' },
  { name: 'non-file-stat', files: [file(4, 4, { notFile: true })], error: 'missing-file' },
  { name: 'bad-header-length', files: [file(2)], badHeader: true, error: 'transfer-invalid-header' },
  { name: 'fractional-js-fallback', files: [file(1.5, 4)], error: 'missing-file', lengths: [1.5, 0.5] },
  { name: 'unsafe-integer-js-fallback', files: [
    file(Number.MAX_SAFE_INTEGER + 1, 3, { size: Infinity, readLimits: [3, 0] }),
  ], error: 'missing-file', lengths: [CHUNK, CHUNK] },
];

const expected = [];
const pairs = [];
for (const fixture of witnesses) {
  const result = await trace(fixture, code);
  const reads = result.calls.filter(([event]) => event === 'read');
  assert.equal(result.error, fixture.error, fixture.name);
  if (fixture.lengths) assert.deepEqual(reads.map(row => row[3]), fixture.lengths, fixture.name);
  assert.deepEqual(result.calls.filter(row => row[0] === 'close').map(row => row[1]),
    [...result.calls.filter(row => row[0] === 'open').slice(1).map(row => row[1]), 'archive']);
  if (!result.error) {
    const prefixes = fixture.files.map(item => item.data.subarray(0, item.total));
    const digests = prefixes.map(sha256);
    assert.deepEqual(result.digests, digests);
    assert.deepEqual(result.archive, Buffer.concat([Buffer.from(digests.join('|') + '\n'), ...prefixes]));
  }
  for (const [, id, , , done] of reads) {
    const total = fixture.files[Number(id)].total;
    if (Number.isSafeInteger(total) && Number.isSafeInteger(done)) pairs.push([total, done]);
  }
  expected.push(result);
}
assert.deepEqual(expected[8].calls.filter(row => row[0] === 'read').map(row => row[4]), [0, 3, 5]);
assert.deepEqual(expected[10].calls.filter(row => row[0] === 'read').map(row => row[4]), [0]);

const mutants = [
  ['always-chunk', 'declared-prefix', code.replace(expression, 'CHUNK')],
  ['advance-requested-on-short-read', 'short-read-and-write', code.replace('done += bytesRead', 'done += ' + expression)],
  ['extra-tail-byte', 'declared-prefix', code.replace(expression, expression + ' + 1')],
];
for (const [name, witness, program] of mutants) {
  const i = witnesses.findIndex(item => item.name === witness);
  assert.notDeepEqual(await trace(witnesses[i], program), expected[i], name);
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
// Virtual extents only: sample cursor positions up to the largest exact JS count.
pairs.push([Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER - 1]);
for (let i = 0; i < count; i++) {
  const remaining = [1, CHUNK - 1, CHUNK, CHUNK + 1, 1 + next() % (2 * CHUNK)][i % 5];
  const done = (next() % (1 << 21)) * 2 ** 32 + next();
  pairs.push([Math.min(Number.MAX_SAFE_INTEGER, done + remaining), done]);
}
const payload = pairs.map(pair => pair.join(' ')).join('\n') + '\n';
const sizes = pairs.map(pair => String(scalar(...pair)));
const fixtureHash = createHash('sha256').update(payload).update(sizes.join('\n'));
for (const { archive, writes, ...result } of expected) {
  const calls = result.calls.map(call => {
    if (call[0] !== 'open' || call[1] === 'archive') return call;
    const [, path, flags, mode] = call;
    assert.equal(flags, constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0));
    return ['open', path, 'readonly-no-follow-if-supported', mode];
  });
  fixtureHash.update(JSON.stringify({ ...result, calls })).update(archive);
  for (const write of writes) fixtureHash.update(write);
}
console.error(`oracle ${digest}; fixtures ${fixtureHash.digest('hex')}; seed ${seedText}; ${pairs.length} scalar cases; ${witnesses.length} archives`);
if (executable) {
  for (const lane of ['hand', 'port']) {
    const actual = execFileSync(executable, [lane], { input: payload, encoding: 'utf8', maxBuffer: 8 << 20 })
      .trimEnd().split('\n');
    assert.equal(actual.length, sizes.length, lane);
    const outputs = new Map();
    for (const [i, value] of actual.entries()) {
      assert.equal(value, sizes[i], `${lane}, scalar row ${i}`);
      outputs.set(pairs[i].join(' '), Number(value));
    }
    const choose = (total, done) => {
      if (!Number.isSafeInteger(total) || !Number.isSafeInteger(done) || done < 0 || done >= total) return scalar(total, done);
      const value = outputs.get(`${total} ${done}`);
      assert.notEqual(value, undefined, 'unprepared read pair');
      return value;
    };
    for (const [i, fixture] of witnesses.entries()) {
      assert.deepEqual(await trace(fixture, candidate, choose), expected[i], fixture.name);
    }
    console.error(`${lane}: ${pairs.length} scalar results and ${witnesses.length} archive traces, zero differences`);
  }
}
process.stdout.write(payload);

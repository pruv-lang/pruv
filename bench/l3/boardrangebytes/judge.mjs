import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { constants, readFileSync } from 'node:fs';
import { lstat, mkdir, mkdtemp, open, rm, stat, writeFile } from 'node:fs/promises';
import { stripTypeScriptTypes } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { Readable } from 'node:stream';

const pin = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const [mode, location, seed, count, ...runners] = process.argv.slice(2);
assert(['git', 'copy'].includes(mode));
function source(path, expected) {
  const blob = mode === 'git'
    ? execFileSync('git', ['-C', location, 'show', `${pin}:${path}`])
    : readFileSync(join(location, path));
  assert.equal(createHash('sha256').update(blob).digest('hex'), expected, path);
  return blob.toString();
}

const sha256 = '244892dd996919418fb241a5925a6670ee3cc9b5201acdf0dded242f30d4e2d6';
const board = source('src/desktop/board.ts', sha256);
const variants = source('src/shared/board-video.ts', '8f1d86309eed630da106bbca8a0132f253d535f9f7afc92b4c1c12571b0c4fa0');
const capture = source('src/desktop/board-capture-ipc.ts', 'acd5c0d3a78b3753c26bb71c2321776e63c5b0f283972a593b5f23b9f9e2dd38');
const program = board.match(/^const SCHEME = [\s\S]*?^export function registerBoardProtocol[\s\S]*?^}/m)[0]
  .replace(/^export /gm, '');
const table = variants.match(/^export const BOARD_FILE_VARIANTS = [\s\S]*?^} as const;/m)[0];
const idRules = capture.match(/^export const CARD_ID = .*\nexport const VERSION_MAX = .*$/m)[0];
const dependencies = [table, idRules].join('\n').replace(/^export /gm, '');

const oldLength = 'size ? end - start + 1 : 0';
assert.equal(program.split(oldLength).length, 2);
const adapted = program.replace(oldLength, 'size ? lengthOf(start, end) : 0');
function register(body, root, lengthOf) {
  const js = stripTypeScriptTypes(`${dependencies}\n${body}`);
  const install = new Function('protocol', 'constants', 'lstat', 'open', 'join', 'Readable',
    'lengthOf', js + '\nreturn registerBoardProtocol;');
  let handler;
  const protocol = { handle(scheme, callback) {
    assert.equal(scheme, 'lair-board');
    assert.equal(handler, undefined);
    handler = callback;
  } };
  install(protocol, constants, lstat, open, join, Readable, lengthOf)(root);
  assert.equal(typeof handler, 'function');
  return handler;
}
function inclusive(start, end, call, max = Number.MAX_SAFE_INTEGER) {
  if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) ||
      start < 0 || end < start || end - start >= max) return end - start + 1;
  return call(start, end);
}
const never = () => assert.fail('invalid native call');
assert.equal(inclusive(0, Number.MAX_SAFE_INTEGER, never), Number.MAX_SAFE_INTEGER + 1);
assert.equal(inclusive(2 ** 53, 2 ** 53, never), 1);
assert.equal(inclusive(0.5, 3, never), 3.5);
assert.equal(inclusive(-1, 0, never), 2);
assert.equal(inclusive(5, 2, never), -2);
assert.equal(inclusive(2, 10, never, 8), 9);
assert.equal(inclusive(2, 9, (a, b) => b - a + 1, 8), 8);

const id = '644b1c32-dead-4bad-add0-192030405060';
const sizes = [0, 1, 2, 5, 8, 17, 31, 64, 127, 255, 511];
async function makeFiles(root) {
  const directory = join(root, 'boards', id);
  await mkdir(directory, { recursive: true });
  return Promise.all(sizes.map(async (size, i) => {
    const version = i + 1;
    const data = Buffer.from(Array.from({ length: size }, (_, j) => (53 * j + size) & 255));
    const file = join(directory, `${version}-clip.webm`);
    await writeFile(file, data);
    const info = await stat(file);
    assert.equal(info.size, size);
    return { data, tag: `"${size}-${Math.trunc(info.mtimeMs)}"`, url: `lair-board://c/${id}/${version}/clip-webm` };
  }));
}
function witness(file, label, range, status, from = 0, until = file.data.length, extra = {}) {
  const headers = range === undefined ? {} : { range };
  if (extra.ifRange !== undefined) headers['if-range'] = extra.ifRange;
  return { label, file, status, from, until, headers, method: extra.method ?? 'GET' };
}
async function exercise(handler, fixture) {
  const response = await handler(new Request(fixture.file.url, { method: fixture.method, headers: fixture.headers }));
  return {
    status: response.status,
    headers: Object.fromEntries(response.headers),
    bytes: Buffer.from(await response.arrayBuffer()),
  };
}
function expected(fixture) {
  const { file, status, from, until } = fixture;
  const size = file.data.length;
  if (status === 405) {
    return { status, headers: { 'cache-control': 'no-store' }, bytes: Buffer.alloc(0) };
  }
  const common = { 'accept-ranges': 'bytes', 'access-control-allow-origin': '*' };
  if (status === 416) {
    return { status, headers: { ...common, 'cache-control': 'no-store', 'content-range': `bytes */${size}` },
      bytes: Buffer.alloc(0) };
  }
  const bytes = file.data.subarray(from, until);
  const headers = { ...common, 'cache-control': 'max-age=31536000, immutable', 'content-type': 'video/webm',
    'content-length': String(bytes.length), etag: file.tag };
  if (status === 206) headers['content-range'] = `bytes ${from}-${until - 1}/${size}`;
  return { status, headers, bytes };
}
function match(actual, want, label) {
  assert.deepEqual(actual, want, label);
  if (actual.status === 200 || actual.status === 206) {
    assert.equal(actual.headers['content-length'], String(actual.bytes.length), label);
  }
}

async function judge(root) {
  const files = await makeFiles(root);
  const [empty, single, , , sample] = files;
  const fixed = [
    witness(empty, 'empty full', undefined, 200),
    witness(empty, 'empty ranged', 'bytes=0-', 416),
    witness(single, 'one-byte file', undefined, 200),
    witness(sample, 'first byte', 'bytes=0-0', 206, 0, 1),
    witness(sample, 'last byte', 'bytes=7-7', 206, 7, 8),
    witness(sample, 'single middle byte', 'bytes=4-4', 206, 4, 5),
    witness(sample, 'middle range', 'bytes=2-4', 206, 2, 5),
    witness(sample, 'open ended', 'bytes=3-', 206, 3, 8),
    witness(sample, 'suffix exceeds file', 'bytes=-27', 206),
    witness(sample, 'end past EOF', 'bytes=6-99', 206, 6, 8),
    witness(sample, 'reversed', 'bytes=4-3', 416),
    witness(sample, 'out of bounds', 'bytes=8-', 416),
    witness(sample, 'zero suffix', 'bytes=-0', 416),
    witness(sample, 'malformed range', 'bytes=0-1,3-4', 200),
    witness(sample, 'matching If-Range', 'bytes=1-2', 206, 1, 3, { ifRange: sample.tag }),
    witness(sample, 'stale If-Range', 'bytes=1-2', 200, 0, 8, { ifRange: '"stale"' }),
    witness(sample, 'positive full GET', undefined, 200),
    witness(sample, 'wrong method', undefined, 405, 0, 0, { method: 'POST' }),
  ];

  let state = Number(seed) >>> 0;
  function pick(n) {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return (state >>> 0) % n;
  }
  const cases = fixed.concat(Array.from({ length: Number(count) }, (_, i) => {
    const file = files[1 + pick(files.length - 1)];
    const size = file.data.length;
    const from = pick(size);
    const until = from + 1 + pick(size - from);
    const suffix = size + pick(size + 1);
    const range = `bytes=${from}-${until - 1}`;
    const label = `seeded case ${i}`;
    switch (pick(9)) {
      case 0: return witness(file, label, range, 206, from, until);
      case 1: return witness(file, label, `bytes=${from}-`, 206, from);
      case 2: return witness(file, label, `bytes=-${suffix}`, 206);
      case 3: return witness(file, label, `bytes=${size + pick(size)}-`, 416);
      case 4: return witness(file, label, range, 200, 0, size, { ifRange: '"stale"' });
      case 5: return witness(file, label, range, 206, from, until, { ifRange: file.tag });
      case 6: return witness(file, label, undefined, 200);
      case 7: return witness(file, label, `bytes=-${size - from}`, 206, from);
      case 8: return witness(file, label, `bytes=${from}-${size + pick(size)}`, 206, from);
    }
  }));

  const original = register(program, root);
  const oracle = [];
  for (const fixture of cases) {
    const response = await exercise(original, fixture);
    match(response, expected(fixture), fixture.label);
    oracle.push(response);
  }

  const pairs = [];
  const traced = register(adapted, root, (start, end) => inclusive(start, end, (a, b) => {
    pairs.push([a, b]);
    return b - a + 1;
  }));
  for (const [i, fixture] of cases.entries()) {
    match(await exercise(traced, fixture), oracle[i], fixture.label);
  }

  const max = (1n << 64n) - 1n;
  const width = [[0n, 0n], [max, max], [0n, max - 1n], [1n, max]];
  const input = [...pairs, ...width].map(pair => pair.join(' ')).join('\n') + '\n';
  for (const [i, runner] of runners.entries()) {
    const outputs = execFileSync(runner, { input, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 }).trim().split('\n');
    assert.equal(outputs.length, pairs.length + width.length);
    width.forEach(([a, b], j) => assert.equal(BigInt(outputs[pairs.length + j]), b - a + 1n));
    let cursor = 0;
    const port = register(adapted, root, (start, end) => inclusive(start, end, (a, b) => {
      assert.deepEqual([a, b], pairs[cursor], `scalar arguments ${cursor}`);
      const value = Number(outputs[cursor++]);
      assert.equal(value, b - a + 1, `scalar result ${cursor}`);
      return value;
    }));
    for (const [j, fixture] of cases.entries()) {
      match(await exercise(port, fixture), oracle[j], fixture.label);
    }
    assert.equal(cursor, pairs.length);
    console.log(`${['hand', 'rust', 'llvm'][i]}: ${cases.length} full responses, ${cursor} projections, ${width.length} native-width cases`);
  }

  for (const [name, replacement, index] of [
    ['missing inclusive byte', 'size ? end - start : 0', 3],
    ['total file size for partial response', 'size', 6],
    ['charging one byte for an empty full response', 'size ? end - start + 1 : 1', 0],
  ]) {
    const mutant = register(program.replace(oldLength, replacement), root);
    const result = await exercise(mutant, fixed[index]);
    assert.equal(result.status, oracle[index].status, name);
    assert.deepEqual(result.bytes, oracle[index].bytes, name);
    assert.notEqual(result.headers['content-length'], oracle[index].headers['content-length'], name);
    console.log(`Killed ${name} with ${fixed[index].label}`);
  }
  console.log(`Verified full SHA-256 ${sha256} (${mode}); seed ${seed}; ${fixed.length} fixed + ${count} seeded`);
}

const root = await mkdtemp(join(tmpdir(), 'pruv-boardrangebytes-oracle-'));
try {
  await judge(root);
} finally {
  await rm(root, { recursive: true });
}

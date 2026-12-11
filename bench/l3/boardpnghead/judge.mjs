import assert from 'node:assert/strict';
import { constants, readFileSync } from 'node:fs';
import { isAbsolute } from 'node:path';

const [loaderPath, contractsPath] = process.argv.slice(2);
const lines = readFileSync(loaderPath, 'utf8').split('\n');
const limit = readFileSync(contractsPath, 'utf8').split('\n')[147].replace('export ', '');
const signature = lines.slice(10, 13).join('\n');
const body = lines.slice(14, 26).join('\n')
  .replace(/^export async function readBoardImageFile.*\{$/m, 'async function readBoardImageFile(value) {')
  .replace('(): WireError =>', '() =>');

function edit(source, from, to) {
  assert.equal(source.split(from).length, 2);
  return source.replace(from, to);
}

class WireError extends Error {}
function compile(code) {
  return new Function('open', 'constants', 'isAbsolute', 'WireError', 'wire',
    [limit, signature, code, 'return readBoardImageFile;'].join('\n'));
}

const makeOracle = compile(body);
const mutants = [
  ['drop-post-read-size', compile(edit(body,
    'data.byteLength < PNG_HEAD_BYTES || data.byteLength > BOARD_IMAGE_MAX_BYTES || ', ''))],
  ['seven-signature-bytes', compile(edit(body,
    'data.subarray(0, PNG_SIGNATURE.length).equals(PNG_SIGNATURE)',
    'data.subarray(0, 7).equals(PNG_SIGNATURE.subarray(0, 7))'))],
  ['little-endian', compile(body.replaceAll('readUInt32BE', 'readUInt32LE'))],
];

const max = 40 * 1024 * 1024;
const magic = Buffer.from('89504e470d0a1a0a', 'hex');
const reused = new Map([max, max + 1].map((len) => [len, Buffer.alloc(len + 9).subarray(9)]));
const cases = [];
function add(name, length, width, height, corrupt = -1, junk = 0xa5) {
  const head = Buffer.alloc(24, junk);
  magic.copy(head);
  head.writeUInt32BE(width, 16);
  head.writeUInt32BE(height, 20);
  if (corrupt >= 0) head[corrupt] ^= 0x80;
  cases.push([name, length, head.subarray(0, Math.min(length, 24))]);
}

for (const length of [0, 7, 8, 23, 24, 25, max, max + 1]) {
  add('length-' + length, length, 0x12345678, 0x90abcdef);
}
add('zero-max', 24, 0, 0xffffffff);
add('top-bit-zero', 24, 0x80000000, 0);
for (let index = 0; index < magic.length; index++) {
  add('signature-' + index, 24, 3, 9, index);
}
const fixed = cases.length;

let state = 0x41a90c21;
function random() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}

for (let index = 0; index < 20000; index++) {
  const length = random() % 61;
  const corrupt = random() % 4 === 0 ? random() % 8 : -1;
  add('seed-' + index, length, random(), random(), corrupt, random() & 255);
}

async function invoke(factory, data, ordinal) {
  const calls = [];
  const path = '/synthetic.png';
  const open = async (loadedPath, flags) => {
    assert.equal(loadedPath, path);
    assert.equal(flags, constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0));
    calls.push('open');
    return {
      async stat() {
        calls.push('stat');
        return { size: 24, isFile: () => true };
      },
      async readFile() {
        calls.push('read');
        return data;
      },
      async close() {
        calls.push('close');
        if (ordinal % 3 === 0) throw new Error('fake close failure');
      },
    };
  };
  let result;
  try {
    result = await factory(open, constants, isAbsolute, WireError, (key) => key)(path);
  } catch (error) {
    assert.deepEqual(calls, ['open', 'stat', 'read', 'close']);
    return [error.constructor.name, error.message];
  }
  assert.deepEqual(calls, ['open', 'stat', 'read', 'close']);
  assert.equal(result.original.constructor, Uint8Array);
  assert.equal(result.original.buffer, data.buffer);
  assert.equal(result.original.byteOffset, data.byteOffset);
  assert.equal(result.original.byteLength, data.byteLength);
  const originalByte = data[0];
  result.original[0] ^= 0xff;
  assert.equal(data[0], originalByte ^ 0xff);
  data[0] = originalByte;
  return [result.pxW, result.pxH];
}

const killed = new Map();
const records = [];
for (const [ordinal, [name, length, head]] of cases.entries()) {
  const offset = ordinal % 19 + 1;
  const data = reused.get(length) ?? Buffer.alloc(length + offset).subarray(offset);
  head.copy(data);
  assert.ok(data.byteOffset > 0);
  const result = await invoke(makeOracle, data, ordinal);
  const valid = length >= 24 && length <= max && head.subarray(0, 8).equals(magic);
  const expected = valid
    ? [head.readUInt32BE(16), head.readUInt32BE(20)]
    : ['WireError', 'wireRemote.app.imageFileInvalid'];
  assert.deepEqual(result, expected, name);
  for (const [label, mutant] of mutants) {
    if (killed.has(label)) continue;
    const mutated = await invoke(mutant, data, ordinal);
    if (JSON.stringify(mutated) !== JSON.stringify(expected)) killed.set(label, name);
  }
  records.push(JSON.stringify([name, head.toString('hex'), length, valid ? result : null]));
}
assert.equal(killed.size, mutants.length);
console.error(JSON.stringify({ seed: '0x41a90c21', fixed, seeded: cases.length - fixed, killed: Object.fromEntries(killed) }));
console.log(records.join('\n'));

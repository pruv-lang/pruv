import assert from 'node:assert/strict';
import { EventEmitter } from 'node:events';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { brotliCompressSync, createBrotliDecompress } from 'node:zlib';

const source = readFileSync(process.argv[2], 'utf8');
// Extract the whole pinned loop body so arbitrary initial buffers can be judged.
const body = source.match(/for \(const \{ table, buffer \} of out\) \{\n([\s\S]*?)\n      \}/)?.[1];
assert.ok(body, 'pinned per-table loop was not found');
const copy = new Function('table', 'buffer', 'position', 'chunk', body);

function loadUnpack(decompress) {
  const code = stripTypeScriptTypes(source)
    .replace(/^import .*;$/gm, '')
    .replace(/^export /gm, '');
  return new Function('createBrotliDecompress', 'Buffer', code + '\nreturn unpackTables;')(decompress, Buffer);
}

async function checkCaller() {
  const wanted = [{ tag: 'a', offset: 2, length: 4 }, { tag: 'b', offset: 4, length: 4 }];
  const unpack = loadUnpack(createBrotliDecompress);
  const bytes = Buffer.from([9, 19, 29, 39, 49, 59, 69, 79, 89, 99]);
  assert.deepEqual(await unpack(brotliCompressSync(bytes), wanted), {
    a: bytes.subarray(2, 6), b: bytes.subarray(4, 8),
  });
  await assert.rejects(unpack(brotliCompressSync(bytes.subarray(0, 7)), wanted), /^Error: short$/);

  let finished = false;
  let deliverLast;
  class Stream extends EventEmitter {
    end() {
      this.emit('data', bytes.subarray(0, 7));
      assert.equal(finished, false);
      deliverLast = () => this.emit('data', bytes.subarray(7));
    }
    destroy() {
      finished = true;
    }
  }
  const result = loadUnpack(() => new Stream())(Buffer.alloc(0), wanted);
  assert.equal(finished, false);
  deliverLast();
  assert.equal(finished, true);
  assert.deepEqual(await result, { a: bytes.subarray(2, 6), b: bytes.subarray(4, 8) });
  console.error('caller: stop after final needed byte; valid but short Brotli output rejected');
}

const seed = 0x414957;
let state = seed;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
const bytes = n => Buffer.from(Array.from({ length: n }, () => next() & 255));
const fixed = [
  ['empty_table', [[10, 0]], [[8, 4]]],
  ['empty_chunk', [[10, 4]], [[11, 0]]],
  ['touch_before', [[10, 4]], [[8, 2]]],
  ['touch_after', [[10, 4]], [[14, 3]]],
  ['disjoint_before', [[10, 4]], [[2, 2]]],
  ['disjoint_after', [[10, 4]], [[17, 8]]],
  ['identical', [[10, 4]], [[10, 4]]],
  ['contains_chunk', [[10, 8]], [[12, 3]]],
  ['contains_table', [[10, 4]], [[8, 8]]],
  ['overlaps_left', [[10, 5]], [[8, 5]]],
  ['overlaps_right', [[10, 5]], [[12, 5]]],
  ['repeated_chunks', [[10, 8]], [[8, 4], [12, 4], [16, 6]]],
  ['shared_chunk', [[10, 4], [14, 5]], [[12, 5]]],
  ['at_table_end_cap', [[134217720, 8]], [[134217719, 15]]],
  ['at_table_length_cap', [[0, 8388608]], [[8388606, 5]]],
];

function fixture(name, tables, chunks) {
  return {
    name,
    tables: tables.map(([start, len]) => ({
      offset: start, length: len,
      initial: len > 128
        ? Buffer.from(Uint8Array.from({ length: len }, (_, i) => i % 251))
        : bytes(len),
    })),
    chunks: chunks.map(([start, len]) => [start, bytes(len)]),
  };
}

function runCase(f, fn) {
  const tables = f.tables.map(table => Buffer.from(table.initial));
  for (const [position, chunk] of f.chunks) {
    for (const [i, table] of f.tables.entries()) {
      fn(table, tables[i], position, chunk);
    }
  }
  return tables.map(table => table.toString('hex') + ';').join('');
}

const hex = buffer => buffer.length ? buffer.toString('hex') : '-';
function writeCase(f) {
  const input = [
    f.tables.length,
    ...f.tables.flatMap(table => [table.offset, hex(table.initial)]),
    ...f.chunks.flatMap(([position, chunk]) => [position, hex(chunk)]),
  ].join(' ');
  process.stdout.write(JSON.stringify([input, runCase(f, copy)]) + '\n');
}

await checkCaller();
const witnessed = fixed.map(args => fixture(...args));
const mutants = [
  ['absolute_source', 'from - position, to - position', 'from, to'],
  ['missing_destination_offset', 'from - table.offset', '0'],
  ['truncates_one_byte', 'to - position', 'to - position - 1'],
];
for (const [name, original, replacement] of mutants) {
  assert.ok(body.includes(original));
  const mutatedCopy = new Function('table', 'buffer', 'position', 'chunk', body.replace(original, replacement));
  const witness = witnessed.find(f => {
    const expected = runCase(f, copy);
    try {
      return runCase(f, mutatedCopy) !== expected;
    } catch (err) {
      if (!(err instanceof RangeError)) throw err;
      return true;
    }
  });
  assert.ok(witness, name + ' survived');
  console.error(name + ': ' + witness.name);
}
for (const f of witnessed) writeCase(f);
for (let i = 0; i < Number(process.argv[3] ?? 20_000); i++) {
  const base = next() % (134217728 - 128);
  const tables = Array.from({ length: 1 + next() % 2 }, () => [base + next() % 40, next() % 80]);
  let pos = base + next() % 40;
  const chunks = Array.from({ length: 1 + next() % 4 }, () => {
    const len = next() % 48;
    const start = pos;
    pos += len;
    return [start, len];
  });
  writeCase(fixture('seed_' + i, tables, chunks));
}
console.error('seed=0x' + seed.toString(16) + ' fixed=' + fixed.length);

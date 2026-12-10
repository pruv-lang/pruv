import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

// The judged lines of src/documents/preview.ts at dc75b4738: asserted by number and hash, no Lair text here.
const RANGE = [101, 220, 'edad7befeaaaf01d36c79b9425aa0c668dd123f3806e129e612fff83c9360bd0'];

function judged(tree) {
  const [first, last, hash] = RANGE;
  const lines = readFileSync(join(tree, 'src/documents/preview.ts'), 'utf8').split('\n').slice(first - 1, last);
  assert.equal(createHash('sha256').update(lines.join('\n')).digest('hex'), hash,
    'preview.ts lines ' + first + '-' + last);
  return lines;
}

function oracle(lines, blockSize) {
  // Host overrides by line number: 101 is the block size, 115-116 define failAround, which is injected.
  const source = lines.map((line, index) => {
    if (index === 0) return 'const READ_BLOCK = blockSize;';
    if (index === 14 || index === 15) return '';
    return line.replace(/^export async function/, 'async function');
  }).join('\n');
  const load = new Function('blockSize', 'open', 'createHash', 'decodeBytes', 'failAround',
    'Buffer', stripTypeScriptTypes(source) + '\nreturn { whole, textAround };');
  let data, used;
  const fakeBuffer = {
    alloc: Buffer.alloc,
    concat(parts) {
      used = Buffer.concat(parts);
      return used;
    },
  };
  const fakeOpen = async () => ({
    stat: async () => ({ size: data.length }),
    read: async (buffer, offset, length, position) => ({
      bytesRead: data.copy(buffer, offset, position, Math.min(position + length, data.length)),
    }),
    close: async () => {},
  });
  const fakeHash = () => ({ update() {}, digest: () => 'test-version' });
  const decode = bytes => ({ text: new TextDecoder('utf-8').decode(bytes) });
  const fail = (reason, extra) => ({
    ok: false, reason, totalLines: 0, from: 0, to: 0, target: 0,
    text: '', truncated: false, bytes: 0, ...extra,
  });
  const { whole, textAround } = load(blockSize, fakeOpen, fakeHash, decode, fail, fakeBuffer);
  return {
    whole,
    async around(bytes, options) {
      data = bytes;
      used = Buffer.alloc(0);
      const { ok, totalLines, from, to, target, truncated, bytes: length, targetTruncated } =
        await textAround({ path: 'in-memory', ...options });
      return { ok, totalLines, from, to, target, truncated, bytes: length,
        hex: used.toString('hex'), targetTruncated: targetTruncated === true };
    },
  };
}

async function prepare(tree, work) {
  const lines = judged(tree);
  const blocks = [1, 2, 3, 7, 16, 1048576];
  const oracles = new Map(blocks.map(n => [n, oracle(lines, n)]));
  const inputs = [];
  const expected = [];
  const hex = data => data.toString('hex') || '-';
  async function around(data, line, before, after, maxBytes, block = 3) {
    const bytes = Buffer.from(data);
    const encode = x => x === undefined ? '-' : x;
    inputs.push(['around', hex(bytes), block, line, encode(before), encode(after), encode(maxBytes)].join(' '));
    expected.push(await oracles.get(block).around(bytes, { line, before, after, maxBytes }));
  }
  function cuts(bytes, edge) {
    inputs.push(['cut', hex(bytes), edge].join(' '));
    const before = bytes.indexOf(10);
    expected.push([oracles.get(3).whole(bytes).length,
      edge === 10 ? 0 : before < 0 ? bytes.length : before + 1,
      bytes.lastIndexOf(10) + 1]);
  }
  const fixtures = [
    '', '\n', '\n\n', 'a', 'a\n', 'a\nb', 'a\r\nb\r\n', '\ufeff',
    '\ufeffa\nb', '\u00a2\nb', '\u20ac\nb', '\u{1f600}\nb', 'first\nmiddle\nlast',
    ['a'.charCodeAt(0), 10, 240, 128, 255, 10, 128, 10],
    [192, 128, 128, 128, 128], [254, 128, 10],
  ];
  for (const data of fixtures) {
    for (const line of [-2, 0, 1, 2, 4, 202]) {
      for (const budget of [undefined, 0, 1, 2, 3, 5, 10]) {
        await around(data, line, undefined, undefined, budget);
      }
    }
    for (const n of blocks) {
      await around(data, 2, 0, 0, 5, n);
      await around(data, 3, -2, -3, undefined, n);
    }
    for (const edge of [10, 97]) {
      const bytes = Buffer.from(data);
      for (let i = 0; i <= bytes.length; i++) cuts(bytes.subarray(0, i), edge);
    }
  }
  await around('a\nb\nc\nlast', 2 ** 40, 2 ** 40, 2 ** 40, 2 ** 40);
  await around('a\nb\nc\nlast', -(2 ** 40), -(2 ** 40), -(2 ** 40));
  await around('first\nmiddle\nlast', 2, 1, 1, 14);
  await around('a\nmiddle\nvery long last line\n', 2, 1, 1, 20);
  await around('very long first line\nmiddle\nz', 2, 1, 1, 20);
  await around(Buffer.from('a\n'.repeat(101) + 'last'), 201);
  await around(Buffer.from('\n'.repeat(1048575) + 'x\ny'), 1048577, 1, 1, 12, 1048576);

  const before0 = expected.length;
  // Fixed boundary cases.
  for (const block of [1, 3, 1048576]) {
    await around('', 1, undefined, undefined, undefined, block);
    await around('one line', 1, undefined, undefined, undefined, block);
    for (const line of [3, 4, 100, 0, -1, -100]) await around('a\nb\nc', line, 1, 1, undefined, block);
    for (const n of [-5, undefined, 0]) {
      await around('a\nb\nc\nd\ne\n', 3, n, 1, undefined, block);
      await around('a\nb\nc\nd\ne\n', 3, 1, n, undefined, block);
    }
    for (const max of [0, undefined]) await around('a\nb\nc\n', 2, 1, 1, max, block);
    for (const max of [2, 3, 4, 5, 6]) await around('ab\u{1f600}\u{1f600}\nz', 1, 0, 0, max, block);
    for (const line of [1, 2, 3, 4, 5]) await around('\n\n\n\n', line, 1, 1, undefined, block);
  }
  for (const line of [1, 2, 3]) await around('a\r\nb\r\nc\r\n', line, 1, 1, 5, 1);
  const fixed = expected.length - before0;

  let seed = 0x5671abc3;
  function rand(n) {
    seed ^= seed << 13;
    seed ^= seed >>> 17;
    seed ^= seed << 5;
    return (seed >>> 0) % n;
  }
  const alphabet = [0, 10, 10, 10, 13, 32, 65, 127, 128, 188, 191, 192, 225, 240, 255];
  function optional(n, shift = 0) {
    return rand(4) === 0 ? undefined : rand(n) - shift;
  }
  for (let i = 0; i < 3500; i++) {
    const data = Buffer.from(Array.from({ length: rand(180) }, () =>
      rand(4) === 0 ? rand(256) : alphabet[rand(alphabet.length)]));
    const line = rand(65) - 3;
    await around(data, line, optional(20, 4), optional(20, 4), optional(120),
      blocks[rand(blocks.length)]);
    cuts(data, rand(3) === 0 ? 10 : rand(256));
  }
  writeFileSync(join(work, 'cases.txt'), inputs.join('\n') + '\n');
  writeFileSync(join(work, 'expected.json'), JSON.stringify(expected));
  console.log('preview.ts lines 101-220 matched by hash; prepared ' + expected.length + ' cases (' + fixed + ' fixed boundary cases)');
}

function check(work, answers) {
  const expected = JSON.parse(readFileSync(join(work, 'expected.json'), 'utf8'));
  const actual = readFileSync(answers, 'utf8').trim().split('\n').map(JSON.parse);
  assert.equal(actual.length, expected.length, 'Answer count');
  let mismatches = 0;
  for (const [i, value] of actual.entries()) {
    try { assert.deepEqual(value, expected[i]); }
    catch {
      if (mismatches++ < 3) {
        console.log('fixture %d: expected %j, got %j', i + 1, expected[i], value);
      }
    }
  }
  console.log((expected.length - mismatches) + '/' + expected.length + ' matched; ' + mismatches + ' differences');
  process.exitCode = mismatches > 0 ? 1 : 0;
}

const [mode, work, path] = process.argv.slice(2);
if (mode === 'prepare') await prepare(path, work);
else if (mode === 'check') check(work, path);
else throw new Error('Expected prepare or check');

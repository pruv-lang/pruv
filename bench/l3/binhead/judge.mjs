import assert from 'node:assert/strict';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [copy, seed, count] = process.argv.slice(2);
async function readLines(path) {
  return (await readFile(join(copy, path), 'utf8')).split(/\r?\n/);
}

const [zipLines, imageLines] = await Promise.all([
  readLines('src/backend/migrate/zip-stream.ts'),
  readLines('src/desktop/browser/qr-read.ts'),
]);

function exact(lines, first, expected) {
  return expected.map((line, i) => {
    const actual = lines[first - 1 + i];
    assert.equal(actual, line, `Lair source line ${first + i}`);
    return actual;
  }).join('\n');
}

const safeSource = exact(zipLines, 58, [
  "function safeNumber(big: bigint): number {",
  "  if (big > BigInt(Number.MAX_SAFE_INTEGER)) throw invalid('zip value too large');",
  "  return Number(big);",
  "}"
]);
const zipSource = exact(zipLines, 81, [
  "function zip64Extra(extra: Buffer, want: { size: boolean; csize: boolean; offset: boolean; disk: boolean }): { size?: number; csize?: number; offset?: number; disk?: number } {",
  "  let p = 0;",
  "  while (p + 4 <= extra.length) {",
  "    const id = extra.readUInt16LE(p);",
  "    const len = extra.readUInt16LE(p + 2);",
  "    const end = p + 4 + len;",
  "    if (end > extra.length) throw invalid('extra field overflows');",
  "    if (id === 0x0001) {",
  "      let q = p + 4;",
  "      const out: { size?: number; csize?: number; offset?: number; disk?: number } = {};",
  "      const need = (n: number): void => { if (q + n > end) throw invalid('ZIP64 extra too short'); };",
  "      if (want.size) { need(8); out.size = safeNumber(extra.readBigUInt64LE(q)); q += 8; }",
  "      if (want.csize) { need(8); out.csize = safeNumber(extra.readBigUInt64LE(q)); q += 8; }",
  "      if (want.offset) { need(8); out.offset = safeNumber(extra.readBigUInt64LE(q)); q += 8; }",
  "      if (want.disk) { need(4); out.disk = extra.readUInt32LE(q); q += 4; }",
  "      return out;",
  "    }",
  "    p = end;",
  "  }",
  "  if (want.size || want.csize || want.offset || want.disk) throw invalid('ZIP64 extra missing');",
  "  return {};",
  "}"
]);
const imageSource = exact(imageLines, 36, [
  "function readSize(head: Buffer): { width: number; height: number } | null {",
  "  if (head.length >= 24 && head.readUInt32BE(0) === 0x89504e47 && head.readUInt32BE(4) === 0x0d0a1a0a && head.toString('latin1', 12, 16) === 'IHDR') {",
  "    return { width: head.readUInt32BE(16), height: head.readUInt32BE(20) };",
  "  }",
  "  if (head.length < 4 || head[0] !== 0xff || head[1] !== 0xd8) return null;",
  "  let at = 2;",
  "  while (at + 4 <= head.length) {",
  "    if (head[at] !== 0xff) return null;",
  "    const marker = head[at + 1];",
  "    if (marker === 0xff) { at += 1; continue; }",
  "    // 길이가 없는 표지: TEM, RSTn, SOI",
  "    if (marker === 0x01 || (marker >= 0xd0 && marker <= 0xd8)) { at += 2; continue; }",
  "    if (marker === 0xd9 || marker === 0xda) return null;",
  "    const length = head.readUInt16BE(at + 2);",
  "    if (length < 2) return null;",
  "    // SOF0~SOF15 중 DHT(C4)·JPG(C8)·DAC(CC)는 크기 표지가 아니다",
  "    if (marker >= 0xc0 && marker <= 0xcf && marker !== 0xc4 && marker !== 0xc8 && marker !== 0xcc) {",
  "      if (at + 9 > head.length) return null;",
  "      return { height: head.readUInt16BE(at + 5), width: head.readUInt16BE(at + 7) };",
  "    }",
  "    at += 2 + length;",
  "  }",
  "  return null;",
  "}"
]);

const temp = await mkdtemp(join(resolve(process.env.TMPDIR || '.'), '.oracle-'));
const cases = [];
const fields = ['size', 'csize', 'offset', 'disk'];
const statuses = new Map([
  ['extra field overflows', 1],
  ['ZIP64 extra too short', 2],
  ['ZIP64 extra missing', 3],
  ['zip value too large', 4],
]);
const hex = bytes => bytes.toString('hex') || '-';
const bytes = (...values) => Buffer.from(values);
const joinBytes = (...parts) => Buffer.concat(parts);

function record(id, data) {
  const header = Buffer.alloc(4);
  header.writeUInt16LE(id);
  header.writeUInt16LE(data.length, 2);
  return joinBytes(header, data);
}

function wide(value) {
  const data = Buffer.alloc(8);
  data.writeBigUInt64LE(value);
  return data;
}

function sof(marker = 192, length = 2) {
  return bytes(255, marker, length >>> 8, length & 255, 8, 0x12, 0x34, 0xab, 0xcd);
}

try {
  const file = join(temp, 'oracle.ts');
  await writeFile(file, [
    'function invalid(why: string): never { throw new Error(why); }',
    safeSource, zipSource, imageSource, 'export { zip64Extra, readSize };',
  ].join('\n'));
  const { zip64Extra, readSize } = await import(pathToFileURL(file));

  function zip(data, mask) {
    const wants = Object.fromEntries(fields.map((field, i) => [field, Boolean(mask & (1 << i))]));
    let out = {};
    let status = 0;
    try {
      out = zip64Extra(data, wants);
    } catch (error) {
      assert(statuses.has(error.message), String(error));
      status = statuses.get(error.message);
    }
    const values = fields.flatMap(field => [Number(Object.hasOwn(out, field)), out[field] ?? 0]);
    cases.push({ input: ['zip', mask, hex(data)].join(' '), expected: [status, ...values].join(' ') });
  }

  function image(data) {
    const size = readSize(data);
    cases.push({
      input: 'image ' + hex(data),
      expected: [Number(size !== null), size?.width ?? 0, size?.height ?? 0].join(' '),
    });
  }

  const max = 2n ** 53n - 1n;
  const fullData = joinBytes(wide(max), wide(256n), wide(0x123456789abn), bytes(255, 255, 255, 255));
  const full = record(1, fullData);
  const skip = record(0x1234, bytes(1, 2, 3));
  const overflow = bytes(0, 0, 255, 255);
  for (let mask = 0; mask < 16; mask++) {
    for (let n = 0; n <= full.length; n++) zip(full.subarray(0, n), mask);
    for (let n = 0; n <= fullData.length; n++) zip(record(1, fullData.subarray(0, n)), mask);
    for (const data of [
      record(1, bytes()), joinBytes(skip, skip, skip, full),
      joinBytes(overflow, full), joinBytes(full, overflow),
      joinBytes(bytes(1, 0, 255, 255), full), joinBytes(record(1, bytes()), full),
    ]) zip(data, mask);
    for (let n = 1; n <= 3; n++) {
      const tail = full.subarray(0, n);
      zip(joinBytes(skip, tail), mask);
      zip(joinBytes(full, tail), mask);
    }
  }
  for (const value of [0n, max, max + 1n, 2n ** 64n - 1n]) {
    for (const mask of [1, 2, 4, 3]) zip(record(1, wide(value)), mask);
    zip(record(1, joinBytes(wide(7n), wide(value))), 3);
    zip(record(1, joinBytes(wide(7n), wide(9n), wide(value))), 7);
  }

  const png = Buffer.from('89504e470d0a1a0a0000000d49484452ffffffff01020304000000000000', 'hex');
  for (let n = 0; n <= 30; n++) image(png.subarray(0, n));
  for (const i of [0, 1, 2, 3, 4, 5, 6, 7, 12, 13, 14, 15]) {
    const changed = Buffer.from(png);
    changed[i] ^= 1;
    image(changed);
  }
  const zero = Buffer.from(png);
  zero.fill(0, 16, 24);
  image(zero);
  const soi = bytes(255, 216);
  const frame = joinBytes(soi, sof());
  for (let n = 0; n <= frame.length; n++) image(frame.subarray(0, n));
  for (const length of [0, 1, 2, 65535]) image(joinBytes(soi, sof(192, length)));
  for (let marker = 0; marker <= 255; marker++) {
    image(joinBytes(soi, sof(marker), sof()));
    image(joinBytes(soi, bytes(255, marker), sof()));
  }
  image(joinBytes(soi, bytes(255), sof()));
  image(joinBytes(soi, bytes(255, 255, 255, 1, 255, 208, 255, 215, 255, 216), sof()));
  image(joinBytes(soi, bytes(255, 224, 255, 255), sof()));
  image(joinBytes(soi, bytes(255, 224, 0, 2), sof()));
  image(joinBytes(soi, bytes(0, 224, 0, 2), sof()));
  for (const marker of [217, 218]) image(joinBytes(soi, bytes(255, marker, 0, 2), sof()));

  let state = Number(seed) >>> 0;
  function next() {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return state;
  }
  for (let i = 0; i < Number(count); i++) {
    const data = Buffer.from(Array.from({ length: next() >>> 26 }, () => next() >>> 24));
    const mask = next() >>> 28;
    if (i % 3 === 0) zip(record(1, data), mask);
    else if (i % 3 === 1) zip(joinBytes(record(2, data), full), mask);
    else zip(data, mask);
    if (i % 3 === 0) image(joinBytes(soi, data));
    else if (i % 3 === 1) image(joinBytes(soi, sof(192 + (next() >>> 28)), data));
    else image(data);
  }
} finally {
  await rm(temp, { recursive: true });
}
console.log(JSON.stringify(cases));

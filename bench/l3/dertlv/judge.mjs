import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile, writeFile } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';

const [source, copy, payload, seed, randomCount] = process.argv.slice(2);
const raw = await readFile(source);
assert.equal(createHash('sha256').update(raw).digest('hex'),
  '0bea4d9a9821369a4376da3cc5b37ebcf4f370f605cc1625b6d5ee93d3fc84e7');
const lines = raw.toString('utf8').split('\n');
function exact(first, expected) {
  return expected.map((line, index) => {
    assert.equal(lines[first + index - 1], line, 'source line ' + (first + index));
    return lines[first + index - 1];
  }).join('\n');
}
const fragments = [
  exact(18, [
    "interface Tlv { tag: number; body: Buffer; next: number }",
  ]),
  exact(21, [
    "function readTlv(buf: Buffer, off: number): Tlv {",
    "  if (off + 2 > buf.length) throw new ImportFailure('unsupported');",
    "  const tag = buf[off];",
    "  let len = buf[off + 1];",
    "  let pos = off + 2;",
    "  if (len & 0x80) {",
    "    const n = len & 0x7f;",
    "    if (n < 1 || n > 4 || pos + n > buf.length) throw new ImportFailure('unsupported');",
    "    len = 0;",
    "    for (let i = 0; i < n; i++) len = len * 256 + buf[pos + i];",
    "    pos += n;",
    "  }",
    "  if (pos + len > buf.length) throw new ImportFailure('unsupported');",
    "  return { tag, body: buf.subarray(pos, pos + len), next: pos + len };",
    "}",
  ]),
  exact(38, [
    "function children(body: Buffer): Tlv[] {",
    "  const out: Tlv[] = [];",
    "  for (let off = 0; off < body.length;) {",
    "    const t = readTlv(body, off);",
    "    out.push(t);",
    "    off = t.next;",
    "  }",
    "  return out;",
    "}",
  ]),
  exact(48, [
    "function expectTag(t: Tlv | undefined, tag: number): Buffer {",
    "  if (!t || t.tag !== tag) throw new ImportFailure('unsupported');",
    "  return t.body;",
    "}",
  ]),
  exact(53, [
    "function oidString(body: Buffer): string {",
    "  if (body.length === 0) throw new ImportFailure('unsupported');",
    "  const parts: number[] = [Math.floor(body[0] / 40), body[0] % 40];",
    "  let v = 0;",
    "  for (let i = 1; i < body.length; i++) {",
    "    v = v * 128 + (body[i] & 0x7f);",
    "    if (!(body[i] & 0x80)) { parts.push(v); v = 0; }",
    "  }",
    "  return parts.join('.');",
    "}",
  ]),
  exact(64, [
    "function intValue(body: Buffer): number {",
    "  let v = 0;",
    "  for (const b of body) v = v * 256 + b;",
    "  return v;",
    "}",
  ]),
];
await writeFile(copy, "class ImportFailure extends Error {}\n" + fragments.join('\n')
  + '\nexport { readTlv, children, expectTag, oidString, intValue, ImportFailure };\n');
const ts = await import(pathToFileURL(copy));

const cases = [];
const expected = [];
const differences = { oid: 0, int: 0 };
const hex = s => Buffer.from(s, 'hex');
function add(op, buf, args, run, spec) {
  let answer;
  try {
    answer = run();
  } catch (error) {
    assert.ok(error instanceof ts.ImportFailure);
    answer = 'E1';
  }
  if (spec) {
    const [value, overflow] = spec();
    if (overflow) differences[op]++;
    else assert.equal(String(answer), String(value));
    answer = value;
  }
  cases.push([op, buf.toString('hex') || '-', ...args].join(' '));
  expected.push(String(answer));
}
const fields = (t, buf, base = 0) => {
  const start = t.body.byteOffset - buf.byteOffset + base;
  return [t.tag, start, start + t.body.length, t.next + base];
};
const read = (buf, off) => add('read', buf, [off], () => fields(ts.readTlv(buf, off), buf));
function children(buf, start, end) {
  const body = buf.subarray(start, end);
  add('children', buf, [start, end],
    () => ts.children(body).flatMap(t => fields(t, body, start)).join(',') || '-');
}
const expect = (present, got, tag) => add('tag', Buffer.alloc(0), [+present, got, tag], () => {
  ts.expectTag(present ? { tag: got, body: Buffer.alloc(0), next: 0 } : undefined, tag);
  return 0;
});
const limit = (1n << 53n) - 1n;
function oidSpec(body) {
  if (!body.length) return ['E1', false];
  const parts = [Math.floor(body[0] / 40), body[0] % 40];
  let value = 0n;
  for (const byte of body.subarray(1)) {
    value = (value << 7n) | BigInt(byte & 127);
    if (value > limit) return ['E1', true];
    if (!(byte & 128)) { parts.push(value); value = 0n; }
  }
  return [parts.join('.'), false];
}
function intSpec(body) {
  let value = 0n;
  for (const byte of body) {
    value = (value << 8n) | BigInt(byte);
    if (value > limit) return [-1, true];
  }
  return [value, false];
}
function numeric(op, buf, start = 0, end = buf.length) {
  const body = buf.subarray(start, end);
  add(op, buf, [start, end], () => op === 'oid' ? ts.oidString(body) : ts.intValue(body),
    () => op === 'oid' ? oidSpec(body) : intSpec(body));
}
function der(tag, body) {
  assert.ok(body.length < 128);
  return Buffer.concat([Buffer.from([tag, body.length]), body]);
}
const seq = (...parts) => der(48, Buffer.concat(parts));
const oid = s => der(6, hex(s));
const pbes2 = seq(seq(oid('2a864886f70d01050d'), seq(
  seq(oid('2a864886f70d01050c'), seq(der(4, hex('0102030405060708')),
    der(2, hex('1000')), der(2, hex('20')), seq(oid('2a864886f70d0209'), der(5, Buffer.alloc(0))))),
  seq(oid('60864801650304012a'), der(4, Buffer.alloc(16, 9))))),
  der(4, Buffer.alloc(32, 7)));
function walk(buf, start, end) {
  children(buf, start, end);
  const body = buf.subarray(start, end);
  let off = start;
  for (const t of ts.children(body)) {
    const [tag, begin, finish, next] = fields(t, body, start);
    read(buf, off);
    off = next;
    if (tag === 48) walk(buf, begin, finish);
    if (tag === 6) numeric('oid', buf, begin, finish);
    if (tag === 2) numeric('int', buf, begin, finish);
  }
}
walk(pbes2, 0, pbes2.length);
for (let cut = 0; cut <= pbes2.length; cut++) read(pbes2.subarray(0, cut), 0);
for (const length of [0, 1, 127, 128, 129, 130, 131, 132, 133, 255]) {
  const n = length & 127;
  const sizes = length < 128 ? [0] : [0, 1, Math.max(0, n - 1), n, n + 1];
  for (const size of sizes) {
    const suffix = Buffer.alloc(size);
    if (size >= n && n >= 1 && n <= 4) suffix[n - 1] = 1;
    const item = Buffer.concat([Buffer.from([4, length]), suffix]);
    const buf = Buffer.concat([hex('ee'), item, hex('0000')]);
    read(item, 0);
    read(buf, 1);
    children(buf, 1, 1 + item.length);
  }
}
for (let n = 1; n <= 4; n++) {
  const emptyLong = Buffer.from([4, 128 + n, ...Buffer.alloc(n)]);
  read(emptyLong, 0);
  children(emptyLong, 0, emptyLong.length);
}
for (const s of ['', '04', '0400', '0401', '0401ff', '040005', '0484ffffffff',
  '0484fffffffe', '0482000100', '048004000000']) {
  const buf = hex(s);
  read(buf, 0);
  read(buf, buf.length);
  children(buf, 0, buf.length);
}
children(hex('ff0400'), 1, 1);
for (const present of [false, true]) {
  for (const got of [0, 4, 255]) for (const tag of [0, 4, 255]) expect(present, got, tag);
}
for (const s of ['', '00', '27', '28', '4f', '50', 'ff', '2a80', '2a808000', '2a810080',
  '2a864886f70d01050d', '2a864886f70d01050c', '2a864886f70d010c050103',
  '60864801650304012a', '2a864886f70d0307', '2a864886f70d0209',
  '2a864886f70d020a', '2a864886f70d020b']) numeric('oid', hex(s));
for (const value of [limit - 1n, limit, limit + 1n, limit + 2n]) {
  const arc = [Number(value & 127n)];
  for (let x = value >> 7n; x; x >>= 7n) arc.unshift(Number(x & 127n) | 128);
  numeric('oid', Buffer.from([42, ...arc]));
  arc[arc.length - 1] |= 128;
  numeric('oid', Buffer.from([42, 128, ...arc]));
  const integer = Buffer.alloc(8);
  integer.writeBigUInt64BE(value);
  numeric('int', integer);
}
for (const s of ['', 'ff', '0102', '80ff', '00000000ff']) numeric('int', hex(s));

let state = Number(seed) >>> 0;
function rand(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}
const bytes = n => Buffer.from(Array.from({ length: n }, () => rand(256)));
for (let i = 0; i < Number(randomCount); i++) {
  const buf = bytes(rand(48));
  const start = rand(buf.length + 1);
  const end = start + rand(buf.length - start + 1);
  switch (i % 6) {
    case 0: read(buf, start); break;
    case 1: children(buf, start, end); break;
    case 2: numeric('oid', buf, start, end); break;
    case 3: numeric('int', buf, start, end); break;
    case 4: {
      const valid = Buffer.concat([bytes(2), der(rand(256), buf), der(rand(256), bytes(rand(8))), bytes(2)]);
      children(valid, 2, valid.length - 2);
      break;
    }
    case 5: {
      const tag = rand(256);
      expect(!!rand(2), tag, rand(2) ? tag : rand(256));
      break;
    }
  }
}
await writeFile(payload, cases.join('\n') + '\n');
process.stdout.write(expected.join('\n') + '\n');
console.error('Oracle SHA-256 verified, cases: ' + cases.length + ', seed: ' + seed
  + ', BigInt cases KD-1: ' + differences.oid + ', KD-2: ' + differences.int);

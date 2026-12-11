import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';

const signature = 'function encodedSize(bytes: Buffer): { width: number; height: number } | null {';
const cut = readFileSync(process.argv[2], 'utf8');
if (!cut.startsWith(signature + '\n') || !cut.endsWith('\n}\n')) throw Error('unexpected cut');
const source = cut.replace(signature, 'function encodedSize(bytes) {');
const compile = code => new Function(code + '\nreturn encodedSize;')();
const oracle = compile(source);
const png = Buffer.from('89504e47000000006e6f20494844522180010203fedcba98', 'hex');
const gif = Buffer.from('47494600000034127856', 'hex');
function webp(kind, length) {
  const bytes = Buffer.alloc(length);
  bytes.write('RIFF', 0);
  bytes.write('WEBP', 8);
  bytes.write(kind, 12);
  return bytes;
}
const extended = webp('VP8X', 30);
extended.set([1, 2, 3, 4, 5, 6], 24);
const lossless = webp('VP8L', 25);
lossless.writeUInt32LE((0x80000000 + (0x1234 << 14) + 0x189) >>> 0, 21);
const lossy = webp('VP8 ', 30);
lossy.set([0x23, 0xc1, 0x56, 0xa4], 26);
const highBits = (bytes, offsets) => {
  const copy = Buffer.from(bytes);
  for (const i of offsets) copy[i] |= 0x80;
  return copy;
};
const sof = Buffer.from([255, 0xc0, 0, 7, 8, 0x01, 0x23, 0x04, 0x56]);
const soi = Buffer.from([255, 216]);
const jpeg = (...segments) => Buffer.concat([soi, ...segments]);
const segment = (marker, ...body) => Buffer.from([255, marker, 0, body.length + 2, ...body]);
const fixed = [
  ['empty', Buffer.alloc(0), null],
  ['png-min-unsigned-no-ihdr', png, [0x80010203, 0xfedcba98]],
  ['png-short', png.subarray(0, 23), null],
  ['png-bad-magic', highBits(png, [1]), null],
  ['gif-min', gif, [0x1234, 0x5678]],
  ['gif-short', gif.subarray(0, 9), null],
  ['gif-high-bits', highBits(gif, [0, 1, 2]), [0x1234, 0x5678]],
  ['gif-zero-present', Buffer.from('47494600000000000100', 'hex'), [0, 1]],
  ['webp-extended-min', extended, [0x030202, 0x060505]],
  ['webp-extended-short', extended.subarray(0, 29), null],
  ['webp-lossless-min-no-signature', lossless, [0x18a, 0x1235]],
  ['webp-lossless-short', lossless.subarray(0, 24), null],
  ['webp-lossy-min', lossy, [0x123, 0x2456]],
  ['webp-lossy-short', lossy.subarray(0, 29), null],
  ['webp-lossy-zero-present', webp('VP8 ', 30), [0, 0]],
  ['webp-high-bits', highBits(extended, [0, 1, 2, 3, 8, 9, 10, 11, 12, 13, 14, 15]), [0x030202, 0x060505]],
  ['webp-unknown', webp('VP8?', 16), null],
  ['webp-chunk-tag-short', webp('VP8?', 16).subarray(0, 15), null],
  ['webp-bad-riff', Buffer.concat([Buffer.from('RIF?'), extended.subarray(4)]), null],
  ['webp-bad-webp', Buffer.concat([extended.subarray(0, 8), Buffer.from('W?BP'), extended.subarray(12)]), null],
  ['jpeg-marker-short', Buffer.from([255, 216, 255]), null],
  ['jpeg-no-window', Buffer.from([255, 216, 255, 0xc0]), null],
  ['jpeg-sof-last-window', jpeg(sof), [0x456, 0x123]],
  ['jpeg-short-window', jpeg(sof.subarray(0, 8)), null],
  ['jpeg-ff-fill', jpeg(Buffer.from([255, 255]), sof), [0x456, 0x123]],
  ['jpeg-skip-length', jpeg(segment(0xe0, 0x90, 0x91, 0x92), sof), [0x456, 0x123]],
  ['jpeg-zero-length-overlap', jpeg(Buffer.from([255, 0xe1, 0, 0]), sof), null],
  ['jpeg-bad-prefix', jpeg(Buffer.from([0]), sof), null],
  ['jpeg-oversized-skip', jpeg(Buffer.from([255, 0xe0, 255, 255]), sof), null],
  ...[0xc4, 0xc8, 0xcc].map(marker => [
    'jpeg-excludes-' + marker.toString(16),
    jpeg(segment(marker, 8, 0x12, 0x34, 0x56, 0x78), sof),
    [0x456, 0x123],
  ]),
];
for (const [label, bytes, expected] of fixed) {
  if (!equal(result(oracle(bytes)), expected)) throw Error('fixed expectation: ' + label);
}
function result(dimensions) {
  return dimensions === null ? null : [dimensions.width, dimensions.height];
}
function equal(a, b) {
  return JSON.stringify(a) === JSON.stringify(b);
}

const mutants = [
  ['png-signature-endian', 'bytes.readUInt32BE(0)', 'bytes.readUInt32LE(0)'],
  ['png-width-endian', 'bytes.readUInt32BE(16)', 'bytes.readUInt32LE(16)'],
  ['png-height-endian', 'bytes.readUInt32BE(20)', 'bytes.readUInt32LE(20)'],
  ['gif-width-endian', 'bytes.readUInt16LE(6)', 'bytes.readUInt16BE(6)'],
  ['gif-height-endian', 'bytes.readUInt16LE(8)', 'bytes.readUInt16BE(8)'],
  ['extended-width-endian', 'bytes.readUIntLE(24, 3)', 'bytes.readUIntBE(24, 3)'],
  ['extended-height-endian', 'bytes.readUIntLE(27, 3)', 'bytes.readUIntBE(27, 3)'],
  ['lossless-endian', 'bytes.readUInt32LE(21)', 'bytes.readUInt32BE(21)'],
  ['lossy-width-endian', 'bytes.readUInt16LE(26)', 'bytes.readUInt16BE(26)'],
  ['lossy-height-endian', 'bytes.readUInt16LE(28)', 'bytes.readUInt16BE(28)'],
  ['jpeg-width-endian', 'bytes.readUInt16BE(index + 7)', 'bytes.readUInt16LE(index + 7)'],
  ['jpeg-height-endian', 'bytes.readUInt16BE(index + 5)', 'bytes.readUInt16LE(index + 5)'],
  ['jpeg-length-endian', 'bytes.readUInt16BE(index + 2)', 'bytes.readUInt16LE(index + 2)'],
  ['jpeg-clamp-segment-length', '2 + bytes.readUInt16BE(index + 2)', '2 + Math.max(2, bytes.readUInt16BE(index + 2))'],
  ...['c4', 'c8', 'cc'].map(marker => [
    'jpeg-accept-' + marker, ' && marker !== 0x' + marker, '',
  ]),
  ['jpeg-strict-window', 'index + 9 <= bytes.length', 'index + 9 < bytes.length'],
  ['jpeg-skip-omits-marker', 'index += 2 + bytes.readUInt16BE', 'index += (marker === 0xe0 ? 0 : 2) + bytes.readUInt16BE'],
  ...["'ascii', 0, 3", "'ascii', 0, 4", "'ascii', 8, 12", "'ascii', 12, 16"].map((args, i) => [
    ['gif-raw-ascii', 'riff-raw-ascii', 'webp-raw-ascii', 'chunk-raw-ascii'][i],
    args, args.replace('ascii', 'latin1'),
  ]),
];
for (const [name, before, after] of mutants) {
  if (source.split(before).length !== 2) throw Error('mutation target: ' + name);
  const mutant = compile(source.replace(before, after));
  const witness = fixed.find(([, bytes, expected]) => !equal(result(mutant(bytes)), expected));
  if (!witness) throw Error('surviving mutant: ' + name);
  console.error('mutant %s killed by %s', name, witness[0]);
}

let state = 0x93ab3471;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
const randomBytes = n => Buffer.from(Array.from({ length: n }, () => next() & 255));
const rows = [];
function add(label, bytes, offset) {
  // The oracle and Rust receive a view with the same offset/length into this carrier.
  const carrier = Buffer.alloc(offset + bytes.length + 12, 0xff);
  bytes.copy(carrier, offset);
  const actual = result(oracle(carrier.subarray(offset, offset + bytes.length)));
  rows.push([label, `${offset} ${bytes.length} ${carrier.toString('hex')}`, actual?.join(' ') ?? '-'].join('\t'));
}
for (const [i, [label, bytes]] of fixed.entries()) add(label, bytes, i % 9);
for (let i = 0; i < 20000; i += 1) {
  const kind = i % 8;
  let bytes;
  if (kind === 0) {
    bytes = randomBytes(next() % 85);
  } else if (kind <= 2) {
    const format = kind === 1 ? png : gif;
    bytes = randomBytes(format.length + 4);
    bytes.set(format.subarray(0, kind === 1 ? 4 : 3));
    if (kind === 2 && next() % 2) bytes = highBits(bytes, [0, 1, 2]);
    bytes = bytes.subarray(0, format.length - 2 + next() % 7);
  } else if (kind <= 5) {
    const header = [extended, lossless, lossy][kind - 3];
    bytes = randomBytes(header.length + 4);
    bytes.set(header.subarray(0, 16));
    for (const at of [0, 1, 2, 3, 8, 9, 10, 11, 12, 13, 14, 15]) {
      if (next() % 2) bytes[at] |= 128;
    }
    bytes = bytes.subarray(0, header.length - 2 + next() % 7);
  } else {
    const segments = [];
    const count = next() % 18;
    for (let j = 0; j < count; j += 1) {
      if (next() % 4 === 0) segments.push(Buffer.from([255]));
      segments.push(segment([0xe0, 0xc4, 0xc8, 0xcc, 0x01][next() % 5], ...randomBytes(next() % 16)));
    }
    const frame = Buffer.from(sof);
    let marker = 0xc0 + next() % 16;
    if ([0xc4, 0xc8, 0xcc].includes(marker)) marker++;
    frame[1] = marker;
    frame.set(randomBytes(4), 5);
    bytes = jpeg(...segments, frame);
    if (kind === 7 && next() % 2) bytes[next() % bytes.length] ^= 255;
    if (kind === 7 && next() % 2) bytes = bytes.subarray(0, bytes.length - next() % 8);
  }
  add('seeded', bytes, next() % 9);
}
const payload = rows.join('\n') + '\n';
console.error('seed=0x93ab3471 fixed=%d seeded=20000 sha256=%s', fixed.length,
  createHash('sha256').update(payload).digest('hex'));
process.stdout.write(payload);

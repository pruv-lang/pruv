import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import { crc32 as zlibCrc } from 'node:zlib';

const [copy, seed, random] = process.argv.slice(2);
// LMAP-IF: exact lines from Lair 8bd72631.
const pinned = {
  "src/desktop/board-png.ts": [
    [
      5,
      [
        "const STRIP_PIXELS = 1_000_000;"
      ]
    ],
    [
      14,
      [
        "const stride = width * 4;",
        "const table = new Uint32Array(256);",
        "for (let n = 0; n < 256; n++) {",
        "  let c = n;",
        "  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;",
        "  table[n] = c >>> 0;",
        "}",
        "function crc(parts) {",
        "  let c = 0xffffffff;",
        "  for (const part of parts) for (let i = 0; i < part.length; i++) c = table[(c ^ part[i]) & 255] ^ (c >>> 8);",
        "  return (c ^ 0xffffffff) >>> 0;",
        "}",
        "function chunk(type, data) {",
        "  const out = Buffer.alloc(12 + data.length);",
        "  out.writeUInt32BE(data.length, 0);",
        "  out.write(type, 4, 'latin1');",
        "  data.copy(out, 8);",
        "  out.writeUInt32BE(crc([out.subarray(4, 8), data]), 8 + data.length);",
        "  return out;",
        "}"
      ]
    ],
    [
      40,
      [
        "      const count = Math.floor(src.length / stride);",
        "      const out = Buffer.alloc(count * (stride + 1));",
        "      for (let y = 0; y < count; y++) {",
        "        const from = y * stride;",
        "        const to = y * (stride + 1);",
        "        out[to] = 1;",
        "        // BGRA to RGBA with the PNG Sub filter (difference from the left pixel).",
        "        for (let x = 0; x < stride; x += 4) {",
        "          const r = src[from + x + 2], g = src[from + x + 1], b = src[from + x], a = src[from + x + 3];",
        "          if (x === 0) { out[to + 1] = r; out[to + 2] = g; out[to + 3] = b; out[to + 4] = a; }",
        "          else {",
        "            const p = from + x - 4;",
        "            out[to + 1 + x] = (r - src[p + 2]) & 255;",
        "            out[to + 2 + x] = (g - src[p + 1]) & 255;",
        "            out[to + 3 + x] = (b - src[p]) & 255;",
        "            out[to + 4 + x] = (a - src[p + 3]) & 255;",
        "          }",
        "        }",
        "      }",
        "      filtered.push(out);"
      ]
    ],
    [
      62,
      [
        "      if (rows !== height) throw new Error('rows ' + rows + ' != ' + height);",
        "      const head = Buffer.alloc(13);",
        "      head.writeUInt32BE(width, 0);",
        "      head.writeUInt32BE(height, 4);",
        "      head[8] = 8;",
        "      head[9] = 6;",
        "      const data = zlib.deflateSync(Buffer.concat(filtered), { level: 3 });",
        "      const png = Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), chunk('IHDR', head), chunk('IDAT', data), chunk('IEND', Buffer.alloc(0))]);",
        "      const bytes = new Uint8Array(png.buffer.slice(png.byteOffset, png.byteOffset + png.length));"
      ]
    ],
    [
      90,
      [
        "  const dipRows = Math.max(1, Math.floor(STRIP_PIXELS / Math.max(1, width) / scale));"
      ]
    ],
    [
      112,
      [
        "        const rows = Math.floor(bitmap.length / (width * 4));",
        "        if (rows < 1 || bitmap.length !== rows * width * 4) throw new Error('bitmap size mismatch');"
      ]
    ],
    [
      119,
      [
        "      if (sent !== height) throw new Error('bitmap size mismatch');"
      ]
    ]
  ],
  "src/desktop/capture-overlay.ts": [
    [
      29,
      [
        "const PNG_SIGNATURE = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];"
      ]
    ],
    [
      38,
      [
        "const MODIFIERS = new Set(['command', 'cmd', 'control', 'ctrl', 'commandorcontrol', 'cmdorctrl', 'alt', 'option', 'altgr', 'shift', 'super', 'meta']);",
        "const NAMED_KEY = /^(f([1-9]|1\\d|2[0-4])|space|tab|capslock|numlock|scrolllock|backspace|delete|insert|return|enter|up|down|left|right|home|end|pageup|pagedown|escape|esc|plus|num[0-9]|numdec|numadd|numsub|nummult|numdiv|volumeup|volumedown|volumemute|medianexttrack|mediaprevioustrack|mediastop|mediaplaypause|printscreen)$/i;",
        "const SINGLE_KEY = /^[A-Za-z0-9`~!@#$%^&*()_=[\\]{};:'\",.<>/?\\\\|-]$/;"
      ]
    ],
    [
      43,
      [
        "export function validAccelerator(text: unknown): text is string {",
        "  if (typeof text !== 'string' || text.length === 0 || text.length > 64) return false;",
        "  const parts = text.split('+');",
        "  if (parts.length < 2 || parts.some(part => part.length === 0)) return false;",
        "  const key = parts[parts.length - 1]!;",
        "  const modifiers = parts.slice(0, -1).map(part => part.toLowerCase());",
        "  if (modifiers.some(part => !MODIFIERS.has(part)) || new Set(modifiers).size !== modifiers.length) return false;",
        "  return SINGLE_KEY.test(key) || NAMED_KEY.test(key);",
        "}"
      ]
    ],
    [
      70,
      [
        "const isBytes = (value: unknown): value is Uint8Array => value instanceof Uint8Array;"
      ]
    ],
    [
      73,
      [
        "function parseShot(value: unknown): Shot | null {",
        "  if (!value || typeof value !== 'object') return null;",
        "  const { original, thumb, pxW, pxH } = value as Record<string, unknown>;",
        "  if (!isBytes(original) || original.length < 8 || original.length > BOARD_IMAGE_MAX_BYTES) return null;",
        "  if (!PNG_SIGNATURE.every((byte, index) => original[index] === byte)) return null;",
        "  if (typeof pxW !== 'number' || typeof pxH !== 'number' || !Number.isInteger(pxW) || !Number.isInteger(pxH)) return null;",
        "  if (pxW < 1 || pxH < 1 || pxW > BOARD_IMAGE_MAX_SIDE || pxH > BOARD_IMAGE_MAX_SIDE || pxW * pxH > BOARD_IMAGE_MAX_PIXELS) return null;",
        "  let small: Uint8Array | null = null;",
        "  if (isBytes(thumb)) {",
        "    const riff = thumb.length > 12 && thumb[0] === 0x52 && thumb[1] === 0x49 && thumb[2] === 0x46 && thumb[3] === 0x46",
        "      && thumb[8] === 0x57 && thumb[9] === 0x45 && thumb[10] === 0x42 && thumb[11] === 0x50;",
        "    // 썸네일이 틀리면 버리고 카드만 넣는다. 보드 화면이 원본에서 다시 만든다.",
        "    if (riff && thumb.length <= BOARD_THUMB_MAX_BYTES) small = thumb;",
        "  }",
        "  return { original, thumb: small, pxW, pxH };",
        "}"
      ]
    ],
    [
      91,
      [
        "function parseRegion(value: unknown): RecordRegion | null {",
        "  if (!value || typeof value !== 'object') return null;",
        "  const { frameW, frameH, x, y, w, h } = value as Record<string, unknown>;",
        "  if (typeof frameW !== 'number' || typeof frameH !== 'number' || !(frameW > 0) || !(frameH > 0)) return null;",
        "  if (typeof x !== 'number' || typeof y !== 'number' || typeof w !== 'number' || typeof h !== 'number') return null;",
        "  if (![x, y, w, h].every(Number.isFinite) || x < 0 || y < 0 || !(w > 0) || !(h > 0) || x + w > 1.0001 || y + h > 1.0001) return null;",
        "  return { x, y, w: Math.min(w, 1 - x), h: Math.min(h, 1 - y) };",
        "}"
      ]
    ]
  ],
  "src/shared/contracts.ts": [
    [
      145,
      [
        "export const BOARD_IMAGE_MAX_BYTES = 40 * 1024 * 1024;",
        "export const BOARD_IMAGE_MAX_SIDE = 16_384;",
        "export const BOARD_IMAGE_MAX_PIXELS = 40_000_000;",
        "export const BOARD_THUMB_SIDE = 768;",
        "export const BOARD_THUMB_MAX_BYTES = 2 * 1024 * 1024;"
      ]
    ]
  ]
};

function readPieces(file) {
  const source = readFileSync(join(copy, file), 'utf8');
  const lines = source.split(/\r?\n/);
  const worker = file.endsWith('board-png.ts')
    ? source.match(/^const WORKER_CODE = `\r?\n([\s\S]*?)^`;/m)[1].split(/\r?\n/) : [];
  return pinned[file].map(([start, expected]) => expected.map((line, i) => {
    const n = start + i;
    const actual = n >= 10 && n <= 76 && worker.length ? worker[n - 10] : lines[n - 1];
    assert.equal(actual, line, file + ':' + n);
    return actual;
  }).join('\n'));
}
const [strip, crcChunk, filter, done, dip, bitmap, sent] = readPieces('src/desktop/board-png.ts');
const workerRows = done.split('\n')[0];
const header = done.split('\n').slice(1, 6).join('\n');
const assembly = done.split('\n')[7];
const [signature, keys, accelerator, bytes, shot, region] = readPieces('src/desktop/capture-overlay.ts');
const limits = readPieces('src/shared/contracts.ts').join('\n').replace(/^export /gm, '');
const oracle = new Function('Buffer', stripTypeScriptTypes([
  strip, signature, limits, keys, accelerator.replace(/^export /, ''), bytes, shot, region,
  crcChunk.split('\n').slice(1).join('\n'),
  'function filterStrip(width, src) { const stride = width * 4; const filtered = [];',
  filter, 'return filtered[0]; }',
  'function ihdr(width, height) {', header, 'return head; }',
  'function file(width, height, data) {', header, assembly, 'return png; }',
  'function workerComplete(rows, height) { try {', workerRows, '} catch { return false; } return true; }',
  'function feedComplete(sent, height) { try {', sent, '} catch { return false; } return true; }',
  'function dipRowsFor(width, scale) {', dip, 'return dipRows; }',
  'function bitmapRows(width, bitmap) { try {', bitmap, 'return rows; } catch { return -1; } }',
].join('\n')) + `
return { STRIP_PIXELS, PNG_SIGNATURE, BOARD_IMAGE_MAX_BYTES, BOARD_IMAGE_MAX_SIDE,
 BOARD_IMAGE_MAX_PIXELS, BOARD_THUMB_MAX_BYTES, MODIFIERS, validAccelerator, parseShot,
 parseRegion, crc, chunk, filterStrip, ihdr, file, workerComplete, feedComplete, dipRowsFor, bitmapRows };
`)(Buffer);

const cases = [];
const hex = bytes => Buffer.from(bytes).toString('hex') || '-';
const add = (op, args, expected) => cases.push({ input: [op, ...args].join(' '), expected: String(expected) });
const num = n => Object.is(n, -0) ? '-0' : String(n);
const f64bits = n => { const b = Buffer.alloc(8); b.writeDoubleBE(n); return b.toString('hex'); };
function crc(data) {
  const expected = oracle.crc([data]);
  assert.equal(expected, zlibCrc(data));
  add('crc32', [hex(data)], expected);
}
function png(kind, data, width, height) {
  add('png_chunk', [hex(kind), hex(data)], hex(oracle.chunk(kind, data)));
  add('png_ihdr', [width, height], hex(oracle.ihdr(width, height)));
  add('png_file', [width, height, hex(data)], hex(oracle.file(width, height, data)));
}
function rows(width, data, height) {
  add('filter_strip', [width, hex(data)], hex(oracle.filterStrip(width, data)));
  const count = Math.floor(data.length / (width * 4));
  complete(count, height);
  add('bitmap_rows', [data.length, width], oracle.bitmapRows(width, data));
}
function complete(count, height) {
  const expected = oracle.workerComplete(count, height);
  assert.equal(oracle.feedComplete(count, height), expected);
  add('rows_complete', [count, height], +expected);
}
function dipRows(width, scale) {
  const n = oracle.dipRowsFor(Number(width), scale);
  add('dip_rows', [width, num(scale)], Number.isNaN(n) ? 1 : Math.min(n, 1e9));
}
const accel = text => add('valid_accelerator', [hex(text)], +oracle.validAccelerator(text));
function shotCase(o, t, w, h, object = true, originalBytes = true, thumbBytes = true) {
  const materialize = ([prefix, length]) => {
    const b = Buffer.alloc(length);
    prefix.copy(b);
    return b;
  };
  const value = object ? { original: originalBytes ? materialize(o) : [], thumb: thumbBytes ? materialize(t) : [],
    pxW: w, pxH: h } : null;
  const got = oracle.parseShot(value);
  const encode = ([prefix, length]) => hex(prefix) + ':' + length;
  const integer = Number.isInteger(w) && Number.isInteger(h);
  const i64 = n => !Number.isInteger(n) ? 0 : n >= 2 ** 63 ? '9223372036854775807'
    : n <= -(2 ** 63) ? '-9223372036854775808' : BigInt(n);
  add('parse_shot', [encode(o), encode(t), +object, +originalBytes, +thumbBytes, +integer,
    i64(w), i64(h)], got ? (got.thumb ? 2 : 1) : 0);
}
function regionCase(frameW, frameH, x, y, w, h, object = true, kd = false) {
  const allNumbers = [frameW, frameH, x, y, w, h].every(v => typeof v === 'number');
  const got = oracle.parseRegion(object ? { frameW, frameH, x, y, w, h } : null);
  if (kd) assert.ok(got && (got.w <= 0 || got.h <= 0), 'KD-1 must exercise TS acceptance');
  const expected = kd || !got ? '0' : '1 ' + [got.x, got.y, got.w, got.h].map(f64bits).join(' ');
  add('parse_region', [+object, +allNumbers, ...[frameW, frameH, x, y, w, h].map(v => num(Number(v)))], expected);
}

for (const name of ['strip_pixels', 'board_image_max_bytes', 'board_image_max_side',
  'board_image_max_pixels', 'board_thumb_max_bytes']) add(name, [], oracle[name.toUpperCase()]);
add('png_signature', [], hex(oracle.PNG_SIGNATURE));
const sig = Buffer.from(oracle.PNG_SIGNATURE);
const webp = Buffer.from('RIFF0000WEBP!');
const image = [sig, 8];
const thumb = [webp, 13];
const empty = Buffer.alloc(0);
crc(Buffer.from([0]));
png("IHDR", empty, 4294967295, 0);
png("IDAT", Buffer.from([0,255]), 0x01020304, 0x05060708);

for (const data of [empty, Buffer.from('123456789'), Buffer.from([255]), Buffer.from([0,255,2,4,255,0,1,255,9])]) {
  crc(data);
  for (const k of ['IDAT', 'IEND', 'a\0bc', 'éab', 'éé', '한a', '😀']) png(k, data, 0, 4294967295);
}
for (const width of [1, 2, 16384]) {
  for (const length of [0, width * 4 - 1, width * 4, width * 4 + 1, width * 8 + 3]) {
    const data = Buffer.from(Array.from({length}, (_, i) => (i * 251) & 255));
    rows(width, data, 2);
  }
}
for (const w of [-9223372036854775808n, -1, 0, 1, 16384, 1000000, 9223372036854775807n]) {
  for (const s of [-Infinity, -0, 0, 1e-20, -1, 0.5, 1, 1.25, 2, Infinity, NaN]) dipRows(w, s);
}
for (const [count, height] of [[0,0], [-1,0], [0,-1], [-1,-1], [16384,16384]]) complete(count, height);
for (const length of [4294967295, 4294967296, Number.MAX_SAFE_INTEGER]) {
  for (const width of [1, 16384]) add('bitmap_rows', [length, width], oracle.bitmapRows(width, {length}));
}
for (const mod of oracle.MODIFIERS) {
  accel(mod.toUpperCase() + '+f24');
  accel(mod + '+' + mod.toUpperCase() + '+A');
}
for (let b = 0; b < 128; b++) accel('Ctrl+' + String.fromCharCode(b));
for (let i = 0; i <= 25; i++) accel('Ctrl+F' + i);
for (const key of ['F01', '', '+A', 'é', '한', 'K', 'SPACE', 'Num0', 'Num9', 'Num10', 'PrintScreen',
  'MediaPreviousTrack', 'Enter\n', ' Ctrl', 'A ', '😀']) accel('Ctrl+' + key);
for (const text of ['', 'A', '+A', 'cmd+a', 'Ctrl+Shift+Z', 'Ctrl+Shift+ctrl+Z']) accel(text);
for (const key of ('space tab capslock numlock scrolllock backspace delete insert return enter up down ' +
  'left right home end pageup pagedown escape esc plus numdec numadd numsub nummult numdiv volumeup ' +
  'volumedown volumemute medianexttrack mediaprevioustrack mediastop mediaplaypause printscreen').split(' ')) {
  accel('Ctrl+' + key.toUpperCase());
}
for (let i = 0; i <= 9; i++) accel('Ctrl+NuM' + i);
const forms = [...oracle.MODIFIERS];
for (const length of [63, 64, 65]) {
  // Find a well-formed chord of exactly this length.
  let chord;
  for (let mask = 1; mask < 1 << forms.length; mask++) {
    const candidate = [...forms.filter((_, i) => mask & (1 << i)), 'MediaPreviousTrack'].join('+');
    if (candidate.length === length) { chord = candidate; break; }
  }
  assert.ok(chord);
  assert.equal(oracle.validAccelerator(chord), length <= 64);
  accel(chord);
}

for (const n of [7, 8, 9, ...[-1,0,1].map(d => oracle.BOARD_IMAGE_MAX_BYTES + d)]) shotCase([sig,n], thumb, 1, 1);
for (const n of [11,12,13,...[-1,0,1].map(d => oracle.BOARD_THUMB_MAX_BYTES + d)]) shotCase(image,[webp,n],1,1);
for (const w of [-1,0,1,16383,16384,16385,1.5,'1',NaN,Infinity,1e20,-1e20]) shotCase(image,thumb,w,1);
for (const [w,h] of [[11951,3347],[8000,5000],[3015,13267]]) shotCase(image,thumb,w,h);
for (const t of [0,1,2,3,8,9,10,11]) {
  const bad = Buffer.from(webp); bad[t] ^= 1;
  shotCase(image,[bad,13],1,1);
}
for (let i = 0; i < 8; i++) {
  const bad = Buffer.from(sig); bad[i] ^= 1;
  shotCase([bad,8],thumb,1,1);
}
for (const flags of [[false,true,true],[true,false,true],[true,true,false]]) shotCase(image,thumb,1,1,...flags);
for (const x of [1, 1.00005, 1.0001]) {
  regionCase(100, 100, x, 0, Number.MIN_VALUE, 0.5, true, true);
  regionCase(100, 100, 0, x, 0.5, Number.MIN_VALUE, true, true);
}
for (const x of [-0,-0.01,0.99,1.1,NaN,Infinity,'0']) regionCase(100, 100, x, 0, 0.01, 1.0001);
for (const fw of [-1,0,1,Infinity,NaN,'1']) regionCase(fw, 100, 0, 0, 1, 1);
for (const w of [-1,0,Number.MIN_VALUE,1,1.0001,1.0001000000000002,NaN,Infinity]) regionCase(100,100,0,0,w,1);
regionCase(100,100,0,0,1,1,false);

let state = Number(seed) >>> 0;
function next(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const randomBytes = length => Buffer.from(Array.from({length}, () => next(256)));
const mods = [...oracle.MODIFIERS];
for (let i = 0; i < Number(random); i++) {
  const data = randomBytes(next(256));
  crc(data);
  png(randomBytes(4).map(b => b & 127).toString('ascii'), data, next(2 ** 24), next(2 ** 24));
  rows(1 + next(16), data, next(10));
  dipRows(next(32769) - 16384, (next(1000) - 100) / 50);
  accel(mods[next(mods.length)] + (next(2) ? '+' : '++') + 'F' + next(26));
  shotCase(next(3) ? image : [randomBytes(8), 8], next(2) ? thumb : [randomBytes(13), 13],
    next(17000), next(17000));
  regionCase(1 + next(2000), 1 + next(2000), next(1200)/1000, next(1200)/1000,
    next(1000)/1000, next(1000)/1000);
}

console.log(JSON.stringify(cases));

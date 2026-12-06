import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [copy, seed, trials] = process.argv.slice(2);
// Lair 5f14b25b, line numbers are 1-based.
const pinned = {
  "src/backend/boards.ts": [
    [19,["export const UUID = /^[a-f\\d]{8}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{12}$/i;","const NAME_MAX = 60;"]],
    [26,["const ATTACH_MAX_BYTES = 20 * 1024 * 1024;","const ATTACH_MAX_SIDE = 16384;","const ATTACH_MAX_PIXELS = 16 * 1024 * 1024;"]],
    [31,["const INCOMING_NAME = /^[0-9a-f-]{36}\\.(png|clip)$/;"]],
    [33,["const COORD_LIMIT = 1_000_000;","const SIZE_LIMIT = 100_000;"]],
    [38,["const PNG_SIGNATURE = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];"]],
    [41,["function pngSize(bytes: Uint8Array): { width: number; height: number } | null {","  if (bytes.length < 33) return null;","  for (let index = 0; index < PNG_SIGNATURE.length; index++) if (bytes[index] !== PNG_SIGNATURE[index]) return null;","  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);","  if (view.getUint32(8) !== 13 || view.getUint32(12) !== 0x49484452) return null;","  return { width: view.getUint32(16), height: view.getUint32(20) };","}"]],
    [50,["function isWebp(bytes: Uint8Array): boolean {","  if (bytes.length < 12) return false;","  const tag = (from: number) => String.fromCharCode(bytes[from], bytes[from + 1], bytes[from + 2], bytes[from + 3]);","  return tag(0) === 'RIFF' && tag(8) === 'WEBP';","}"]],
    [56,["function boardIdOf(value: unknown, label = '보드'): string {","  if (typeof value !== 'string' || !UUID.test(value)) throw new WireError(label === '카드' ? wire('wireRecords.boards.checkCard') : wire('wireRecords.boards.checkBoard'), `${label}를 확인하세요.`);","  return value;","}"]],
    [61,["function cardIdsOf(value: unknown): string[] {","  if (!Array.isArray(value) || value.length > BOARD_MAX_CARDS || !value.every(id => typeof id === 'string' && UUID.test(id))) throw new WireError(wire('wireRecords.boards.checkCard'), '카드를 확인하세요.');","  return [...new Set(value as string[])];","}"]],
    [66,["function nameOf(value: unknown): string {","  if (typeof value !== 'string') throw new WireError(wire('wireRecords.boards.nameCheck'), '보드 이름을 확인하세요.');","  // eslint-disable-next-line no-control-regex","  const name = [...value.replace(/[\\u0000-\\u001f\\u007f]/g, ' ').trim()].slice(0, NAME_MAX).join('').trim();","  if (!name) throw new WireError(wire('wireRecords.boards.nameEmpty'), '보드 이름을 입력하세요.');","  return name;","}"]],
    [74,["function finite(value: unknown, limit: number): value is number { return typeof value === 'number' && Number.isFinite(value) && Math.abs(value) <= limit; }"]],
    [76,["function geometryOf(value: { x?: unknown; y?: unknown; w?: unknown; h?: unknown }): { x: number; y: number; w: number; h: number } {","  const { x, y, w, h } = value;","  if (!finite(x, COORD_LIMIT) || !finite(y, COORD_LIMIT) || !finite(w, SIZE_LIMIT) || !finite(h, SIZE_LIMIT) || w < 1 || h < 1) throw new WireError(wire('wireRecords.boards.geometryCheck'), '카드 위치와 크기를 확인하세요.');","  return { x, y, w, h };","}"]],
    [323,["  private checkImageSize(size: { width: number; height: number }): void {","    if (size.width < 1 || size.height < 1 || size.width > BOARD_IMAGE_MAX_SIDE || size.height > BOARD_IMAGE_MAX_SIDE","      || size.width * size.height > BOARD_IMAGE_MAX_PIXELS) {","      throw new WireError(wire('wireRecords.boards.imageTooLarge'), '그림이 너무 큽니다. 긴 변 16384px, 4천만 픽셀 이하만 넣을 수 있습니다.');","    }","  }"]],
    [345,["      if (!(value.original instanceof Uint8Array) || !value.original.byteLength || value.original.byteLength > BOARD_IMAGE_MAX_BYTES) {"]],
    [354,["    if (thumb !== null && (!(thumb instanceof Uint8Array) || !thumb.byteLength || thumb.byteLength > BOARD_THUMB_MAX_BYTES || !isWebp(thumb))) {"]],
    [549,["      if (info.size > ATTACH_MAX_BYTES || card.pxW > ATTACH_MAX_SIDE || card.pxH > ATTACH_MAX_SIDE || card.pxW * card.pxH > ATTACH_MAX_PIXELS) {"]]
  ],
  "src/shared/contracts.ts": [
    [142,["export const BOARD_MAX_CARDS = 500;","export const BOARD_MAX_BOARDS = 50;","export const BOARD_TEXT_MAX_CHARS = 20_000;","export const BOARD_IMAGE_MAX_BYTES = 40 * 1024 * 1024;","export const BOARD_IMAGE_MAX_SIDE = 16_384;","export const BOARD_IMAGE_MAX_PIXELS = 40_000_000;","export const BOARD_THUMB_SIDE = 768;","export const BOARD_THUMB_MAX_BYTES = 2 * 1024 * 1024;"]]
  ]
};

const sources = Object.fromEntries(Object.entries(pinned).map(([path, groups]) => {
  const lines = readFileSync(join(copy, path), 'utf8').split(/\r?\n/);
  for (const [start, expected] of groups) {
    expected.forEach((line, i) => assert.equal(lines[start + i - 1], line, `${path}:${start + i}`));
  }
  return [path, lines];
}));
const boards = sources['src/backend/boards.ts'];
const line = n => boards[n - 1];
const block = (lo, hi) => boards.slice(lo - 1, hi).join('\n');
const condition = n => {
  const match = line(n).match(/^\s*if \((.*)\) \{$/);
  assert.ok(match, `boards.ts:${n}`);
  return match[1];
};
const constants = sources['src/shared/contracts.ts'].slice(141, 149).join('\n');
const oracle = new Function("return " + stripTypeScriptTypes([
  "(() => {",
  constants.replaceAll('export const ', 'const '),
  block(19, 20).replace('export const ', 'const '), block(26, 28), line(31), block(33, 34),
  line(38), block(41, 47), block(50, 54), block(56, 80),
  block(323, 328).replace('private checkImageSize', 'function checkImageSize'),
  'class WireError extends Error {}',
  'const wire = (key: string) => key;',
  `function originalOk(original) { const value = { original }; return !(${condition(345)}); }`,
  `function thumbOk(thumb) { return !(${condition(354)}); }`,
  `function attachOk(info, card) { return !(${condition(549)}); }`,
  'return { UUID, INCOMING_NAME, pngSize, isWebp, boardIdOf, cardIdsOf, nameOf, geometryOf, checkImageSize, originalOk, thumbOk, attachOk }; })()',
].join('\n')))();

const codes = {
  'wireRecords.boards.checkBoard': 1,
  'wireRecords.boards.checkCard': 2,
  'wireRecords.boards.nameCheck': 1,
  'wireRecords.boards.nameEmpty': 2,
  'wireRecords.boards.geometryCheck': 1,
  'wireRecords.boards.imageTooLarge': 1,
};
function verdict(fn) {
  try { return [0, fn()]; }
  catch (error) {
    assert.ok(Object.hasOwn(codes, error.message), String(error));
    return [codes[error.message], null];
  }
}

// KD-2 is checked against the TS specification outside the integer lanes.
assert.deepEqual(oracle.geometryOf({ x: 0.5, y: -0.5, w: 1.5, h: 2.5 }),
  { x: 0.5, y: -0.5, w: 1.5, h: 2.5 });
assert.equal(verdict(() => oracle.geometryOf({ x: 0, y: 0, w: 0.5, h: 1 }))[0], 1);

const cases = [];
const flag = value => Number(Boolean(value));
const hex = value => Buffer.from(value).toString('hex');
function add(label, op, args, ...expected) {
  cases.push({ label, input: [op, ...args].join('\t'), expected: expected.join(' ') });
}
function ids(label, value) {
  const [code, kept] = verdict(() => oracle.cardIdsOf(value));
  const array = Array.isArray(value);
  const joined = array ? value.map(s => typeof s === 'string' && s && !s.includes('\n') ? s : '!').join('\n') : '';
  if (code === 0) add(label, 'cards', [1, hex(joined)], code, hex(kept.join('\n')));
  else add(label, 'cards_bad', [flag(array), hex(joined)], code);
}
function text(label, value) {
  const typed = typeof value === 'string';
  const args = [flag(typed), hex(typed ? value : '')];
  const [code, name] = verdict(() => oracle.nameOf(value));
  add(label, 'name', args, code, hex(name ?? ''));
}
function id(label, value) {
  const typed = typeof value === 'string';
  const args = [flag(typed), hex(typed ? value : '')];
  const board = verdict(() => oracle.boardIdOf(value))[0];
  const card = verdict(() => oracle.boardIdOf(value, '카드'))[0];
  add(label, 'id', args, flag(typed && oracle.UUID.test(value)), flag(typed && oracle.INCOMING_NAME.test(value)), board, card);
}
function geo(label, values) {
  const [x, y, w, h] = values;
  const [code] = verdict(() => oracle.geometryOf({ x, y, w, h }));
  const kinds = values.every(Number.isSafeInteger);
  add(label, 'geo', [flag(kinds), ...values.map(v => Number.isSafeInteger(v) ? v : 0)], code);
}
function png(w, h) {
  const head = Buffer.alloc(33);
  head.set([137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82]);
  head.writeUInt32BE(w, 16);
  head.writeUInt32BE(h, 20);
  return head;
}
function header(label, head) {
  const size = oracle.pngSize(head);
  add(label, 'head', [hex(head)], size?.width ?? -1, size?.height ?? -1, flag(oracle.isWebp(head)));
}
const webp = Buffer.from('RIFFxxxxWEBP');
function thumb(label, bytes, kind) {
  const head = kind === 'webp' ? webp.subarray(0, bytes) : Buffer.alloc(Math.min(bytes, 12));
  const value = kind === 'none' ? null : kind === 'wrong' ? {} : Buffer.alloc(bytes);
  if (value instanceof Uint8Array) value.set(head);
  add(label, 'thumb', [flag(value !== null), flag(value instanceof Uint8Array), bytes, hex(head)], flag(oracle.thumbOk(value)));
}
const original = new Uint8Array(40 * 1024 * 1024 + 1);
function limits(label, bytes, width, height) {
  const [size] = verdict(() => oracle.checkImageSize({ width, height }));
  add(label, 'limits', [bytes, width, height],
    flag(oracle.originalOk(original.subarray(0, bytes)) && size === 0),
    flag(oracle.attachOk({ size: bytes }, { pxW: width, pxH: height })));
}

const uuid = '01234567-89ab-cdef-0123-456789abcdef';
const upper = uuid.toUpperCase();
[uuid, upper, '', uuid + '\n', uuid.slice(1), uuid.replace('-', 'a'), uuid.replace('a', 'g'),
  uuid + '.png', uuid + '.clip', upper + '.png', uuid + '.PNG', '-'.repeat(36) + '.png',
  '-'.repeat(36) + '.clip', uuid + '.png\n', 7, null].forEach((v, i) => id('id:' + i, v));
[[], null, [uuid], [uuid, upper, uuid, upper], [uuid, ''], [uuid, 5], [uuid + '\n' + uuid],
  Array(499).fill(uuid), Array(500).fill(uuid), Array(501).fill(uuid)].forEach((v, i) => ids('cards:' + i, v));
['', 'a', ' ', '\0', '\x7f', null, ' \tA\0B\x7f C ', '\u0085x\u0085',
  '\u180ex\u180e', '😀'.repeat(61), 'x'.repeat(59) + '\u2000z', 'x'.repeat(59) + '\0z',
  'x'.repeat(58) + '\u2000😀z', 'é漢😀\uFEFF'].forEach((v, i) => text('name:' + i, v));
for (const cp of [0x20, 0xa0, 0x1680, ...Array.from({ length: 11 }, (_, i) => i + 0x2000),
  0x2028, 0x2029, 0x202f, 0x205f, 0x3000, 0xfeff]) {
  const ws = String.fromCodePoint(cp);
  text('trim:' + cp, ws + 'a' + ws);
  text('trim-only:' + cp, ws);
}
[[0, 0, 1, 1], [-1000000, 1000000, 100000, 1], [-1000001, 0, 1, 1], [0, 1000001, 1, 1],
  [0, 0, 0, 1], [0, 0, 1, 100001], ['0', 0, 1, 1], [NaN, 0, 1, 1], [Infinity, 0, 1, 1],
  [0, null, 1, 1]].forEach((v, i) => geo('geo:' + i, v));
for (const n of [0, 8, 12, 23, 24, 32, 33]) header('png:length:' + n, png(1920, 1080).subarray(0, n));
header('png:u32', png(0xffffffff, 0x80000000));
header('png:zero', png(0, 0));
for (let i = 0; i < 16; i++) {
  const head = png(1, 2);
  head[i] ^= 1;
  header('png:byte:' + i, head);
}
header('webp:yes', webp);
header('webp:short', webp.subarray(0, 11));
header('webp:bad', Buffer.from('RIFXxxxxWEBP'));
for (const [n, kind] of [[0, 'none'], [12, 'wrong'], [0, 'webp'], [11, 'webp'], [12, 'webp'],
  [12, 'bad'], [2097152, 'webp'], [2097153, 'webp']]) thumb(`thumb:${n}:${kind}`, n, kind);
[[0, 1, 1], [1, 0, 1], [1, 1, 0], [41943040, 1, 1], [41943041, 1, 1],
  [20971520, 16384, 1024], [20971521, 1, 1], [1, 16385, 1], [1, 1, 16385],
  [1, 16384, 1025], [1, 16000, 2500], [1, 16001, 2500], [1, 0xffffffff, 0xffffffff]]
  .forEach((v, i) => limits('limits:' + i, ...v));

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor((state / 2 ** 32) * n);
}
const alphabet = ['A', 'z', 'é', '한', '😀', '\0', '\n', '\x7f', '\u00a0', '\uFEFF', ' ', '\u0085'];
for (let i = 0; i < Number(trials); i++) {
  const fresh = uuid.slice(0, -8) + pick(2 ** 32).toString(16).padStart(8, '0');
  id('random-id:' + i, [fresh, fresh.toUpperCase(), fresh + '.png', 'g' + fresh.slice(1)][pick(4)]);
  const pool = [fresh, uuid, upper, pick(5) ? fresh.toUpperCase() : 'bad'];
  ids('random-cards:' + i, Array.from({ length: pick(35) }, () => pool[pick(pool.length)]));
  text('random-name:' + i, Array.from({ length: pick(100) }, () => alphabet[pick(alphabet.length)]).join(''));
  geo('random-geo:' + i, [pick(2000011) - 1000005, pick(2000011) - 1000005, pick(100006), pick(100006)]);
  const head = png(pick(2 ** 32), pick(2 ** 32));
  if (pick(3) === 0) head[pick(16)] ^= 1;
  header('random-head:' + i, head.subarray(0, pick(3) ? 33 : pick(33)));
  limits('random-limits:' + i, pick(original.length + 1), pick(17000), pick(17000));
}
console.log(JSON.stringify(cases));
console.error(`Lair 5f14b25b: ${cases.length - Number(trials) * 6} boundary + ${Number(trials) * 6} seeded cases`);

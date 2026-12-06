import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [copy, seed, random] = process.argv.slice(2);
const read = path => readFileSync(join(copy, 'src', path), 'utf8');
const page = read('desktop/browser/page-basics.ts');
const file = read('desktop/file-input.ts');
const shared = read('shared/preview-tab.ts');
function segment(source, start, end) {
  const from = source.indexOf(start);
  const to = source.indexOf(end, from + start.length);
  assert(from >= 0 && to > from, start);
  return source.slice(from, to);
}
function line(source, prefix) {
  const result = source.split('\n').find(value => value.startsWith(prefix));
  assert(result, prefix);
  return result;
}
function load(ts, result, names = [], values = []) {
  return Function(...names, stripTypeScriptTypes(ts) + '\nreturn ' + result)(...values);
}

const keyTable = load(segment(shared, 'export const PREVIEW_BROWSER_KEYS =', 'export type PreviewBrowserKeyAction')
  .replace('export const', 'const'), 'PREVIEW_BROWSER_KEYS');
const menuItems = load(line(shared, 'export const PREVIEW_PAGE_MENU_ITEMS').replace('export const', 'const'),
  'PREVIEW_PAGE_MENU_ITEMS');
const pageRules = load([
  line(page, 'const FIND_TEXT_MAX'),
  line(page, 'const LOCAL_OWNER'),
  line(page, 'const remoteOwner'),
  line(page, 'const REMOTE_MENU_HIDDEN'),
  line(page, 'const PUSHED_OWNERS_MAX'),
  segment(page, 'function tableAction(', '\n}\n') + '\n}',
  'const clip = (text: string) => {',
  line(page, '    const query = text.slice'),
  'return query.length; };',
  'const push = (state: {pushed: Map<number, number>}, pushed: {owner: number}) => {',
  segment(page, '      const count = state.pushed.get(', '      state.ownerChanges++'),
  'return [...state.pushed]; };',
].join('\n'), '{tableAction, remoteOwner, LOCAL_OWNER, REMOTE_MENU_HIDDEN, clip, push}',
['PREVIEW_BROWSER_KEYS'], [keyTable]);

let blob;
let decoded;
class HeaderBlob extends Blob {
  constructor(bytes, size) { super([bytes]); this.virtualSize = size; }
  get size() { return this.virtualSize; }
}
const clipboard = { read: async () => [{ types: ['image/png'], getType: async () => blob }] };
const nativeImage = { createFromBuffer: () => ({
  isEmpty: () => !decoded.readable,
  getSize: () => decoded.actual,
  toPNG: () => ({ length: decoded.size }),
}) };
const fileRules = load(segment(file, 'const UUID =', '\ntype CallBackendOptions').replace('export const', 'const')
  + segment(file, 'function imageDimensions(', '\n/** 원격 기기의 첨부').replace('export async', 'async'),
  '{UUID, LARGE_FILE, imageDimensions, clipboardPng}', ['clipboard', 'nativeImage', 't'], [clipboard, nativeImage, x => x]);
const errorName = {
  empty: 'Empty', over20: 'OverLimit', pngFormat: 'Format', imageTooLarge: 'Dimensions',
  unreadable: 'Unreadable', sizeMismatch: 'Mismatch', pngTooBig: 'Size',
};
async function clipboardResult(bytes, size, facts) {
  blob = new HeaderBlob(bytes, size);
  decoded = facts;
  try { await fileRules.clipboardPng(); return 'Accepted'; }
  catch (err) {
    const name = errorName[err.message.split('.').at(-1)];
    if (!name) throw err;
    return name;
  }
}

const cases = [];
const hex = value => Buffer.from(value).toString('hex') || '-';
const flag = value => Number(Boolean(value));
const emit = (label, input, expected) =>
  cases.push({ label, input: input.join(' '), expected: [String(expected)] });
const actions = {
  reload: 'Reload', 'reload-hard': 'ReloadHard', address: 'Address', back: 'Back', forward: 'Forward',
  'new-tab': 'NewTab', 'close-tab': 'CloseTab', 'next-tab': 'NextTab', 'previous-tab': 'PreviousTab',
  devtools: 'Devtools',
};
assert.deepEqual(Object.keys(keyTable), Object.keys(actions));
function keyCase(input, mac, rowAction) {
  const oracle = pageRules.tableAction(input, mac);
  if (rowAction) assert.equal(oracle, rowAction);
  const ascii = input.key.replace(/[A-Z]/g, char => char.toLowerCase());
  // KD-1 independent row specification. Fold only ASCII and preserve code precedence.
  const command = mac ? input.meta && !input.control : input.control && !input.meta;
  const allowed = { primary: command && !input.alt, 'primary-alt': command && input.alt,
    ctrl: input.control && !input.meta && !input.alt, none: !input.meta && !input.control && !input.alt,
    alt: input.alt && !input.meta && !input.control };
  const spec = Object.keys(keyTable).find(action => keyTable[action].some(row =>
    (!row.platform || row.platform === (mac ? 'mac' : 'other')) && Boolean(row.shift) === input.shift
    && allowed[row.mod] && (row.code ? row.code === input.code : row.key.toLowerCase() === ascii)));
  const kd = /[^\x00-\x7f]/u.test(input.key);
  if (!kd) assert.equal(spec ?? null, oracle);
  emit(rowAction ? 'row:' + rowAction : kd ? 'KD-1' : 'key',
    ['key', hex(input.key), hex(input.code), ...[mac, input.meta, input.control, input.alt, input.shift].map(flag)],
    actions[kd ? spec : oracle] ?? 'Miss');
}
const rows = Object.entries(keyTable).flatMap(([action, entries]) => entries.map(row => [action, row]));
assert.equal(rows.length, 19);
for (const [action, row] of rows) {
  const mac = row.platform !== 'other';
  const command = row.mod.startsWith('primary');
  keyCase({ key: row.code ? 'irrelevant' : row.key.toUpperCase(), code: row.code ?? '',
    meta: command && mac, control: row.mod === 'ctrl' || (command && !mac),
    alt: ['alt', 'primary-alt'].includes(row.mod), shift: Boolean(row.shift) }, mac, action);
}
for (const key of ['r','F5','l','[',']','ArrowLeft','ArrowRight','t','w','Tab','i','F12','K','İ','ß','ı','']) {
  for (const code of ['', 'BracketLeft', 'BracketRight', 'KeyI', 'keyi']) {
    for (let bits = 0; bits < 32; bits++) {
      keyCase({ key, code, meta: !!(bits & 1), control: !!(bits & 2), alt: !!(bits & 4), shift: !!(bits & 8) }, !!(bits & 16));
    }
  }
}
for (const owner of ['', pageRules.LOCAL_OWNER, 'remote:', 'a\u0000b', '한😀']) {
  emit('owner', ['owner', hex(owner)], hex(pageRules.remoteOwner(owner)));
}
for (const item of [...menuItems, '', 'Inspect']) {
  emit('menu', ['menu', hex(item)], flag(pageRules.REMOTE_MENU_HIDDEN.has(item)));
}
for (const query of ['', 'x', 'x'.repeat(999), 'x'.repeat(1000), 'x'.repeat(1001), 'x'.repeat(999) + '😀', '😀'.repeat(500)]) {
  emit('clip', ['clip', query.length], pageRules.clip(query));
}
function pushCase(order, owner) {
  const packed = order.map(pair => pair.join(':')).join(',') || '-';
  emit('push', ['push', owner, packed],
    pageRules.push({ pushed: new Map(order) }, { owner }).map(pair => pair.join(':')).join(','));
}
for (const length of [0, 1, 31, 32]) {
  for (const owner of [0, 1, 15, 31, 32, 33]) {
    pushCase(Array.from({ length }, (_, id) => [id, id + 1]), owner);
  }
}
pushCase([[1, 9007199254740991]], 1);
pushCase([[1, 9007199254740992]], 1);

const uuid = '01234567-89Ab-CdEf-0123-456789abcdef';
const uuidCase = text => emit('uuid', ['uuid', hex(text)], flag(fileRules.UUID.test(text)));
for (const text of ['', uuid, uuid + '\n', uuid + 'a', uuid.slice(1), uuid.toUpperCase()]) uuidCase(text);
for (let i = 0; i < uuid.length; i++) {
  for (const char of ['g', '-', '0', 'é']) uuidCase(uuid.slice(0, i) + char + uuid.slice(i + 1));
}
for (const n of [0, fileRules.LARGE_FILE - 1, fileRules.LARGE_FILE, fileRules.LARGE_FILE + 1]) {
  emit('large', ['large', n], flag(n >= fileRules.LARGE_FILE));
}
function dimsInput(w, h) {
  const valid = Number.isSafeInteger(w) && Number.isSafeInteger(h);
  return [Number.isSafeInteger(w) ? w : 1, Number.isSafeInteger(h) ? h : 1, flag(valid)];
}
function dimsCase(w, h) {
  let ok = true;
  try { fileRules.imageDimensions(w, h); } catch { ok = false; }
  const args = dimsInput(w, h);
  if (!args[2]) assert(!ok, 'KD-2 requires invalid host flag to reject');
  emit(args[2] ? 'dimensions' : 'KD-2', ['dims', ...args], flag(ok));
}
for (const w of [-1, 0, 1, 1024, 4096, 4097, 16384, 16385, Number.MAX_SAFE_INTEGER, 1.5, NaN, Infinity]) {
  for (const h of [0, 1, 1024, 4096, 16384, 16385, 1.5]) dimsCase(w, h);
}
function header(w, h) {
  const bytes = Buffer.alloc(33);
  Buffer.from('89504e470d0a1a0a0000000d49484452', 'hex').copy(bytes);
  bytes.writeUInt32BE(w, 16);
  bytes.writeUInt32BE(h, 20);
  return bytes;
}
async function pngCase(bytes, size, width, height) {
  const verdict = await clipboardResult(bytes, size, { readable: false });
  assert.notEqual(verdict, 'Accepted');
  emit('png', ['png', hex(bytes), size], verdict === 'Unreadable' ? width + ',' + height : verdict);
}
for (const [w, h] of [[1,1], [4096,4096], [4096,4097], [0,1], [1,0], [16384,1024], [16385,1], [4294967295,1]]) {
  await pngCase(header(w, h), 33, w, h);
}
for (const n of [0, 7, 16, 23, 24, 32, 33]) await pngCase(header(1, 1).subarray(0,n), n, 1, 1);
for (const n of [20971519, 20971520, 20971521]) await pngCase(header(1, 1), n, 1, 1);
for (let i = 0; i < 16; i++) {
  const bytes = header(1, 1);
  bytes[i] ^= 1;
  await pngCase(bytes, bytes.length, 1, 1);
}
for (const readable of [false, true]) {
  for (const [width, height] of [[1, 2], [2, 1], [0, 2], [1.5, 2]]) {
    for (const size of [0, 1, 20971520, 20971521]) {
      const verdict = await clipboardResult(header(1, 2), 33, { readable, actual: { width, height }, size });
      emit('output', ['output', 1, 2, ...dimsInput(width, height), flag(readable), size], verdict);
    }
  }
}
let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
for (let i = 0; i < Number(random); i++) {
  const length = pick(33);
  pushCase(Array.from({length}, (_, id) => [id, 1 + pick(1000)]), pick(40));
  const w = pick(22000), h = pick(22000);
  dimsCase(w, h);
  await pngCase(header(w, h), 33, w, h);
  const slot = pick(uuid.length);
  uuidCase(uuid.slice(0, slot) + '01abcG-_'[pick(8)] + uuid.slice(slot + 1));
  const [, row] = rows[pick(rows.length)];
  const bits = pick(32);
  keyCase({ key: row.key, code: row.code ?? '', meta: !!(bits & 1), control: !!(bits & 2),
    alt: !!(bits & 4), shift: !!(bits & 8) }, !!(bits & 16));
}
console.log(JSON.stringify(cases));

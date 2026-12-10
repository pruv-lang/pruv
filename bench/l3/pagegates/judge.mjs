import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [copy, seed, random] = process.argv.slice(2);
// the judged ranges of Lair dc75b4738: [first line, last line, sha256 of those lines joined with \n]
const RANGES = {
  'src/desktop/browser/page-basics.ts': [
    [25, 25, '2dc9dbcc812a4a51d729714a63b887976d0d75e3fbc09986eadb129b5841b4db'],
    [34, 59, '760866ce3294e116b45e9e0259153524d79084818196721648380dac8f6ebf5c'],
    [98, 99, '4c1fe21b95cc6cb0f26d08b1f40886baeb44403fa0bb078b8327277b2cc1c8be'],
    [312, 322, 'd118c161423067d7302a5615a033ddc6389a7b54c8ddb17a1034b31f59609a5c'],
    [341, 341, 'be3cb81b68355be83abaf1b0f3164c05940a23d8c89687b21ba4b3ef4359503e'],
    [499, 499, 'ba0ae2cace5af4d895902fa65b9f738481ab11fa38e5fe1acf68e2da68df2408'],
  ],
  'src/shared/preview-tab.ts': [
    [196, 196, '26da3eedc63a385569453f42a6ad09172dcc71b02e4e417d0abe17a43dc21a7e'],
    [197, 220, '97ccd75bdda367314bb1349faa7903faee8ea20a75ff35decf076636fddbe02b'],
    [255, 255, 'febc7af8dea060868eae4eac87866b41200ddffb02a85e7904b2fb7d1f1c8872'],
  ],
  'src/desktop/file-input.ts': [
    [15, 19, '971f5962191db712742f56d47e21fd5e40c4e00d2cc63d3dad43f742402fb4dd'],
    [44, 75, '5d1793bb4594216d357aed9277794dec35c553ef28aeda95e291af58998a8b44'],
    [138, 138, '110076eaf6ad0e4015e55f1a6848d7fe2515152f69ec8a06b92426fcf056c957'],
    [165, 165, '04b6ecb403a381a171ec5188a54ff18dc5df44c7d08afcbc8b139327d802b57f'],
  ],
};
const sources = {};
for (const [path, ranges] of Object.entries(RANGES)) {
  sources[path] = readFileSync(join(copy, path), 'utf8').split('\n');
  for (const [first, last, digest] of ranges) {
    assert.equal(createHash('sha256').update(sources[path].slice(first - 1, last).join('\n')).digest('hex'), digest,
      path + ':' + first);
  }
}
const lines = (path, first, last = first) => sources[path].slice(first - 1, last).join('\n');
const PAGE = 'src/desktop/browser/page-basics.ts';
const FILE = 'src/desktop/file-input.ts';
const SHARED = 'src/shared/preview-tab.ts';
function load(ts, result, names = [], values = []) {
  return Function(...names, stripTypeScriptTypes(ts) + '\nreturn ' + result)(...values);
}

const keyTable = load(lines(SHARED, 197, 220).replace('export const', 'const'), 'PREVIEW_BROWSER_KEYS');
const menuItems = load(lines(SHARED, 255).replace('export const', 'const'), 'PREVIEW_PAGE_MENU_ITEMS');
// the lines between the ranges are judge text that wraps the ranges into callable functions
const pageRules = load([
  lines(PAGE, 25),
  lines(PAGE, 34, 59),
  lines(PAGE, 98, 99),
  'const clip = (text: string) => {',
  lines(PAGE, 312),
  'return query.length; };',
  'const push = (state: {pushed: Map<number, number>}, pushed: {owner: number}) => {',
  lines(PAGE, 319, 322),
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
const fileRules = load([lines(FILE, 15, 19), lines(FILE, 44, 75), '  return png;', '}'].join('\n')
  .replace(/^export /gm, ''),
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
  'select-tab': 'select-tab', devtools: 'Devtools',
};
assert.deepEqual(Object.keys(keyTable), Object.keys(actions));
const verdict = found => !found ? 'null'
  : found.action === 'select-tab' ? 'select-tab:' + found.tab : actions[found.action];
function keyCase(input, mac, rowAction, label) {
  const oracle = verdict(pageRules.tableAction(input, mac));
  if (rowAction) assert.equal(oracle, rowAction);
  const ascii = input.key.replace(/[A-Z]/g, char => char.toLowerCase());
  // KD-1 independent row specification. Fold only ASCII and preserve code precedence.
  const command = mac ? input.meta && !input.control : input.control && !input.meta;
  const allowed = row => ({ primary: command && !input.alt, 'primary-alt': command && input.alt,
    ctrl: input.control && !input.meta && !input.alt,
    'ctrl-alt': input.control && input.alt && !input.meta && input.key === row.key,
    none: !input.meta && !input.control && !input.alt,
    alt: input.alt && !input.meta && !input.control })[row.mod];
  let spec = null;
  for (const action of Object.keys(keyTable)) {
    const row = keyTable[action].find(row =>
      (!row.platform || row.platform === (mac ? 'mac' : 'other')) && Boolean(row.shift) === input.shift
      && allowed(row) && (row.code ? row.code === input.code : row.key.toLowerCase() === ascii));
    if (row) { spec = { action, tab: row.tab }; break; }
  }
  const kd = /[^\x00-\x7f]/u.test(input.key);
  if (!kd) assert.equal(verdict(spec), oracle);
  emit(label ?? (rowAction ? 'row:' + rowAction : kd ? 'KD-1' : 'key'),
    ['key', hex(input.key), hex(input.code), ...[mac, input.meta, input.control, input.alt, input.shift].map(flag)],
    kd ? verdict(spec) : oracle);
}
const rows = Object.entries(keyTable).flatMap(([action, entries]) => entries.map(row => [action, row]));
assert.equal(rows.length, 37);
function rowInput(row) {
  const mac = row.platform !== 'other';
  const command = row.mod.startsWith('primary');
  const key = row.mod === 'ctrl-alt' || !row.code ? row.key : 'irrelevant';
  return [{ key: row.mod === 'ctrl-alt' || row.code ? key : key.toUpperCase(), code: row.code ?? '',
    meta: command && mac, control: ['ctrl', 'ctrl-alt'].includes(row.mod) || (command && !mac),
    alt: ['alt', 'ctrl-alt', 'primary-alt'].includes(row.mod), shift: Boolean(row.shift) }, mac];
}
const modifiers = bits => ({ meta: !!(bits & 1), control: !!(bits & 2), alt: !!(bits & 4), shift: !!(bits & 8) });
for (const [action, row] of rows) {
  const [input, mac] = rowInput(row);
  keyCase(input, mac, action === 'select-tab' ? 'select-tab:' + row.tab : actions[action]);
  for (let bits = 0; bits < 32; bits++) keyCase({ key: row.key, code: row.code ?? '', ...modifiers(bits) }, !!(bits & 16));
}
for (const key of ['r','F5','l','[',']','ArrowLeft','ArrowRight','t','w','Tab','i','F12','K','İ','ß','ı','']) {
  for (const code of ['', 'BracketLeft', 'BracketRight', 'KeyI', 'keyi']) {
    for (let bits = 0; bits < 32; bits++) keyCase({ key, code, ...modifiers(bits) }, !!(bits & 16));
  }
}
// digits with their own text, AltGr text, no text, and codes next to the table's
for (const code of [...Array.from({ length: 10 }, (_, n) => 'Digit' + n), 'Numpad1', 'digit1', '']) {
  for (const key of ['1','2','3','4','5','6','7','8','9','0','{','[','@','F12','i','']) {
    for (let bits = 0; bits < 32; bits++) keyCase({ key, code, ...modifiers(bits) }, !!(bits & 16));
  }
}
// LMAPWXWY-T1 fixed cases: control characters and other rare text around every table input
const ODD = [...Array.from({ length: 32 }, (_, n) => String.fromCharCode(n)), '"', '\\', '\u2028', '\u2029', '\ufeff'];
for (const [, row] of rows) {
  const [input, mac] = rowInput(row);
  keyCase({ ...input, key: '' }, mac, undefined, 'fixed');
  keyCase({ ...input, code: '' }, mac, undefined, 'fixed');
  for (const c of ODD) {
    for (const changed of [{ key: input.key + c }, { key: c + input.key }, { code: input.code + c }, { code: c + input.code }]) {
      keyCase({ ...input, ...changed }, mac, undefined, 'fixed');
    }
  }
}
for (const owner of ['', pageRules.LOCAL_OWNER, 'remote:', 'a\u0000b', '한😀']) {
  emit('owner', ['owner', hex(owner)], hex(pageRules.remoteOwner(owner)));
}
assert.equal(menuItems.length, 11);
for (const item of menuItems) {
  emit('menu', ['menu', hex(item)], flag(pageRules.REMOTE_MENU_HIDDEN.has(item)));
}
// a string outside the union is the host's to reject before the port; none of these is hidden by Lair either
for (const item of ['', 'Inspect', ...menuItems.flatMap(name => ODD.flatMap(c => [name + c, c + name]))]) {
  assert(!pageRules.REMOTE_MENU_HIDDEN.has(item));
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
for (const c of ODD) {
  for (const text of [uuid + c, c + uuid, uuid.slice(1) + c, c + uuid.slice(1)]) {
    emit('fixed', ['uuid', hex(text)], flag(fileRules.UUID.test(text)));
  }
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

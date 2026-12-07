import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const path = 'src/renderer/start-suggest.ts';
const pin = JSON.parse(readFileSync(new URL('./lair-lines.json', import.meta.url), 'utf8'));
const lines = readFileSync(join(process.argv[2], path), 'utf8').split(/\r?\n/);
for (const [n, expected] of Object.entries(pin.files[path])) {
  assert.equal(lines[n - 1], expected, pin.commit + ' ' + path + ':' + n);
}
const source = (lo, hi = lo) => {
  for (let n = lo; n <= hi; n++) assert(Object.hasOwn(pin.files[path], n));
  return lines.slice(lo - 1, hi).join('\n').replace(/^export /gm, '');
};

const language = 'ko';
const host = {
  MAX_ROWS: 10,
  candidates: [],
  chosen: new Set(),
  rowErrors: new Map(),
  app: { snapshot: null },
};
const compiled = stripTypeScriptTypes([
  '(function (host, language) {',
  'let { MAX_ROWS, candidates, chosen, rowErrors, app } = host;',
  'const uiLanguage = () => language;',
  'const persist = () => {};',
  source(55), source(62, 69), source(70, 73), source(76, 84),
  source(98, 107), source(110, 113),
  'return { baseName, norm,',
  '  merge(rows, folders, max) { MAX_ROWS = max; setSuggestions(rows, folders); return candidates; },',
  '  load(rows, snapshot) { candidates = rows; app.snapshot = snapshot; chosen.clear(); rowErrors.clear(); },',
  '  entries, suggestKey };',
  '})',
].join('\n'));
const lair = new Function('return ' + compiled)()(host, language);

const hex = value => Buffer.from(value, 'utf8').toString('hex') || '-';
const vec = values => [values.length, ...values.map(hex)];
function add(op, fields, expected) {
  console.log(JSON.stringify({ op, input: [op, ...fields].join(' '), expected }));
}

let seed = 0x8312baf9;
function pick(n) {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
  return (seed >>> 8) % n;
}

const paths = ['', '/', '//', '\\\\', 'c:', 'C:\\', 'C:\\a\\', 'c:/A//',
  '\\\\srv\\Share\\', '//srv/x///', '/a/b/', '/a//b//', 'a', 'A\\B', '1:\\x',
  'é:\\x', 'C:\\Z/A\\/b\\', '/a\\', 'd;\\X', '/한/글/', 'C:\\é/한\\', '/😀/é\\'];
const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 /\\:-_.';
for (let n = 0; n <= 260; n++) {
  const prefix = ['', '/', '//', 'Z:\\', '\\\\'][n % 5].slice(0, n);
  const tail = Array.from({ length: n - prefix.length }, () => alphabet[pick(alphabet.length)]).join('');
  paths.push(prefix + tail);
}
for (const path of paths) {
  add('base_name', [hex(path)], hex(lair.baseName(path)));
  add('norm_key', [hex(path)], hex(lair.norm(path)));
}

function merge(rows, folders, max) {
  const input = rows.map(([folder, stamp]) => {
    const row = { folder, name: lair.baseName(folder) };
    if (stamp !== null) {
      row.lastAt = new Date(stamp).toISOString();
      assert.equal(Date.parse(row.lastAt), stamp);
    }
    return row;
  });
  const kept = lair.merge(input, folders, max).map(item => {
    const row = input.indexOf(item);
    if (row !== -1) return row;
    const folder = folders.indexOf(item.folder);
    assert(folder >= 0);
    return rows.length + folder;
  });
  add('merge_suggestions', [max, rows.length, ...rows.flatMap(([folder, stamp]) =>
    [hex(folder), stamp ?? '-']), ...vec(folders)], kept.join(','));
}

function visible(folders, registered, workspace = '') {
  const candidates = folders.map((folder, index) => ({ folder, index }));
  lair.load(candidates, { projects: registered.map(path => ({ path })), workspace: { path: workspace } });
  const skip = workspace ? [...registered, workspace] : registered;
  add('visible_rows', [...vec(folders), ...vec(skip)],
    lair.entries().map(entry => entry.item.index).join(','));
}

const boundary = [['C:\\A\\', null], ['c:/a', 1], ['/old', -8640000000000000],
  ['/new', 8640000000000000], ['/same', 8640000000000000], ['/none', null]];
for (let max = 0; max <= 12; max++) merge(boundary, ['c:/A/', '/cache/', '/cache'], max);
visible(['C:\\A\\', '/ab///', '/a', '/a'], ['c:/a', '/ab'], '/A');
visible(['C:\\A\\', '/ab///', '/a'], ['C:\\a\\'], '/ab/');
visible([''], ['']);
visible([], []);
const pool = ['', '/a', '/a/', '/A', 'C:\\X\\', 'c:/x', 'C:/X/', '\\\\Srv\\Share', '//srv/share/', 'a\\'];
const stamps = [null, null, 0, 1, -1, 8640000000000000, -8640000000000000];
const folder = () => pool[pick(pool.length)];
for (let r = 0; r <= 8; r++) {
  for (let f = 0; f <= 8; f++) {
    for (let mode = 0; mode < 4; mode++) {
      const rows = Array.from({ length: r }, (_, i) => [
        folder(), [() => stamps[pick(stamps.length)], () => i, () => 8 - i, () => 7][mode](),
      ]);
      const folders = Array.from({ length: f }, folder);
      merge(rows, folders, mode === 0 ? 10 : pick(13));
      visible(folders, rows.map(([path]) => path), mode === 1 ? folder() : '');
    }
  }
}

function key(rows) {
  lair.load(rows.map(([folder]) => ({ folder })), { projects: [], workspace: { path: '' } });
  for (const [key, on, error] of rows) {
    assert.equal(lair.norm(key), key);
    if (on) host.chosen.add(key);
    if (error) host.rowErrors.set(key, null);
  }
  const actual = lair.suggestKey();
  const prefix = language + '|';
  if (rows.length) assert(actual.startsWith(prefix));
  else assert.equal(actual, '');
  add('suggest_key', [rows.length, ...rows.flatMap(([key, on, error]) =>
    [hex(key), Number(on), Number(error)])], hex(actual.slice(prefix.length)));
}

key([]);
const keys = ['', ':', ',', 'a:b,c', '/글', 'a|b'];
for (let n = 1; n <= 6; n++) {
  for (let mask = 0; mask < 1 << (2 * n); mask++) {
    key(keys.slice(0, n).map((key, i) => [key, Boolean(mask & (1 << (2 * i))),
      Boolean(mask & (1 << (2 * i + 1)))]));
  }
}

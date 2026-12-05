import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [copy, seed, random] = process.argv.slice(2);

// Each digest pins every byte of the indicated source lines, including whitespace.
const pinned = [
  ['shared/conversation-color.ts', 5, 5, '76ab35591f040fb81c7c403affeacadb68d6dfea857be9e88f2c2d3bbf760e05'],
  ['shared/conversation-color.ts', 9, 9, '35c51651aeb598887ffce098156004160a59667ca2d4c2ecb03828e50e1a5b76'],
  ['shared/theme-catalog.ts', 25, 124, '54b1fc8a9a8930ee8bc60d17e1b47419be9a0c7c72b71a2bd5ad9b43a4cc000a'],
  ['shared/theme-catalog.ts', 130, 130, 'a6812a827f214da407c684a225e8dea6aa29af83997e7f0e3657b1d127c11ece'],
  ['logic/theme-fonts.ts', 3, 4, '64b1e6dee08dc635a2fdd8fc036c7e91e83886a16db6b0a21d55b6b6d4cb10e1'],
  ['logic/theme-values.ts', 39, 73, '35dab9a086f9eba5245bbdcae1e07bde5f2c5a5c0fbad1e8de5adc4c81ebbb48'],
  ['logic/theme-values.ts', 90, 101, '38bf0bfe9f7fab16ee65cba39ac42c011ce6f48b80490b61a3a1bb71d1d9bc40'],
  ['logic/theme-values.ts', 201, 205, 'af02aa46f2d362b53710c9ff6b90c5130f7f713cb370e1831282b0a34098739a'],
  ['logic/theme-values.ts', 420, 423, '6d0d70a136df37d92c2cd87c8af1f432347869ad50d24a0a2b5867c0caee4117'],
  ['logic/theme-apply.ts', 10, 125, 'a710c7177af6d33eef60a36ba3aef9963f4882589a6fa8bce2728226c726640b'],
];
const pieces = pinned.map(([path, first, last, digest]) => {
  const lines = readFileSync(join(copy, 'src', path), 'utf8').split(/\r?\n/);
  const piece = lines.slice(first - 1, last).join('\n');
  assert.equal(createHash('sha256').update(piece).digest('hex'), digest, path + ':' + first + '-' + last);
  return piece;
});
const body = stripTypeScriptTypes(pieces.join('\n').replace(/^export /gm, ''));
const oracle = new Function(body + '\nreturn { THEME_TOKENS, THEME_ICON_SETS, THEME_BG_AREAS, THEME_APPLY_VAR_NAMES, buildThemeApply, parseColor, cssValueOf, themeAssetUrl };')();

const cases = [];
const hex = value => Buffer.from(value, 'utf8').toString('hex') || '-';
const list = (values, encode = value => value) => [values.length, ...values.map(encode)];
function add(entry, args, expected, cell, difference) {
  cases.push({input: [entry, ...args].join(' '), expected: String(expected), cell, difference});
}

function color(value, cell) {
  const result = oracle.parseColor(value);
  add('parse_color', [hex(value)], result ?
    [1, result.r, result.g, result.b, Math.round(result.a * 255)].join(' ') : '0 0 0 0 0', cell);
}
for (const value of ['', '#', '#000', '#ABC', '#1a2b', '#123ABC', '#DEADBEEF', '#fFfF',
  '#12', '#12345', '#1234567', '#123456789', '#0g0', ' #abc', '#abc\n', 'rgb(0,0,0)',
  'RGBA( 1 , 2 , 3 , 2 )', 'rgb(1 2 3)', 'rgba(1 2 3/.5)', 'rgB(1.5 2.5 3.5/999%)',
  '\t\nrgb(1\v2\f3\r)\t', 'rgb(1,2,3/4)', 'rgb(1 2,3)', 'rgb(1 2 3//1)', 'rgb(1 2 3 / )',
  'rgb(1,2,3,  )', 'rgb(1 2 3 4)', 'rgb(1+2+3)', 'rgb(1. 2 3)', 'rgb(. 2 3)',
  'rgb(0000 1 2)', 'rgb(1.0000000 1 2)', 'rgb(1 2 3 / .1 %)', 'rgb((1 2 3))',
  'rgb(255.000001 0 0)', 'rgb(255.000000 254.5 .5)', 'rgb(0.499999 0.500001 0)',
  'rgb(1 2 3' + ' '.repeat(55) + ')', 'rgb(1 2 3' + ' '.repeat(56) + ')']) color(value);
for (const half of [1, 3, 5, 7, 9]) {
  color('rgba(1,2,3,0.' + half + ')');
  color('rgb(1 2 3 / ' + half * 10 + '%)');
}
for (const value of ['#123', '#deadbeef', 'rgb(.5 128.5 255 / 50%)', 'rgba(1, 2, 3, .7)']) {
  color(value, 'parse_color-M');
}

// KD-1. Independently check the ASCII whitespace rule and prove the fixture diverges.
for (const value of ['\u00a0rgb(1 2 3)', 'rgb(1\u20032 3)', 'rgb(1,2,\u20283)', 'rgb(1 2 3)\ufeff']) {
  assert.ok(oracle.parseColor(value));
  const ascii = /^[\x09-\x0d\x20]*rgba?\([\x09-\x0d\x20.,/%0-9]+\)[\x09-\x0d\x20]*$/i;
  assert.equal(ascii.test(value), false);
  add('parse_color', [hex(value)], '0 0 0 0 0', undefined, 'KD-1');
}

const kindOf = value => typeof value === 'string' ? 0 : Array.isArray(value) ? 3 : Number.isInteger(value) ? 1 : 2;
const rowKind = row => ['color', 'length', 'number', 'font', 'enum'].indexOf(row.kind);
function fields(values) {
  const local = [], names = [];
  const rows = values.map(value => {
    const kind = kindOf(value);
    const start = names.length;
    if (kind === 3) for (const font of value) {
      local.push(+Object.hasOwn(font, 'local'));
      names.push(font.local ?? font.file);
    }
    return [kind, kind === 0 || kind === 2 ? String(value) : '', kind === 1 ? value : 0, start, names.length - start];
  });
  return {rows, local, names};
}
function css(row, value) {
  const {rows: [[kind, text, integer, start, count]], local, names} = fields([value]);
  add('css_value', [rowKind(row), kind, hex(text), integer, start, count, ...list(local), ...list(names, hex)],
    hex(oracle.cssValueOf(row, value)));
}
function theme() {
  return {id: 't-0123456789ab', revision: 3, values: {}, light: {}, dark: {}, backgrounds: {}};
}
function font(value) {
  const file = theme();
  if (Array.isArray(value)) file.values['font.terminal'] = value;
  const {rows: [[kind, , , start, count]], local, names} = fields([value ?? '']);
  const result = oracle.buildThemeApply(file).terminalFont;
  add('terminal_font', [kind, start, count, ...list(local), ...list(names, hex)], hex(result === null ? '' : '+' + result));
}
function asset(kind, name, id, web, cell) {
  const which = ['img', 'font', 'target', 'icons'][kind];
  add('asset_url', [kind, hex(name), hex(id), +web], hex(oracle.themeAssetUrl(which, name, id, web)), cell);
}
function icons(value, scale) {
  const file = theme();
  file.values['icons.set'] = value;
  file.values['icons.scale'] = scale;
  const result = oracle.buildThemeApply(file);
  add('icon_set_code', [+(typeof value === 'string'), hex(String(value ?? ''))],
    oracle.THEME_ICON_SETS.indexOf(result.iconSet));
  add('icon_scale_present', [+(typeof scale === 'number'), +Number.isFinite(scale)], +(result.iconScale !== null));
}
function attrs(flags) {
  const file = theme();
  const attributeKeys = ['title.sidebar', 'title.pane', 'text.scale', 'text.bodyScale', 'text.monoScale'];
  for (const [index, area] of ['window', 'sidebar', 'chat', 'panel'].entries()) {
    if (flags[index]) file.backgrounds[area] = {image: 'image.png'};
  }
  for (let i = 0; i < 5; i++) if (flags[4 + i]) file[['values', 'light', 'dark'][i % 3]][attributeKeys[i]] = '#abc';
  const result = oracle.buildThemeApply(file).attrs;
  const bits = ['layers', 'windowImage', 'title', 'text', 'setImage', 'sidebarImage', 'panelImage'];
  add('theme_attrs', flags.map(Number), bits.reduce((mask, name, i) => mask | (+result[name] << i), 0));
}
function colorKey(file, difference) {
  const maps = [file.values, file.light, file.dark];
  const keys = maps.flatMap(Object.keys);
  const jsons = keys.map(key => JSON.stringify(maps.map(map => map[key])));
  const ts = oracle.buildThemeApply(file).colorKey;
  let expected = ts;
  if (difference) {
    const compareBytes = (a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b));
    expected = [...new Set(keys)].filter(key => key.startsWith('code.') || key.startsWith('terminal.'))
      .sort(compareBytes).map(key => key + '=' + jsons[keys.indexOf(key)]).join(';');
    assert.notEqual(ts, expected);
  }
  add('color_key', [...list(keys, hex), ...list(jsons, hex)], hex(expected), undefined, difference);
}
const fits = ['cover', 'contain', 'tile', 'center'];
function themeVars(file, scheme, web, cell) {
  const maps = [file.values, file.light, file.dark];
  const entries = maps.flatMap((map, layer) => Object.entries(map).map(([key, val]) => ({key, val, layer})));
  const {rows, local, names} = fields(entries.map(e => e.val));
  const backgrounds = oracle.THEME_BG_AREAS.map(area => file.backgrounds[area] ?? {});
  const bg = (key, encode) => list(backgrounds.map(row => row[key] ?? ''), encode);
  const result = oracle.buildThemeApply(file, web)[scheme === 0 ? 'light' : 'dark'];
  const flat = Object.entries(result).flat();
  add('theme_vars', [
    ...list(entries.map(e => e.key), hex), ...list(entries.map(e => e.layer)),
    ...list(rows.map(row => row[0])), ...list(rows.map(row => row[1]), hex), ...list(rows.map(row => row[2])),
    ...list(rows.map(row => row[3])), ...list(rows.map(row => row[4])), ...list(local), ...list(names, hex),
    ...bg('image', hex), ...bg('opacity', value => hex(String(value))), ...bg('fit', value => fits.indexOf(value)),
    ...bg('position', hex), ...bg('blur', value => hex(String(value))), hex(file.id), scheme, +web,
  ], flat.length === 0 ? '-' : flat.map(hex).join(' '), cell);
}
function member(name) {
  add('is_apply_var', [hex(name)], +oracle.THEME_APPLY_VAR_NAMES.has(name));
}

for (const name of oracle.THEME_APPLY_VAR_NAMES) {
  member(name);
  member(name + '-missing');
}
for (const name of ['', '--term-{scheme}-bg', 'WARN-RGB', '😀']) member(name);
for (let mask = 0; mask < 512; mask++) attrs(Array.from({length: 9}, (_, i) => !!(mask & (1 << i))));
const sampleFont = [{local: '한글 Font'}, {file: '0123456789abcdef'}, {local: 'A'}, {local: 'B'}];
for (const value of [undefined, '#fff', 1, [], [{local: 'A'}], sampleFont]) font(value);
for (const value of [...oracle.THEME_ICON_SETS, 'REGULAR', '', 3, undefined]) {
  for (const scale of [undefined, NaN, Infinity, -Infinity, '1', 0, 1.25]) icons(value, scale);
}
for (const web of [false, true]) for (let kind = 0; kind < 4; kind++) {
  asset(kind, '', '', web);
  asset(kind, '0123456789abcdef.png', 't-0123456789ab', web, 'asset_url-M');
  asset(kind, '한/é"😀', 'test', web);
}

function sampleValue(row, salt) {
  if (row.kind === 'font') return sampleFont.slice(0, 1 + salt % 4);
  if (row.kind === 'enum') return row.options[salt % row.options.length];
  if (row.kind === 'number') return salt % 2 ? row.min : row.max;
  if (row.kind === 'length') return salt % 2 ? row.min : row.max;
  return '#' + (salt * 973 % 0x1000000).toString(16).padStart(6, '0') + 'ff';
}
const full = theme();
for (const [i, row] of oracle.THEME_TOKENS.entries()) {
  const value = sampleValue(row, i);
  css(row, value);
  full.values[row.key] = value;
  if (row.scheme === 'per') {
    full.light[row.key] = sampleValue(row, i + 1);
    full.dark[row.key] = sampleValue(row, i + 2);
  }
}
for (const [i, area] of oracle.THEME_BG_AREAS.entries()) {
  full.backgrounds[area] = {image: '0123456789abcdef.png', opacity: 0.12 + i / 100, fit: fits[i], position: 'top', blur: i};
}
themeVars(theme(), 0, false);
themeVars(theme(), 1, true);
themeVars(full, 0, false, 'theme_vars-L');
themeVars(full, 1, true, 'theme_vars-L');
colorKey(full);
colorKey(theme());
const custom = theme();
custom.values['code.\ue000'] = '#123';
custom.light['code.😀'] = '#345';
custom.dark['code.\ue000'] = '#456';
colorKey(custom, 'KD-2');
const boundary = theme();
boundary.values['code.'] = '#123';
boundary.light['accent.action'] = 'rgb(1.5 2.5 3.5)';
boundary.values['status.warn'] = '#123';
boundary.dark['status.warn'] = 'invalid';
boundary.values['terminal.background'] = '#321';
boundary.dark['terminal.background'] = '#432';
boundary.backgrounds.window = {image: 'a.png', opacity: 1, fit: 'unknown', position: 'bottom', blur: 24};
boundary.backgrounds.sidebar = {image: '', opacity: 1, fit: 'tile', position: 'top', blur: 10};
themeVars(boundary, 0, true);
themeVars(boundary, 1, false);
const singleton = theme();
singleton.values['code.'] = '#123';
colorKey(singleton);

let state = Number(seed) >>> 0;
function next(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
for (let i = 0; i < Number(random); i++) {
  const rgb = [next(256), next(256), next(256)];
  color(next(2) ? 'rgb(' + rgb.join(' ') + ' / ' + next(121) + '%)' : 'rgba(' + rgb.join(',') + ',' + next(10) / 10 + ')');
  color('rgb(' + next(300) + ' .123456 ' + next(256) + (next(2) ? ')' : ',)'));
  const row = oracle.THEME_TOKENS[next(oracle.THEME_TOKENS.length)];
  css(row, sampleValue(row, next(1000)));
  member(next(2) ? row.vars[0]?.replace('{scheme}', 'dark') ?? '' : 'var-' + next(1000));
  font(next(2) ? sampleFont.slice(0, next(5)) : next(20));
  asset(next(4), 'asset-' + next(1000), 'theme-' + next(1000), !!next(2));
  icons(oracle.THEME_ICON_SETS[next(8)], next(2) ? next(200) / 100 : String(next(2)));
  attrs(Array.from({length: 9}, () => !!next(2)));
  const file = theme();
  for (let j = 0, n = next(25); j < n; j++) {
    const token = oracle.THEME_TOKENS[next(oracle.THEME_TOKENS.length)];
    const map = token.scheme === 'per' ? ['values', 'light', 'dark'][next(3)] : 'values';
    file[map][token.key] = sampleValue(token, next(1000));
  }
  colorKey(file);
  themeVars(file, next(2), !!next(2));
}

console.log(JSON.stringify(cases));

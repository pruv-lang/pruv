import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

// Judged Lair ranges: path, first line, last line, sha256 prefix of those lines.
// No Lair source text is kept in this file.
const RANGES = [
  ['src/shared/preview-tab.ts', 194, 220, '83dc31c0233ae689'],
  ['src/renderer/browser-shortcuts.ts', 73, 73, '222aa5a981ae5462'],
  ['src/renderer/browser-shortcuts.ts', 86, 111, '5f07dfce447d2552'],
  ['src/renderer/capture-shortcut.ts', 15, 19, '2f5e515b0d1a2d50'],
  ['src/renderer/capture-shortcut.ts', 25, 49, '899b170b5e78f594'],
];

const [sourceDir, work, step, answers, lane] = process.argv.slice(2);

function oracle() {
  const snippets = RANGES.map(([path, first, last, digest]) => {
    const part = readFileSync(join(sourceDir, path), 'utf8').split('\n').slice(first - 1, last).join('\n');
    assert(createHash('sha256').update(part).digest('hex').startsWith(digest), path + ':' + first + '-' + last);
    return part;
  });
  // The two host facts (platform, web client) are stubs of this judge.
  const ts = [
    'type BrowserKeyAction = string;',
    'let MAC_KEYS = false;',
    'let WEB = false;',
    'const isWebClient = () => WEB;',
    'export function setHost(mac: boolean, web: boolean) { MAC_KEYS = mac; WEB = web; }',
    ...snippets,
    'export { acceleratorOf, KEY_BY_CODE };',
  ].join('\n');
  const js = stripTypeScriptTypes(ts, { mode: 'strip' });
  return import('data:text/javascript;base64,' + Buffer.from(js).toString('base64'));
}

const asciiLower = text => text.replace(/[A-Z]/g, c => c.toLowerCase());
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const modifiers = ['Control', 'Shift', 'Alt', 'Meta', 'AltGraph', 'OS'];
const bits = (mask, count) => Array.from({length: count}, (_, bit) => Boolean(mask & (1 << bit)));

function kd1(table) {
  const literals = [...new Set(Object.values(table).flat().filter(r => !r.code).map(r => r.key.toLowerCase()))];
  let checks = 0;
  for (const literal of literals) {
    for (let pos = 0; pos < literal.length; pos++) {
      for (let point = 0; point <= 0xffff; point++) {
        const key = literal.slice(0, pos) + String.fromCharCode(point) + literal.slice(pos + 1);
        // The expected port match for each substitution is the ASCII byte fold.
        assert.equal(key.toLowerCase() === literal, asciiLower(key) === literal,
          JSON.stringify({literal, key, pos, point}));
        checks++;
      }
    }
  }
  // A non-ASCII scalar could only contribute to an ASCII table hit by
  // lowering to an all-ASCII substring. Check all non-ASCII code points,
  // including lone surrogates. Contextual final sigma stays non-ASCII.
  const substrings = new Set(literals.flatMap(key =>
    [...key].flatMap((_, start) => [...key.slice(start)].map((__, n) => key.slice(start, start + n + 1)))));
  for (let point = 128; point <= 0x10ffff; point++) {
    const lower = String.fromCodePoint(point).toLowerCase();
    assert(lower.length > 0 && !substrings.has(lower), 'KD-1 U+' + point.toString(16));
  }
  console.log('KD-1: ' + checks + ' BMP substitutions agree; all non-ASCII code points audited');
}

function* cases(table, codes, proto, seed, randomCount) {
  const rows = Object.values(table).flat();
  assert.equal(rows.length, 37);
  assert.equal(table['select-tab'].length, 18);
  for (const row of rows) {
    for (let flags = 0; flags < 128; flags++) {
      const [mac, metaKey, ctrlKey, altKey, shiftKey, typing, isComposing] = bits(flags, 7);
      const code = row.code ?? 'Unrelated';
      const lower = row.key.toLowerCase();
      const variants = [
        [row.key, code], [lower, code], [row.key.toUpperCase(), code],
        ['x' + lower, code], [lower + 'x', code], ['', code],
        [lower, code.toLowerCase()], [lower, code + 'X'],
        [lower, ''], ['İ' + lower.slice(1), code], ['K' + lower.slice(1), code],
        [lower.replaceAll('i', 'İ'), code], [lower.replaceAll('k', 'K'), code],
        ['😀' + lower.slice(1), code],
      ];
      for (const [key, physical] of variants) {
        for (const keyCode of [0, 229]) {
          yield ['B', mac, {key, code: physical, metaKey, ctrlKey, altKey, shiftKey, isComposing, keyCode}, typing];
        }
      }
    }
  }
  const range = (n, fn) => Array.from({length: n}, (_, i) => fn(i));
  const captureCodes = [
    ...codes, ...proto, ...range(26, i => 'Key' + String.fromCharCode(65 + i)),
    ...range(10, i => 'Digit' + i), ...range(26, i => 'F' + i), ...range(10, i => 'Numpad' + i),
    '', 'KeyAA', 'Keya', 'Key', 'Key@', 'Key[', 'Digit', 'Digit00', 'Digit/', 'Digit:',
    'F', 'F01', 'F24x', 'xF24', 'Numpad', 'Numpad00', 'NumpadA', 'Numpad/', 'Numpad:',
    'Keyİ', 'KeyK', 'Key😀', 'Digit０', 'Numpad９', 'F２', 'Énter', 'KeyA\n',
  ];
  for (const code of captureCodes) {
    for (const key of ['a', ...modifiers, 'control', 'AltGraphx', 'İ', 'K']) {
      for (let flags = 0; flags < 32; flags++) {
        const [mac, metaKey, ctrlKey, altKey, shiftKey] = bits(flags, 5);
        yield ['A', mac, {key, code, metaKey, ctrlKey, altKey, shiftKey}];
      }
    }
  }
  let state = seed >>> 0;
  const next = () => (state = (Math.imul(state, 1664525) + 1013904223) >>> 0);
  const pick = array => array[(next() >>> 8) % array.length];
  const keys = [...rows.map(r => r.key), ...modifiers, '', 'é', 'K', 'İ', '😀', 'unknown'];
  for (let i = 0; i < randomCount; i++) {
    const [mac, metaKey, ctrlKey, altKey, shiftKey, isComposing, typing, altGraph, web] = bits(next() >>> 16, 9);
    const key = pick(keys), code = pick(captureCodes);
    const event = {key, code, metaKey, ctrlKey, altKey, shiftKey, isComposing, keyCode: pick([0, 228, 229, 230, -1]), altGraph, web};
    yield ['B', mac, event, typing];
    yield ['A', mac, event];
  }
}

// Tab-number keys: every modifier set that matters, on both platforms.
function* tabCases(table) {
  const sets = [
    {ctrlKey: true}, {ctrlKey: true, altKey: true}, {ctrlKey: true, altKey: true, altGraph: true},
    {ctrlKey: true, metaKey: true}, {ctrlKey: true, shiftKey: true}, {altKey: true},
  ];
  const base = {metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, keyCode: 0, altGraph: false};
  const inputs = [
    ...table['select-tab'].flatMap(row => [[row.key, row.code], ['!', row.code], ['Tab', row.code]]),
    ...['Digit0', 'Numpad1', 'digit1', 'Digit10', 'Digit', 'Digit1 ', 'xDigit1', 'DIGIT9'].map(code => ['1', code]),
  ];
  for (const [key, code] of inputs) {
    for (const set of sets) {
      for (let flags = 0; flags < 16; flags++) {
        const [mac, web, typing, isComposing] = bits(flags, 4);
        yield ['B', mac, {...base, ...set, key, code, isComposing, web}, typing];
      }
    }
  }
  // An event without getModifierState counts as not AltGraph.
  for (const row of table['select-tab']) {
    for (const set of sets) {
      for (const mac of [false, true]) {
        yield ['B', mac, {...base, ...set, key: row.key, code: row.code, isComposing: false, web: false, noState: true}, false];
      }
    }
  }
}

// Fixed cases: odd characters around the key and the code of hit rows, and empty texts.
function* fixedCases() {
  const odd = [...Array.from({length: 32}, (_, i) => String.fromCharCode(i)), '"', '\\', '\u2028', '\u2029', '\ufeff'];
  const base = {metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, isComposing: false, keyCode: 0, altGraph: false, web: false};
  const hits = [
    ['5', 'Digit5', true, {ctrlKey: true}],
    ['i', 'KeyI', true, {metaKey: true, altKey: true}],
    [']', 'BracketRight', true, {metaKey: true, shiftKey: true}],
    ['F5', 'F5', false, {}],
  ];
  for (const [key, code, mac, set] of hits) {
    const texts = [[key, code], ['', code], [key, ''], ['', '']];
    for (const c of odd) texts.push([key + c, code], [c + key, code], [key, code + c], [key, c + code]);
    for (const [k, physical] of texts) {
      const event = {...base, ...set, key: k, code: physical};
      yield ['B', mac, event, false];
      yield ['A', mac, event];
    }
  }
}

function normalize(result) {
  if (result === null) return 'null';
  if ('error' in result) {
    assert(['invalid', 'needModifier'].includes(result.error));
    return result.error;
  }
  return 'O' + hex(result.accelerator);
}

function kd2(event, oracleAnswer) {
  // Modifier-only keys win before lookup, including inherited names.
  if (modifiers.includes(event.key)) {
    assert.equal(oracleAnswer, 'null');
    return 'null';
  }
  const modified = event.metaKey || event.ctrlKey || event.altKey || event.shiftKey;
  assert(modified ? oracleAnswer.startsWith('O') : oracleAnswer === 'needModifier');
  return 'invalid';
}

if (step === 'prepare') {
  const ts = await oracle();
  const table = ts.PREVIEW_BROWSER_KEYS;
  const codes = Object.keys(ts.KEY_BY_CODE);
  const proto = Object.getOwnPropertyNames(Object.prototype).filter(
    name => !Object.hasOwn(ts.KEY_BY_CODE, name) && ts.KEY_BY_CODE[name]);
  kd1(table);
  const actionOrder = ['reload', 'reload-hard', 'address', 'back', 'forward',
    'new-tab', 'close-tab', 'next-tab', 'previous-tab', 'select-tab', 'devtools'];
  assert.deepEqual(Object.keys(table), actionOrder);
  const inputs = [], expected = [];
  const results = new Set(['null', ...actionOrder.filter(a => a !== 'select-tab'),
    ...['1', '2', '3', '4', '5', '6', '7', '8', 'last'].map(tab => 'select-tab:' + tab)]);
  const seen = new Set();
  let known = 0, browser = 0, capture = 0, tabs = 0, fixed = 0;
  function* all() {
    yield* cases(table, codes, proto, Number(answers), Number(lane));
    for (const c of tabCases(table)) { tabs++; yield c; }
    for (const c of fixedCases()) { fixed++; yield c; }
  }
  for (const [kind, mac, event, typing] of all()) {
    const {key, code, metaKey, ctrlKey, altKey, shiftKey, isComposing, keyCode, altGraph, web, noState} = event;
    // Without getModifierState the host reports alt_graph false.
    const flags = [mac, metaKey, ctrlKey, altKey, shiftKey, isComposing, typing, altGraph && !noState, web, noState]
      .reduce((mask, enabled, bit) => mask | (Number(Boolean(enabled)) << bit), 0);
    inputs.push([kind, hex(key), hex(code), flags, keyCode ?? 0].join(' '));
    ts.setHost(mac, Boolean(web));
    const state = noState ? {} : {getModifierState: name => name === 'AltGraph' && Boolean(altGraph)};
    if (kind === 'B') {
      const action = String(ts.browserKeyAction({...event, ...state}, typing));
      assert(results.has(action), action);
      seen.add(action);
      expected.push(action);
      browser++;
    } else {
      const raw = normalize(ts.acceleratorOf(event, mac));
      const answer = proto.includes(code) ? kd2(event, raw) : raw;
      known += Number(answer !== raw);
      expected.push(answer);
      capture++;
    }
  }
  assert.equal(seen.size, results.size, 'every result occurs');
  writeFileSync(join(work, 'cases.txt'), inputs.join('\n') + '\n');
  writeFileSync(join(work, 'expected.txt'), expected.join('\n') + '\n');
  console.log(browser + ' browser + ' + capture + ' accelerator cases (' + tabs + ' tab-key, ' + fixed + ' fixed), ' + known + ' KD-2 differences');
} else if (step === 'check') {
  const readLines = path => readFileSync(path, 'utf8').trimEnd().split('\n');
  const expected = readLines(join(work, 'expected.txt'));
  const actual = readLines(answers);
  assert.equal(actual.length, expected.length);
  const inputs = readLines(join(work, 'cases.txt'));
  let mismatches = 0;
  for (let i = 0; i < expected.length; i++) {
    const got = actual[i].split(' ')[Number(lane)];
    if (got !== expected[i]) {
      if (mismatches < 4) console.error('case ' + i + ' (' + inputs[i] + '): expected ' + expected[i] + ', got ' + got);
      mismatches++;
    }
  }
  console.log(expected.length + ' cases, ' + mismatches + ' unexplained differences');
  process.exitCode = Number(mismatches !== 0);
} else {
  throw new Error('Expected prepare or check');
}

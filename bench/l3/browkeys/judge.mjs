import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

// Exact pinned lines, including source comments encoded as string data.
const EXCERPTS = [
  [
    "src/shared/preview-tab.ts",
    [
      [
        188,
        [
          "export interface PreviewBrowserKey { key: string; shift?: boolean; mod: 'primary' | 'none' | 'alt' | 'ctrl' | 'primary-alt'; platform?: 'mac' | 'other'; code?: string }",
          "export const PREVIEW_BROWSER_KEYS = {",
          "  reload: [{ key: 'r', mod: 'primary' }, { key: 'F5', mod: 'none' }],",
          "  'reload-hard': [{ key: 'r', shift: true, mod: 'primary' }, { key: 'F5', shift: true, mod: 'none' }, { key: 'F5', mod: 'primary', platform: 'other' }],",
          "  address: [{ key: 'l', mod: 'primary' }],",
          "  back: [{ key: '[', mod: 'primary', platform: 'mac' }, { key: 'ArrowLeft', mod: 'alt', platform: 'other' }],",
          "  forward: [{ key: ']', mod: 'primary', platform: 'mac' }, { key: 'ArrowRight', mod: 'alt', platform: 'other' }],",
          "  'new-tab': [{ key: 't', mod: 'primary' }],",
          "  'close-tab': [{ key: 'w', mod: 'primary' }],",
          "  'next-tab': [{ key: 'Tab', mod: 'ctrl' }, { key: ']', code: 'BracketRight', shift: true, mod: 'primary' }],",
          "  'previous-tab': [{ key: 'Tab', shift: true, mod: 'ctrl' }, { key: '[', code: 'BracketLeft', shift: true, mod: 'primary' }],",
          "  devtools: [{ key: 'i', code: 'KeyI', mod: 'primary-alt', platform: 'mac' }, { key: 'i', shift: true, mod: 'primary', platform: 'other' }, { key: 'F12', mod: 'none' }],",
          "} as const satisfies Record<string, readonly PreviewBrowserKey[]>;"
        ]
      ]
    ]
  ],
  [
    "src/renderer/browser-shortcuts.ts",
    [
      [
        58,
        [
          "const composing = (event: KeyboardEvent): boolean => event.isComposing || event.keyCode === 229;"
        ]
      ],
      [
        71,
        [
          "export function browserKeyAction(event: KeyboardEvent, typing: boolean): BrowserKeyAction | null {",
          "  if (composing(event)) return null;",
          "  const key = event.key.toLowerCase();",
          "  const platform = MAC_KEYS ? 'mac' : 'other';",
          "  const command = MAC_KEYS ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;",
          "  // \ud0a4 \ud45c(shared/preview-tab.ts)\ub97c \uc77d\uc5b4 \ub9de\ucd98\ub2e4. \ud45c\uc758 \ub3d9\uc791 \uc774\ub984\uc774 \uace7 BrowserKeyAction \uc774\ub2e4.",
          "  for (const action of Object.keys(PREVIEW_BROWSER_KEYS) as BrowserKeyAction[]) {",
          "    for (const row of PREVIEW_BROWSER_KEYS[action] as readonly PreviewBrowserKey[]) {",
          "      if (row.platform && row.platform !== platform) continue;",
          "      if ((row.code ? row.code !== event.code : row.key.toLowerCase() !== key) || Boolean(row.shift) !== event.shiftKey) continue;",
          "      const modOk = row.mod === 'primary' ? command && !event.altKey",
          "        : row.mod === 'primary-alt' ? command && event.altKey",
          "        : row.mod === 'ctrl' ? event.ctrlKey && !event.metaKey && !event.altKey",
          "        : row.mod === 'none' ? !event.ctrlKey && !event.metaKey && !event.altKey",
          "        : event.altKey && !event.ctrlKey && !event.metaKey && !typing;",
          "      if (modOk) return action;",
          "    }",
          "  }",
          "  return null;",
          "}"
        ]
      ]
    ]
  ],
  [
    "src/renderer/capture-shortcut.ts",
    [
      [
        15,
        [
          "const KEY_BY_CODE: Record<string, string> = {",
          "  Space: 'Space', Enter: 'Return', Tab: 'Tab', Backspace: 'Backspace', Delete: 'Delete', Insert: 'Insert', Home: 'Home', End: 'End', PageUp: 'PageUp', PageDown: 'PageDown',",
          "  ArrowUp: 'Up', ArrowDown: 'Down', ArrowLeft: 'Left', ArrowRight: 'Right',",
          "  Minus: '-', Equal: '=', Comma: ',', Period: '.', Slash: '/', Semicolon: ';', Quote: \"'\", BracketLeft: '[', BracketRight: ']', Backslash: '\\\\', Backquote: '`',",
          "};"
        ]
      ],
      [
        25,
        [
          "function acceleratorOf(event: KeyboardEvent, mac: boolean): { accelerator: string } | { error: 'needModifier' | 'invalid' } | null {",
          "  if (['Control', 'Shift', 'Alt', 'Meta', 'AltGraph', 'OS'].includes(event.key)) return null;",
          "  const mods: string[] = [];",
          "  if (mac) {",
          "    if (event.metaKey) mods.push('Command');",
          "    if (event.ctrlKey) mods.push('Control');",
          "  } else {",
          "    if (event.ctrlKey) mods.push('Control');",
          "    if (event.metaKey) mods.push('Super');",
          "  }",
          "  if (event.altKey) mods.push('Alt');",
          "  if (event.shiftKey) mods.push('Shift');",
          "  const code = event.code;",
          "  let key = KEY_BY_CODE[code] ?? '';",
          "  if (!key) {",
          "    const letter = /^Key([A-Z])$/.exec(code);",
          "    const digit = /^Digit([0-9])$/.exec(code);",
          "    const fn = /^F([1-9]|1[0-9]|2[0-4])$/.exec(code);",
          "    const pad = /^Numpad([0-9])$/.exec(code);",
          "    key = letter ? letter[1] : digit ? digit[1] : fn ? code : pad ? `num${pad[1]}` : '';",
          "  }",
          "  if (!key) return { error: 'invalid' };",
          "  if (!mods.length) return { error: 'needModifier' };",
          "  return { accelerator: [...mods, key].join('+') };",
          "}"
        ]
      ]
    ]
  ]
];

const [sourceDir, work, step, answers, lane] = process.argv.slice(2);

function oracle() {
  const snippets = EXCERPTS.map(([path, sections]) => {
    const actual = readFileSync(join(sourceDir, path), 'utf8').split(/\r?\n/);
    return sections.flatMap(([start, lines]) => lines.map((line, offset) => {
      assert.equal(actual[start + offset - 1], line, path + ':' + (start + offset));
      return line;
    })).join('\n');
  });
  const ts = [
    snippets[0],
    'type BrowserKeyAction = keyof typeof PREVIEW_BROWSER_KEYS;',
    'let MAC_KEYS = false;',
    'export function setMac(value: boolean) { MAC_KEYS = value; }',
    snippets[1], snippets[2],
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
  assert.equal(rows.length, 19);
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
    const [mac, metaKey, ctrlKey, altKey, shiftKey, isComposing, typing] = bits(next() >>> 16, 7);
    const key = pick(keys), code = pick(captureCodes);
    const event = {key, code, metaKey, ctrlKey, altKey, shiftKey, isComposing, keyCode: pick([0, 228, 229, 230, -1])};
    yield ['B', mac, event, typing];
    yield ['A', mac, event];
  }
}

function normalize(result) {
  if (result === null) return 'E0';
  if ('error' in result) {
    assert(['invalid', 'needModifier'].includes(result.error));
    return result.error === 'invalid' ? 'E1' : 'E2';
  }
  return 'O' + hex(result.accelerator);
}

function kd2(event, oracleAnswer) {
  // Modifier-only keys win before lookup, including inherited names.
  if (modifiers.includes(event.key)) {
    assert.equal(oracleAnswer, 'E0');
    return 'E0';
  }
  const modified = event.metaKey || event.ctrlKey || event.altKey || event.shiftKey;
  assert(modified ? oracleAnswer.startsWith('O') : oracleAnswer === 'E2');
  return 'E1';
}

if (step === 'prepare') {
  const ts = await oracle();
  const table = ts.PREVIEW_BROWSER_KEYS;
  const codes = Object.keys(ts.KEY_BY_CODE);
  const proto = Object.getOwnPropertyNames(Object.prototype).filter(
    name => !Object.hasOwn(ts.KEY_BY_CODE, name) && ts.KEY_BY_CODE[name]);
  kd1(table);
  const actionOrder = ['reload', 'reload-hard', 'address', 'back', 'forward',
    'new-tab', 'close-tab', 'next-tab', 'previous-tab', 'devtools'];
  assert.deepEqual(Object.keys(table), actionOrder);
  const inputs = [], expected = [];
  let known = 0, browser = 0, capture = 0;
  for (const [kind, mac, event, typing] of cases(table, codes, proto, Number(answers), Number(lane))) {
    const {key, code, metaKey, ctrlKey, altKey, shiftKey, isComposing, keyCode} = event;
    const flags = [mac, metaKey, ctrlKey, altKey, shiftKey, isComposing, typing]
      .reduce((mask, enabled, bit) => mask | (Number(Boolean(enabled)) << bit), 0);
    inputs.push([kind, hex(key), hex(code), flags, keyCode ?? 0].join(' '));
    ts.setMac(mac);
    if (kind === 'B') {
      const action = ts.browserKeyAction(event, typing);
      assert(action === null || actionOrder.includes(action));
      expected.push(String(actionOrder.indexOf(action) + 1));
      browser++;
    } else {
      const raw = normalize(ts.acceleratorOf(event, mac));
      const answer = proto.includes(code) ? kd2(event, raw) : raw;
      known += Number(answer !== raw);
      expected.push(answer);
      capture++;
    }
  }
  writeFileSync(join(work, 'cases.txt'), inputs.join('\n') + '\n');
  writeFileSync(join(work, 'expected.txt'), expected.join('\n') + '\n');
  console.log(browser + ' browser + ' + capture + ' accelerator cases, ' + known + ' KD-2 differences');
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

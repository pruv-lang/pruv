import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [copy, seed, random] = process.argv.slice(2);
// LMAP-PX: exact lines from Lair 15d7f777 (asserted line by line below).
const pinned =
{
  "src/desktop/browser/remote-view.ts": [
    [
      20,
      [
        "const REMOTE_SHOT_SIDE = 1280;",
        "const REMOTE_SHOT_SIDE_MAX = 2560;"
      ]
    ],
    [
      23,
      [
        "const REMOTE_SHOT_QUALITY = 80;",
        "const REMOTE_SHOT_QUALITY_LEGACY = 70;"
      ]
    ],
    [
      26,
      [
        "const REMOTE_EMU_SLACK = 4;"
      ]
    ],
    [
      30,
      [
        "const REMOTE_TEXT_MAX = 2000;",
        "const REMOTE_MODIFIER_BITS = { alt: 1, control: 2, meta: 4, shift: 8 } as const;"
      ]
    ],
    [
      44,
      [
        "export function jpegSize(base64: string): { width: number; height: number } | null {",
        "  const bytes = Buffer.from(base64.slice(0, 4096), 'base64');",
        "  if (bytes.length < 4 || bytes[0] !== 0xff || bytes[1] !== 0xd8) return null;",
        "  let at = 2;",
        "  while (at + 4 <= bytes.length) {",
        "    if (bytes[at] !== 0xff) return null;",
        "    const marker = bytes[at + 1]!;",
        "    if (marker === 0xff) { at += 1; continue; }",
        "    if (marker === 0xc0 || marker === 0xc1 || marker === 0xc2) {",
        "      if (at + 9 > bytes.length) return null;",
        "      const height = bytes.readUInt16BE(at + 5);",
        "      const width = bytes.readUInt16BE(at + 7);",
        "      return width > 0 && height > 0 ? { width, height } : null;",
        "    }",
        "    if (marker === 0xd8 || marker === 0x01 || (marker >= 0xd0 && marker <= 0xd7)) { at += 2; continue; }",
        "    at += 2 + bytes.readUInt16BE(at + 2);",
        "  }",
        "  return null;",
        "}"
      ]
    ],
    [
      201,
      [
        "    const longSide = Math.max(css.width, css.height);",
        "    let dsf = Math.min(2, Math.max(1, view.scale));",
        "    if (longSide * dsf > REMOTE_SHOT_SIDE_MAX) dsf = Math.max(0.5, REMOTE_SHOT_SIDE_MAX / longSide);",
        "    const near = (a: number, b: number): boolean => Math.abs(a - b) <= REMOTE_EMU_SLACK;"
      ]
    ],
    [
      207,
      [
        "    if (tab.emulated && kept.emu && tab.emuSize === kept.emu && near(kept.emu.width, css.width) && near(kept.emu.height, css.height) && Math.abs(kept.scale - dsf) <= 0.01) return;"
      ]
    ],
    [
      266,
      [
        "    const side = view ? Math.min(REMOTE_SHOT_SIDE_MAX, Math.max(REMOTE_SHOT_SIDE, Math.round(Math.max(view.width, view.height) * view.scale))) : REMOTE_SHOT_SIDE;"
      ]
    ],
    [
      277,
      [
        "      if (data && size && Math.max(size.width, size.height) <= side + REMOTE_EMU_SLACK) {"
      ]
    ],
    [
      303,
      [
        "    const points = input.type === 'text' ? Array.from(input.text) : [];",
        "    if (points.length > REMOTE_TEXT_TOTAL_MAX) throw new BrowserInputError('remoteTextLong', { max: REMOTE_TEXT_TOTAL_MAX });"
      ]
    ],
    [
      307,
      [
        "    if ((input.type === 'mouse' && input.phase === 'down' || input.type === 'key' || input.type === 'text') && !tab.info.takeover && !tab.human && agentUses(tab)) {"
      ]
    ],
    [
      313,
      [
        "    if (!(input.type === 'mouse' && input.phase === 'move')) noteGiveBackInput(tab, (input.type === 'mouse' && input.phase === 'down') || input.type === 'wheel' || input.type === 'key' || input.type === 'text');"
      ]
    ],
    [
      326,
      [
        "    if (input.type === 'mouse' && input.button === 'right' && input.press && input.phase !== 'move') pageRemote.rightPress(tab, input.press, input.phase, genBefore);"
      ]
    ],
    [
      342,
      [
        "      for (let at = 0; at < points.length; at += REMOTE_TEXT_MAX) await dispatch('Input.insertText', { text: points.slice(at, at + REMOTE_TEXT_MAX).join('') });"
      ]
    ],
    [
      346,
      [
        "      const modifiers = (input.modifiers ?? []).reduce((bits, name) => bits | (REMOTE_MODIFIER_BITS[name] ?? 0), 0);"
      ]
    ],
    [
      348,
      [
        "      const text = keySpecOf.text && !(modifiers & (REMOTE_MODIFIER_BITS.alt | REMOTE_MODIFIER_BITS.control | REMOTE_MODIFIER_BITS.meta)) ? keySpecOf.text : undefined;"
      ]
    ],
    [
      352,
      [
        "      const chord = modifiers & (mac ? REMOTE_MODIFIER_BITS.meta : REMOTE_MODIFIER_BITS.control) && !(modifiers & (REMOTE_MODIFIER_BITS.shift | REMOTE_MODIFIER_BITS.alt));",
        "      const shiftedRedo = mac && !!(modifiers & REMOTE_MODIFIER_BITS.meta) && !(modifiers & (REMOTE_MODIFIER_BITS.control | REMOTE_MODIFIER_BITS.alt)) && modifiers & REMOTE_MODIFIER_BITS.shift && keySpecOf.key.toLowerCase() === 'z';",
        "      const commandOf: Record<string, string> = { a: 'selectAll', c: 'copy', x: 'cut', z: 'undo', y: 'redo' };",
        "      const named = chord ? commandOf[keySpecOf.key.toLowerCase()] : shiftedRedo ? 'redo' : undefined;"
      ]
    ],
    [
      364,
      [
        "    const width = Number(view?.clientWidth);",
        "    const height = Number(view?.clientHeight);",
        "    if (!Number.isFinite(width) || !Number.isFinite(height) || width <= 0 || height <= 0) throw new WireError(wire('wireRemote.browser.captureEmpty'), t('desktopBrowser.error.captureEmpty'));",
        "    const unit = (value: number): number => Number.isFinite(value) ? Math.min(1, Math.max(0, value)) : 0;",
        "    const x = unit(input.x) * width;",
        "    const y = unit(input.y) * height;"
      ]
    ],
    [
      374,
      [
        "    const pressedBits = { left: 1, right: 2, middle: 4 } as const;",
        "    const named = input.button ?? (input.phase === 'move' ? undefined : 'left');",
        "    const buttons = input.phase === 'up' ? 0 : named ? pressedBits[named] : 0;",
        "    const clickCount = input.phase === 'move' ? 0 : Math.max(1, Math.min(3, Math.round(input.clickCount ?? 1)));",
        "    const type = input.phase === 'down' ? 'mousePressed' : input.phase === 'up' ? 'mouseReleased' : 'mouseMoved';"
      ]
    ],
    [
      407,
      [
        "  const unitOf = (value: number): number => Number.isFinite(value) ? Math.min(1, Math.max(0, value)) : 0;"
      ]
    ],
    [
      432,
      [
        "    const left = unitOf(rect.x / width);",
        "    const top = unitOf(rect.y / height);",
        "    const box = { x: left, y: top, width: Math.max(0, unitOf((rect.x + rect.width) / width) - left), height: Math.max(0, unitOf((rect.y + rect.height) / height) - top) };"
      ]
    ],
    [
      451,
      [
        "      const left = unitOf(rect.x);",
        "      const top = unitOf(rect.y);",
        "      const css = { x: left * width, y: top * height, width: Math.min(unitOf(rect.width), 1 - left) * width, height: Math.min(unitOf(rect.height), 1 - top) * height };"
      ]
    ]
  ],
  "src/shared/input-limits.ts": [
    [
      5,
      [
        "export const REMOTE_TEXT_TOTAL_MAX = 20000;"
      ]
    ]
  ]
}
;

const files = {};
for (const file of Object.keys(pinned)) {
  const lines = readFileSync(join(copy, file), 'utf8').split(/\r?\n/);
  for (const [start, expected] of pinned[file]) {
    expected.forEach((line, i) => assert.equal(lines[start + i - 1], line, file + ':' + (start + i)));
  }
  files[file] = lines;
}
const rv = files['src/desktop/browser/remote-view.ts'];
const L = n => rv[n - 1];
const range = (a, b) => rv.slice(a - 1, b).join('\n');
const match = (n, re) => { const m = L(n).match(re); assert.ok(m, 'line ' + n + ' shape'); return m[1]; };
const takeover = match(307, /^\s*if \((\(.*?\)) && !tab\.info\.takeover/);
const note = match(313, /^\s*if \((.*?)\) noteGiveBackInput\(tab, /);
const touch = match(313, /noteGiveBackInput\(tab, (.*)\);$/);
const pressed = match(326, /^\s*if \((.*)\) pageRemote\.rightPress/);
const chunking = L(342).replace(/await dispatch\('Input\.insertText', \{ text: (.*) \}\);$/, 'out.push($1);');
assert.notEqual(chunking, L(342));

const oracle = new Function('Buffer', stripTypeScriptTypes([
  [L(20), L(21), L(23), L(24), L(26), L(30), L(31)].join('\n'),
  range(44, 62).replace(/^export /, ''),
  'const REMOTE_TEXT_TOTAL_MAX = 20000;',
  `function sideOf(view) { ${L(266)} return side; }`,
  `function keepJpeg(data, size, side) { ${L(277)} return true; } return false; }`,
  `function dsfOf(css, view) { ${range(201, 203)} return dsf; }`,
  `function keepEmu(tab, kept, css, dsf) { ${L(204)} ${L(207).replace('return;', 'return true;')} return false; }`,
  `function pointsOf(input) { ${L(303)} return points; }`,
  `function chunksOf(points) { const out = []; ${chunking} return out; }`,
  `function takeoverFirst(input) { return ${takeover}; }`,
  `function noteInput(input) { return ${note}; }`,
  `function touchInput(input) { return ${touch}; }`,
  `function pressRecord(input) { return !!(${pressed}); }`,
  `function keyOf(input, keySpecOf, mac) { ${L(346)} ${L(348)} ${range(352, 355)} return { modifiers, text, named }; }`,
  `function modifiersOf(input) { ${L(346)} return modifiers; }`,
  `function viewportOf(view) { ${L(364).replace('const width', 'const width')} ${L(365)} return { width, height, ok: !(${match(366, /^\s*if \((.*)\) throw/)}) }; }`,
  `${L(367).trim()} function unitScale(value, extent) { return unit(value) * extent; }`,
  `function mouseOf(input) { ${range(374, 377)} return { named, buttons, clickCount }; }`,
  `${L(407).trim().replace('const unitOf', 'const unitOf')}`,
  `function pickOf(rect, width, height) { ${range(432, 434)} return box; }`,
  `function cropOf(rect, width, height) { ${range(451, 453)} return css; }`,
].join('\n')) + `
return { REMOTE_SHOT_SIDE, REMOTE_SHOT_SIDE_MAX, REMOTE_SHOT_QUALITY, REMOTE_SHOT_QUALITY_LEGACY, REMOTE_EMU_SLACK,
  REMOTE_TEXT_MAX, jpegSize, sideOf, keepJpeg, dsfOf, keepEmu, pointsOf, chunksOf, takeoverFirst, noteInput,
  touchInput, pressRecord, keyOf, modifiersOf, viewportOf, unit, unitScale, mouseOf, unitOf, pickOf, cropOf };
`)(Buffer);

const cases = [];
const kd = {};
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const add = (op, args, expected) => cases.push({ input: [op, ...args].join(' '), expected: String(expected) });
const f64 = n => { const b = Buffer.alloc(8); b.writeDoubleBE(n); return b.toString('hex'); };
const fromBits = h => Buffer.from(h, 'hex').readDoubleBE();
const bitsOf = box => [box.x ?? box.x, box.y, box.width, box.height].map(f64).join(' ');
// A known difference: the port is exact on the integer spec; the TypeScript differs only by the stated float noise.
function known(id, op, args, ts, spec, why) {
  if (ts !== spec) {
    assert.ok(why(), id + ' cannot explain ' + op + ' ' + args);
    kd[id] = (kd[id] ?? 0) + 1;
  }
  add(op, args, spec);
}

// ---- constants
add('shot_side_min', [], oracle.REMOTE_SHOT_SIDE);
add('shot_side_max', [], oracle.REMOTE_SHOT_SIDE_MAX);
add('shot_quality', [1], oracle.REMOTE_SHOT_QUALITY);
add('shot_quality', [0], oracle.REMOTE_SHOT_QUALITY_LEGACY);
add('emu_slack', [], oracle.REMOTE_EMU_SLACK);
add('text_chunk_max', [], oracle.REMOTE_TEXT_MAX);

// ---- jpegSize / jpeg_fit
const B64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
const b64 = data => Buffer.from(data).toString('base64');
const u16 = n => [n >> 8 & 255, n & 255];
const sof = (marker, w, h) => [255, marker, 0, 17, 8, ...u16(h), ...u16(w), 3, 1, 34, 0];
const seg = (marker, length, fill = 7) => [255, marker, ...u16(length), ...Array(Math.max(0, length - 2)).fill(fill)];
function jpegCase(text) {
  const got = oracle.jpegSize(text);
  const size = got ? got.width * 65536 + got.height : 0;
  add('jpeg_size', [hex(text)], size);
  for (const side of [0, 1279, 1280, 1920, 2560]) {
    const keep = oracle.keepJpeg(text, got, side);
    add('jpeg_fit', [hex(text), side], keep ? size : 0);
  }
  for (const side of got ? [5, 4, 3].map(d => Math.max(0, Math.max(got.width, got.height) - d)) : []) {
    add('jpeg_fit', [hex(text), side], oracle.keepJpeg(text, got, side) ? size : 0);
  }
}
const SOI = [255, 216];
const bases = [
  [...SOI, ...sof(192, 1920, 1080)],
  [...SOI, ...sof(193, 7, 9)],
  [...SOI, ...sof(194, 65535, 65535)],
  [...SOI, ...seg(224, 16), ...sof(192, 640, 480)],
  [...SOI, ...seg(219, 67), ...seg(196, 20), ...sof(192, 100, 200)],
  [...SOI, 255, 255, 255, ...sof(192, 3, 4)],
  [...SOI, 255, 1, 255, 208, 255, 215, 255, 216, ...sof(192, 3, 4)],
  [...SOI, ...sof(195, 50, 60), ...sof(192, 3, 4)],
  [...SOI, ...sof(192, 0, 60)],
  [...SOI, ...sof(192, 60, 0)],
  [...SOI, ...sof(192, 0, 0)],
  [...SOI, 0, 192, 0, 17],
  [0, 0, ...sof(192, 5, 5)],
  [255, 217, ...sof(192, 5, 5)],
  [...SOI, ...seg(224, 0), ...sof(192, 5, 5)],
  [...SOI, ...seg(224, 1), ...sof(192, 5, 5)],
  [...SOI, ...seg(224, 2), ...sof(192, 5, 5)],
  [...SOI, ...seg(224, 2900), ...sof(192, 1920, 1080)],
  [...SOI, ...seg(224, 3060), ...sof(192, 1920, 1080)],
  [...SOI, ...seg(224, 65535), ...sof(192, 1920, 1080)],
  [...SOI, ...seg(224, 3060)],
];
for (const base of bases) {
  const text = b64(base);
  jpegCase(text);
  // Every cut of the base64 text: partial groups, truncated headers, the `at + 9` guard.
  for (let cut = 0; cut <= Math.min(text.length, 60); cut++) jpegCase(text.slice(0, cut));
  for (let cut = Math.max(0, text.length - 24); cut < text.length; cut++) jpegCase(text.slice(0, cut));
}
// SOF right at the end of the 3072 decoded bytes, and just past the 4096 character limit.
for (const fill of [3040, 3041, 3042, 3043, 3044, 3050, 3055, 3056, 3057, 3058, 3059, 3060, 3061, 3062, 3063, 3064]) {
  jpegCase(b64([...SOI, ...seg(224, fill - 2), ...sof(192, 400, 300)]));
}
for (const gap of [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]) {
  const data = [...SOI, ...seg(224, 3000 - 4), ...sof(192, 1280, 720)];
  jpegCase(b64(data).slice(0, 4096) + 'A'.repeat(gap) + b64(data).slice(4096));
}
// Node's decoder: skipped characters, url-safe letters, the '=' stop, astral stop, unit counting.
const plain = b64([...SOI, ...sof(192, 1920, 1080)]);
for (const extra of [' ', '\n', '\t', '\r', '!', '@', '.', '~', 'é', '한', ' ', ' ', '﻿', '�']) {
  for (const at of [0, 1, 3, 4, 5, 9, plain.length]) jpegCase(plain.slice(0, at) + extra + plain.slice(at));
  jpegCase(extra.repeat(4000) + plain);
  jpegCase(extra.repeat(4096) + plain);
  jpegCase(extra.repeat(4095) + plain);
}
// Node reads the low byte of every UTF-16 unit: these characters are letters, '=', '-' and so on to the decoder.
for (const extra of ['=', '==', '😀', '\u{10ffff}', '\u{10041}', '\u{1d42f}', '\u0141', '\u013d', '\u012d', '\u015f',
  '\u012b', '\u012f', '\u0a30', '\u0101', '\u00ff', '\u{1f4a9}', '\u{20041}', '\u{e003d}']) {
  for (const at of [0, 1, 2, 4, 8, 12, plain.length]) jpegCase(plain.slice(0, at) + extra + plain.slice(at));
  jpegCase(extra.repeat(2047) + plain);
  jpegCase(extra.repeat(2048) + plain);
}
jpegCase(plain.replaceAll('+', '-').replaceAll('/', '_'));
jpegCase(b64([...SOI, ...sof(192, 0x3e3e, 0x3f3f)]).replaceAll('+', '-').replaceAll('/', '_'));
jpegCase(b64([251, 255, 255, 255, 255, ...SOI.slice(1)]));
jpegCase('');
jpegCase('/9j/');
jpegCase('/9j/4');
jpegCase(plain.replaceAll('A', '-'));
for (let i = 0; i < 64; i++) jpegCase(B64[i].repeat(8));

// ---- shot_side / emu_dsf_milli / emu_keep
const scales = [0, 1, 500, 999, 1000, 1001, 1250, 1500, 1999, 2000, 2001, 2500, 3000, 100000];
function shotSide(w, h, scale) {
  const ts = oracle.sideOf({ width: w, height: h, scale: scale / 1000 });
  const long = Math.max(w, h);
  const spec = Math.min(2560, Math.max(1280, Math.floor((long * scale + 500) / 1000)));
  known('KD-4', 'shot_side', [w, h, scale], ts, spec, () => (long * scale) % 1000 === 500);
}
for (const scale of scales) for (const w of [0, 1, 700, 1279, 1280, 1281, 1920, 2559, 2560, 2561, 4000, 100000]) {
  for (const h of [0, 1, 700, 1280, 2560, 3000]) shotSide(w, h, scale);
}
for (const scale of [1000, 1250, 1333, 1500, 2000, 2500]) {
  for (const target of [1279, 1280, 2559, 2560]) {
    const long = Math.floor(target * 1000 / scale);
    for (const d of [-2, -1, 0, 1, 2]) shotSide(long + d, 100, scale);
  }
}
function dsfCase(w, h, scale) {
  const ts = oracle.dsfOf({ width: w, height: h }, { scale: scale / 1000 });
  const long = Math.max(w, h);
  let spec = Math.min(2000, Math.max(1000, scale));
  if (long * spec > 2560000) spec = Math.max(500, Math.floor((2560000 + Math.floor(long / 2)) / long));
  known('KD-3', 'emu_dsf_milli', [w, h, scale], Math.round(ts * 1000), spec,
    () => Math.abs(ts * 1000 - spec) <= 0.5 + 1e-6);
  return spec;
}
for (const scale of [0, 500, 1000, 1001, 1250, 1500, 1999, 2000, 2001, 3000]) {
  for (const long of [0, 1, 800, 1280, 1281, 1706, 1707, 2000, 2047, 2048, 2049, 2560, 2561, 3000, 5119, 5120, 5121, 6000, 100000]) {
    dsfCase(long, 400, scale);
    dsfCase(400, long, scale);
  }
  for (const target of [1280, 1706, 2048, 2560]) {
    const long = Math.floor(2560000 / Math.min(2000, Math.max(1000, scale || 1000)));
    for (const d of [-2, -1, 0, 1, 2]) dsfCase(long + d, 300, scale);
  }
}
function keepCase(kw, kh, ks, w, h, ds) {
  const emu = { width: kw, height: kh };
  const ts = oracle.keepEmu({ emulated: true, emuSize: emu }, { emu, scale: ks / 1000 },
    { width: w, height: h }, ds / 1000);
  const spec = Math.abs(w - kw) <= 4 && Math.abs(h - kh) <= 4 && Math.abs(ds - ks) <= 10;
  known('KD-2', 'emu_keep', [kw, kh, ks, w, h, ds], +ts, +spec,
    () => Math.abs(Math.abs(ds - ks) - 10) === 0);
}
for (const [kw, kh, ks] of [[800, 600, 1000], [1280, 720, 1500], [0, 0, 0], [2560, 2560, 2000]]) {
  for (const dw of [-6, -5, -4, -3, 0, 3, 4, 5]) for (const dh of [-5, -4, 0, 4, 5]) {
    for (const dk of [-12, -11, -10, -9, 0, 9, 10, 11]) {
      keepCase(kw, kh, ks, Math.max(0, kw + dw), Math.max(0, kh + dh), Math.max(0, ks + dk));
    }
  }
}

// ---- input_flags
const phaseNames = ['down', 'up', 'move', undefined];
const buttonNames = [undefined, 'left', 'right', 'middle'];
const kinds = ['mouse', 'wheel', 'key', 'text'];
for (let kind = 0; kind < 4; kind++) for (let phase = 0; phase < 4; phase++) {
  for (let button = 0; button < 4; button++) for (const press of [false, true]) {
    if (kind !== 0 && (phase !== 3 || button !== 0)) continue;
    if (kind === 0 && phase === 3) continue;
    const input = { type: kinds[kind], phase: phaseNames[phase], button: buttonNames[button],
      press: press ? { id: 1 } : undefined };
    const flags = +!!oracle.takeoverFirst(input) + 2 * +!!oracle.noteInput(input)
      + 4 * +!!oracle.touchInput(input) + 8 * +!!oracle.pressRecord(input);
    add('input_flags', [kind, phase, button, +press], flags);
  }
}

// ---- text
const texts = ['', 'a', 'abc', 'é', '한글', '😀', 'a😀b', '\u0000', 'x'.repeat(2000), 'x'.repeat(2001),
  '한'.repeat(2000), '😀'.repeat(2001), 'a😀'.repeat(1000), 'a😀'.repeat(1001), 'ab́c', '��',
  '😀'.repeat(4000) + 'z', 'é'.repeat(4001), 'abcd'.repeat(1500)];
function textCase(text, totalMax) {
  const points = oracle.pointsOf({ type: 'text', text });
  add('text_verdict', [hex(text), totalMax], points.length > totalMax ? -1 : points.length);
  if (points.length > totalMax) return;
  const chunks = oracle.chunksOf(points);
  assert.equal(chunks.join(''), text);
  let at = 0;
  const bytes = Buffer.byteLength(text);
  if (!chunks.length) add('text_chunk_end', [hex(text), 0], 0);
  for (const chunk of chunks) {
    at += Buffer.byteLength(chunk);
    add('text_chunk_end', [hex(text), at - Buffer.byteLength(chunk)], at);
  }
  assert.equal(at, bytes);
  add('text_chunk_end', [hex(text), bytes], bytes);
}
for (const text of texts) for (const totalMax of [0, 1, 2, 3, 2000, 2001, 4000, 4001, 20000, 20001]) textCase(text, totalMax);
textCase('a'.repeat(20000), 20000);
textCase('a'.repeat(20001), 20000);
textCase('😀'.repeat(20000), 20000);
textCase('😀'.repeat(20001), 20000);
textCase('한'.repeat(4001), 20000);

// ---- modifiers and key decisions
const NAMES = ['alt', 'control', 'meta', 'shift', 'Alt', 'ALT', 'cmd', 'ctrl', '', 'constructor', 'toString',
  '__proto__', 'alt ', 'é', 'hasOwnProperty'];
function modCase(list) {
  add('modifier_bits', [list.length ? list.map(hex).join(',') : '-'], oracle.modifiersOf({ modifiers: list }));
}
for (const name of NAMES) modCase([name]);
for (let mask = 0; mask < 16; mask++) {
  const list = ['alt', 'control', 'meta', 'shift'].filter((_, i) => mask >> i & 1);
  modCase(list);
  modCase([...list, ...list]);
  modCase([...list].reverse());
  modCase([...list, 'cmd']);
}
modCase([]);
const keys = ['a', 'A', 'c', 'C', 'x', 'X', 'z', 'Z', 'y', 'Y', 'b', 'v', '1', ' ', 'é', 'ẞ', 'K',
  'Enter', 'Escape', 'ArrowUp', 'az', 'Za', '', 'zz', 'F5', 'ß'];
function keyCase(bits, hasText, mac, key) {
  const list = ['alt', 'control', 'meta', 'shift'].filter((_, i) => bits >> i & 1);
  const result = oracle.keyOf({ modifiers: list }, { key, text: hasText ? 'x' : '' }, mac);
  assert.equal(result.modifiers, bits);
  const index = { selectAll: 1, copy: 2, cut: 3, undo: 4, redo: 5 };
  const command = result.named === undefined ? 0 : index[result.named];
  assert.ok(command !== undefined, 'command ' + result.named);
  add('key_decision', [bits, +hasText, +mac, hex(key)], +!!result.text + command * 2);
}
for (let bits = 0; bits < 16; bits++) for (const hasText of [false, true]) for (const mac of [false, true]) {
  for (const key of keys) keyCase(bits, hasText, mac, key);
}

// ---- mouse
function clickRaw(raw) {
  return raw;
}
for (let phase = 0; phase < 3; phase++) for (let button = 0; button < 4; button++) {
  for (const milli of [-1000000000000000, -3000, -1000, -501, -500, -499, 0, 499, 500, 501, 999, 1000, 1001, 1499,
    1500, 1501, 2000, 2499, 2500, 2501, 3000, 3499, 3500, 4000, 1000000000000000]) {
    const input = { type: 'mouse', phase: phaseNames[phase], button: buttonNames[button], clickCount: milli / 1000 };
    const got = oracle.mouseOf(input);
    const named = got.named === undefined ? 0 : buttonNames.indexOf(got.named);
    const pack = phase + named * 4 + got.buttons * 16 + got.clickCount * 256;
    add('mouse_plan', [phase, button, milli], pack);
    if (phase === 0 && button === 0) add('click_count', [milli], got.clickCount);
  }
}
for (const milli of [-1000000000000000, -1, 0, 1, 499, 500, 1499, 1500, 2499, 2500, 1000000000000000]) {
  add('click_count', [milli], Math.max(1, Math.min(3, Math.round(milli / 1000))));
}
// clickCount left out: the host passes 1000.
add('mouse_plan', [0, 0, 1000], oracle.mouseOf({ type: 'mouse', phase: 'down' }).clickCount * 256 + 0 + 4 + 16);

// ---- f64 decisions
const FLOATS = [0, -0, 1e-300, 5e-324, 0.1, 0.25, 0.5, 0.75, 0.9999999999999999, 1, 1.0000000000000002, 1.5, 2, 100,
  1280, 720.5, 1e300, 1.7976931348623157e308, -1e-300, -0.5, -1, -100, -1e300, NaN, Infinity, -Infinity];
for (const v of FLOATS) {
  add('finite_or_zero', [f64(v)], f64(Number.isFinite(v) ? v : 0));
  add('unit', [f64(v)], f64(oracle.unit(v)));
  for (const extent of [0, 1, 2.5, 1280, 720, -3, 1e300]) add('unit_scale', [f64(v), f64(extent)], f64(oracle.unitScale(v, extent)));
}
for (const w of FLOATS) for (const h of FLOATS) {
  const got = oracle.viewportOf({ clientWidth: w, clientHeight: h });
  add('viewport_ok', [f64(w), f64(h)], +got.ok);
}
const FINITE = FLOATS.filter(Number.isFinite);
const POS = FINITE.filter(v => v > 0);
function boxCase(op, r, w, h) {
  const rect = { x: r[0], y: r[1], width: r[2], height: r[3] };
  if (op === 'pick_box') {
    const box = oracle.pickOf(rect, w, h);
    add(op, [...r, w, h].map(f64), [box.x, box.y, box.width, box.height].map(f64).join(' '));
  } else {
    const css = oracle.cropOf(rect, w, h);
    add(op, [...r, w, h].map(f64), [css.x, css.y, css.width, css.height].map(f64).join(' '));
  }
}
const rects = [[0, 0, 100, 100], [10, 20, 30, 40], [-5, -5, 20, 20], [1200, 700, 200, 200], [0, 0, 0, 0],
  [1280, 720, 1, 1], [-100, 10, 50, 5], [0.1, 0.2, 0.3, 0.4], [0, 0, 1, 1], [0.5, 0.5, 0.75, 0.75],
  [0.9, 0.9, 0.5, 0.5], [1, 1, 1, 1], [-1, -1, 3, 3], [5e-324, 1e300, 1e300, -1]];
for (const r of rects) for (const [w, h] of [[1280, 720], [1, 1], [0.5, 0.25], [1e300, 3], [1e-300, 1e300]]) {
  boxCase('pick_box', r, w, h);
  boxCase('crop_css', r, w, h);
}

// ---- random
let state = Number(seed) >>> 0;
function next(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const pick = list => list[next(list.length)];
for (let i = 0; i < Number(random); i++) {
  // random JPEG-like header with random segments and a random cut or noise
  const data = [...SOI];
  for (let s = next(4); s > 0; s--) data.push(...seg(pick([224, 225, 219, 196, 221, 254, 1, 208, 215, 216, 255, 195]), next(3) ? next(300) : next(70000), next(256)));
  data.push(...sof(pick([192, 193, 194, 192]), next(3) ? next(65536) : next(2000), next(3) ? next(65536) : next(2000)));
  let text = b64(data.slice(0, next(3) ? data.length : next(data.length + 1)));
  if (next(4) === 0) {
    const at = next(text.length + 1);
    text = text.slice(0, at) + pick([' ', '=', '-', '_', 'é', '한', '😀', '!', '\n', '\u0141', '\u{10041}']) + text.slice(at);
  }
  jpegCase(text);
  shotSide(next(5000), next(5000), next(3500));
  dsfCase(next(6000), next(6000), next(3500));
  keepCase(next(3000), next(3000), next(2100), next(3000), next(3000), next(2100));
  const rect = [next(1500) / 7 - 100, next(900) / 7 - 50, next(900) / 3, next(900) / 3];
  boxCase('pick_box', rect, 1 + next(2000) / 3, 1 + next(2000) / 3);
  boxCase('crop_css', rect.map(v => v / 1000), 1 + next(2000) / 3, 1 + next(2000) / 3);
  textCase(Array.from({ length: next(40) }, () => pick(['a', 'é', '한', '😀', ' ', '\n'])).join(''), pick([0, 3, 10, 100]));
  keyCase(next(16), !!next(2), !!next(2), pick(keys));
  const phase = next(3), button = next(4), milli = next(5000) - 500;
  const got = oracle.mouseOf({ type: 'mouse', phase: phaseNames[phase], button: buttonNames[button], clickCount: milli / 1000 });
  add('mouse_plan', [phase, button, milli], phase + (got.named === undefined ? 0 : buttonNames.indexOf(got.named)) * 4
    + got.buttons * 16 + got.clickCount * 256);
}

process.stderr.write('known differences: ' + JSON.stringify(kd) + '\n');
console.log(JSON.stringify(cases));

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const [lair, mode, wire, ...outputs] = process.argv.slice(2);
const source = fs.readFileSync(path.join(lair, 'src/desktop/browser/evaluate-result.ts'), 'utf8').split(/\r?\n/);
const pinned = [
  [5, [
  "export const EVAL_VALUE_BYTES = 6 * 1024;",
  "export const EVAL_ERROR_BYTES = 1024;"
]],
  [70, [
  "export const cutBytes = (value: string, limit: number): string => Buffer.byteLength(value) <= limit ? value : `${Buffer.from(value).subarray(0, limit).toString('utf8').replace(/�+$/, '')}…`;"
]],
  [78, [
  "    var LIMIT = ${EVAL_VALUE_BYTES}, ERR = ${EVAL_ERROR_BYTES};",
  "    var W = ${JSON.stringify({ packCut: engineText(RT.evalPackCut, language), errorUnreadable: engineText(RT.evalErrorUnreadable, language) })};",
  "    function bytes(s) {",
  "      var n = 0;",
  "      for (var i = 0; i < s.length; i++) {",
  "        var c = s.charCodeAt(i);",
  "        if (c < 0x80) n += 1; else if (c < 0x800) n += 2;",
  "        else if (c >= 0xd800 && c < 0xdc00 && i + 1 < s.length && (s.charCodeAt(i + 1) & 0xfc00) === 0xdc00) { n += 4; i++; }",
  "        else n += 3;",
  "      }",
  "      return n;",
  "    }",
  "    function cut(s, limit) {",
  "      s = String(s);",
  "      if (s.length > limit) s = s.slice(0, limit);",
  "      if (bytes(s) <= limit) return s;",
  "      var lo = 0, hi = s.length;",
  "      while (lo < hi) { var mid = (lo + hi + 1) >> 1; if (bytes(s.slice(0, mid)) <= limit) lo = mid; else hi = mid - 1; }",
  "      var out = s.slice(0, lo), last = out.charCodeAt(out.length - 1);",
  "      return last >= 0xd800 && last < 0xdc00 ? out.slice(0, -1) : out;",
  "    }",
  "    function pack(ok, text) {",
  "      text = String(text);",
  "      var total = text.length, room = LIMIT - 64;",
  "      for (var round = 0; round < 12; round++) {",
  "        var body = bytes(text) > room ? cut(text, room) + W.packCut.split('{a}').join(String(total)) : text;",
  "        var out = JSON.stringify({ ok: ok, text: body });",
  "        if (bytes(out) <= LIMIT) return out;",
  "        room = Math.max(0, room - (bytes(out) - LIMIT) - 16);",
  "      }",
  "      return JSON.stringify({ ok: ok, text: '…' });",
  "    }"
]],
];
for (const [start, lines] of pinned) {
  lines.forEach((line, i) => assert.equal(source[start + i - 1], line, `Lair line ${start + i}`));
}
const exact = (first, last) => source.slice(first - 1, last).join('\n');
const [valueLimit, errorLimit] = new Function(
  exact(5, 6).replaceAll('export const', 'const') + '\nreturn [EVAL_VALUE_BYTES, EVAL_ERROR_BYTES];',
)();
const hostCut = new Function(exact(70, 70)
  .replace('export const', 'const').replace('(value: string, limit: number): string', '(value, limit)')
  + '\nreturn cutBytes;')();

const pageSource = new Function('EVAL_VALUE_BYTES', 'EVAL_ERROR_BYTES', 'engineText', 'RT', 'language',
  'return `' + exact(78, 109) + '`;',
)(valueLimit, errorLimit, value => value, {
  evalPackCut: ' [cut {a}]', evalErrorUnreadable: 'Unreadable',
}, 'en');
const page = new Function(pageSource + '\nreturn { bytes, cut, pack };')();

// Trace the verified page source. Synthetic probes substitute a serialized byte count
// at the JSON boundary and can start on any round. Real probes retain all JSON logic.
const tracedPack = new Function('probe', 'trace', pageSource
  .replace('for (var round = 0;', 'if (probe) room = probe.room;\nfor (var round = probe ? probe.round : 0;')
  .replace('if (bytes(out) <= LIMIT) return out;', `
    if (probe) out = 'x'.repeat(probe.size);
    if (bytes(out) <= LIMIT) { trace(round, room, bytes(out), -1); return out; }
    var previousRoom = room;`)
  .replace('room = Math.max(0, room - (bytes(out) - LIMIT) - 16);',
    '$&\ntrace(round, previousRoom, bytes(out), round === 11 ? -2 : room);\nif (probe) break;')
  + '\nreturn pack;');

function fixtures() {
  const rows = [];
  const add = (kind, args, expected) => rows.push([kind, ...args, expected].join(' '));
  const hex = text => Buffer.from(text).toString('hex') || '-';
  const size = text => Buffer.byteLength(text);
  const sample = (text, limit) => {
    const host = hostCut(text, limit);
    const clipped = size(text) > limit;
    if (clipped) assert.ok(host.endsWith('…'));
    const kept = clipped ? host.slice(0, -1) : host;
    assert.ok(text.startsWith(kept));
    const cut = page.cut(text, limit);
    const spec = Array.from(text).reduce(([prefix, remaining], char) => {
      const width = size(char);
      return width > remaining ? [prefix, 0] : [prefix + char, remaining - width];
    }, ['', limit])[0];
    assert.equal(cut, spec);
    assert.equal(page.bytes(text), size(text));
    add('host', [limit, hex(text)], size(kept));
    add('page', [limit, hex(text)], size(cut));
    add('bytes', [hex(text)], page.bytes(text));
    add('ellipsis', [size(text), limit], Number(clipped));
  };
  add('value', [], valueLimit);
  add('error', [], errorLimit);
  const observations = [];
  const observe = (round, room, bytes, result) => {
    observations.push([round, room, bytes, result]);
    add('room', [round, room, bytes], result);
  };
  assert.equal(tracedPack(null, observe)(true, ''), page.pack(true, ''));
  add('first', [], observations[0][1]);

  for (const text of ['', 'abc', 'é', '漢', '😀', 'é漢😀z', '�', 'a��z',
    'a��😀z', 'a�\nz', 'a…z', '\0\n"\\']) {
    for (let limit = 0; limit <= size(text) + 1; limit++) sample(text, limit);
  }
  for (const limit of [errorLimit, valueLimit, 102400, 1048576]) {
    const text = 'a'.repeat(Math.min(limit, valueLimit) - 1) + '😀z';
    for (const offset of [-1, 0, 1]) {
      if (limit + offset <= 1048576) sample(text, limit + offset);
    }
  }

  let state = 2026;
  const rand = n => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return Math.floor(state / 2 ** 32 * n);
  };
  const alphabet = ['a', 'é', '漢', '😀', '�', '…', '\0', '\n', '"', '\\', '\u0080', '\u07ff', '\u1000', '\u{10ffff}'];
  for (let i = 0; i < 400; i++) {
    const text = Array.from({ length: rand(60) }, () => alphabet[rand(alphabet.length)]).join('');
    sample(text, rand(size(text) + 3));
  }

  for (const ok of [true, false]) {
    for (const text of ['a'.repeat(6080), 'a'.repeat(6144), '😀'.repeat(2000),
      '\0'.repeat(7000), '"\\\n'.repeat(3000), '�'.repeat(5000)]) {
      const actual = tracedPack(null, observe)(ok, text);
      assert.equal(actual, page.pack(ok, text));
      assert.ok(size(actual) <= valueLimit);
    }
  }
  const probe = (round, room, count) => {
    const before = observations.length;
    const actual = tracedPack({ round, room, size: count }, observe)(true, '');
    assert.equal(observations.length, before + 1);
    assert.equal(actual, count <= valueLimit ? 'x'.repeat(count) : '{"ok":true,"text":"…"}');
  };
  for (const round of [0, 10, 11]) {
    for (const room of [0, 16, 17, 18, 6080]) {
      for (const count of [0, 6143, 6144, 6145, 6146, 12208, 1048576]) probe(round, room, count);
    }
  }
  for (let i = 0; i < 250; i++) probe(rand(12), rand(6081), 6000 + rand(8000));
  return rows;
}

if (mode === 'prepare') {
  const rows = fixtures();
  fs.writeFileSync(wire, rows.join('\n') + '\n');
  const counts = Object.create(null);
  for (const row of rows) {
    const kind = row.split(' ', 1)[0];
    counts[kind] = (counts[kind] ?? 0) + 1;
  }
  console.log(`Node oracle: ${rows.length} cases ${JSON.stringify(counts)}`);
} else if (mode === 'compare') {
  const rows = fs.readFileSync(wire, 'utf8').trimEnd().split('\n');
  console.log(JSON.stringify(outputs.map(file => {
    const lines = fs.readFileSync(file, 'utf8').trimEnd().split('\n');
    assert.equal(lines.length, rows.length);
    const differences = rows.flatMap((row, i) => {
      const expected = row.slice(row.lastIndexOf(' ') + 1);
      return lines[i] === expected ? [] : [{ row: i + 1, kind: row.split(' ', 1)[0], expected, got: lines[i] }];
    });
    return { count: rows.length, differences: differences.length, examples: differences.slice(0, 5) };
  })));
} else {
  throw new Error('Expected prepare or compare');
}

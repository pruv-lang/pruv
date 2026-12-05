import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [source, work, mode, ...args] = process.argv.slice(2);
const ranges = [
  [48, 48, 'ff13d93330af7f64ab6413654883c964eb8614928f6203d99e961df0d2efb211'],
  [50, 52, 'eed2740eb33a1ce763719e94d2c96803e53576f5292adf04a6d2a572ae14d10b'],
  [54, 54, '9e2c078acdf17662aa0994fb9455ce3af2a407c9adef6407fa9bf0f5dab6ce48'],
  [56, 56, '5eee1c7d2fa76039fce12c099995c67bb2d994bf833cac4f17d04842e102f5b8'],
  [205, 313, '030e787774c928e15fae49f1004fea5682f5cfacce62258c5da9a85dccb89c1d'],
  [315, 325, 'fdf4683c37fd87fb3082aa37950eac2e3a70197a7c804389a7d08de73ec947c5'],
  [327, 333, 'afa360bede03ee40a00d802ba355d778ce0db12fce7a6499c725451ff565cc83'],
  [335, 343, 'fd3e81a7a4c4c364c6dfab7039cfd43895c9d994fbfc7f0ba4a73d077a812412'],
  [345, 350, 'cd4a3a4fe1fc1c121c1853425034e6dc2f0dc766794fe9986d63597f8570f802'],
  [353, 361, '379579d8ecbec575cfdaf10c7c9149e7b7894f7ac31ccd3105d835cecdf2c39e'],
];
const read = path => readFileSync(path, 'utf8');
const hex = text => Buffer.from(text).toString('hex') || '-';

async function oracle() {
  const pinned = read(join(source, 'src/backend/engine-install.ts')).split('\n');
  const lines = ranges.flatMap(([first, last, hash]) => {
    const slice = pinned.slice(first - 1, last);
    assert.equal(createHash('sha256').update(slice.join('\n')).digest('hex'), hash,
      `8bd72631 lines ${first}-${last}`);
    return slice;
  });
  const copy = join(work, 'oracle.ts');
  writeFileSync(copy, lines.join('\n') + '\n');
  const copied = read(copy).split('\n');
  let offset = 0;
  for (const [first, last] of ranges) {
    for (let line = first; line <= last; line++) {
      assert.equal(copied[offset++], pinned[line - 1], `8bd72631 line ${line}`);
    }
  }
  const module = join(work, 'oracle.mjs');
  writeFileSync(module, stripTypeScriptTypes(read(copy)) +
    '\nexport { stripOneDecorationLine, trimUtf16Safe, boundedTail, lastLines, sanitizeDisplayText, LINE_DECORATION, freshAnsState, applyCrLf, plainFromAnsi };\n');
  return import(pathToFileURL(module));
}

function fixtures(decorations, seed, randomCount) {
  const rows = [];
  const add = (op, ...input) => rows.push([op, ...input]);
  for (const text of ['', 'hi', '\t  ', 'a\n\n', '\n\n', 'a\n\nb\n', 'a\rb\r\nc',
    '\nescaped\x1b[31m red\x1b[0m\r\x1b]title\x07\nnext',
    '\x9b31mA\x9dtitle\x9cB\x90q\x1b\\C\x98\x07D\x9e\x9cE\x9f\x9cF',
    '\x1bPdata\x1b\x1b\\end', '\x1b(\x1b[31mOK', '\x1b]unfinished',
    '\x00\x7f\x80\x9c\t\r\n', '\x1bé\r\x00\n', '\u00a0✓ text']) {
    for (const op of ['strip', 'trim', 'sanitize']) add(op, text);
    add('bound', text, '');
    add('bound', '', text);
    for (const count of [0, 1, 3, 8, '9223372036854775807']) add('lines', text, count);
  }
  for (const cp of decorations) {
    const mark = String.fromCodePoint(cp);
    for (const before of ['', ' ', '\t  ', 'letter ', 'é', '🙂\t']) {
      for (const after of ['', ' ', '\t next', 'letter', '\u00a0text', '\ufe0f test']) {
        const line = before + mark + after;
        add('strip', line);
        add('sanitize', `\x1b[32m${line}\r\n${line}\n${line}`);
      }
    }
  }
  for (const n of [7998, 7999, 8000, 8001]) {
    for (const fill of ['a', '한', 'é']) {
      const body = fill.repeat(n);
      for (const text of [body, '🙂' + body, body + '🙂']) {
        add('trim', text);
        add('sanitize', '\x1b[31m✓ ' + text);
        add('bound', '', text);
        add('bound', text, '');
        add('bound', 'prefix🙂', text);
      }
      add('bound', 'prefix🙂' + fill, body);
    }
  }
  add('sanitize', '\nA');
  add('lines', Array.from({ length: 20 }, (_, i) => `line${i}`).join('\n') + '\n\n', 8);
  const chunks = ['a', ' ', '\t', '\r', '\n', '\r\n', '🙂', '한', '✗ ', '🔹', '✓x', '🚀\t',
    '\x1b', '\x1b[31m', '\x1b]x\x07', '\x1bPq\x1b\\', '\x9b?1h', '\x9dtitle\x9c',
    '\x1b_', '\x9c', '\x07', '\x00', '\x7f', '\x80', '\\'];
  const pick = max => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return Math.floor(seed / 0x100000000 * max);
  };
  const sample = () => Array.from({ length: pick(48) }, () => chunks[pick(chunks.length)]).join('');
  for (let i = 0; i < randomCount; i++) {
    const text = sample();
    add('strip', text);
    add('trim', i % 11 === 0 ? text + '🙂'.repeat(3999) : text);
    add('bound', i % 11 === 0 ? '한'.repeat(7999) + text : text, sample());
    add('lines', text, [0, 1, 3, 8, 9999][pick(5)]);
    add('sanitize', text);
  }
  return rows;
}

if (mode === 'prepare') {
  const o = await oracle();
  assert.deepEqual(o.freshAnsState(), { mode: 'plain', stEsc: false, escInt: false });
  assert.equal(o.applyCrLf(false, o.plainFromAnsi(o.freshAnsState(), '\n\r\x1b[0m\n')).text, '\n\n');

  // KD-1: JavaScript can carry isolated UTF-16 surrogates, while UTF-8 str cannot.
  const invalid = '\ud800X\udc00';
  assert.equal(o.stripOneDecorationLine(invalid), invalid);
  assert.equal(o.trimUtf16Safe(invalid), invalid);
  assert.equal(o.boundedTail('', invalid), invalid);
  assert.equal(o.lastLines(invalid), invalid);
  assert.equal(o.sanitizeDisplayText(invalid), 'X');
  const suffix = 'x'.repeat(7999);
  assert.equal(o.trimUtf16Safe('a\udc00' + suffix), suffix);
  assert.equal(o.boundedTail('a\udc00', suffix), suffix);
  for (const surrogate of ['\ud800', '\udc00']) {
    assert.equal(Buffer.from(surrogate).toString(), '\ufffd');
  }

  const ops = { strip: o.stripOneDecorationLine, trim: o.trimUtf16Safe,
    bound: o.boundedTail, lines: o.lastLines, sanitize: o.sanitizeDisplayText };
  const rows = fixtures(o.LINE_DECORATION, Number(args[0]), Number(args[1]));
  const input = rows.map(([op, ...values]) => [op, ...values.map((value, index) =>
    op === 'lines' && index === 1 ? value : hex(value))].join(' '));
  writeFileSync(join(work, 'cases.txt'), input.join('\n') + '\n');
  writeFileSync(join(work, 'expected.txt'), rows.map(([op, ...values]) => hex(ops[op](...values))).join('\n') + '\n');
  console.log(`Lair 8bd72631 excerpts verified; KD-1 and initial-state checks passed; ${rows.length} cases`);
} else if (mode === 'check') {
  const expected = read(join(work, 'expected.txt')).trimEnd().split('\n');
  const output = read(args[0]).trimEnd().split('\n');
  assert.equal(output.length, expected.length, 'answer count');
  let bad = 0;
  for (let i = 0; i < expected.length; i++) {
    const actual = output[i].split('|')[Number(args[1])];
    if (actual === expected[i]) continue;
    if (bad++ < 3) console.log(`case ${i + 1}: expected ${expected[i].slice(0, 80)}, got ${actual?.slice(0, 80)}`);
  }
  console.log(`${bad} unexplained differences / ${expected.length} cases`);
  process.exitCode = Number(bad !== 0);
} else {
  throw new Error(`Unknown mode: ${mode}`);
}

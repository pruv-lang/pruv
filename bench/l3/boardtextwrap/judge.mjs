import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const input = readFileSync(process.argv[2], 'utf8');
const declaration = input.split('\n').slice(126, 138).join('\n');
const typedSignature = 'function wrapLines(ctx: OffscreenCanvasRenderingContext2D, text: string, width: number): string[] {';
assert.ok(declaration.startsWith(typedSignature + '\n'));
assert.ok(declaration.endsWith('\n}'));
const source = declaration
  .replace(typedSignature, 'function wrapLines(ctx, text, width) {')
  .replace('const out: string[]', 'const out');

function interpret(code) {
  return vm.runInNewContext(code + '\nwrapLines', Object.create(null));
}

function measure(text) {
  let width = 0;
  let previous;
  for (const scalar of text) {
    switch (scalar) {
      case 'A': case 'V': width += 6; break;
      case ' ': case '\t': width += 2; break;
      case '\r': case '\u0301': case '\u200d': case '\ufe0f': break;
      case '🦀': case '🙂': case '🚀': width += 14; break;
      default: width += 4;
    }
    if (previous === 'A' && scalar === 'V') width -= 3;
    previous = scalar;
  }
  return width;
}

function execute(wrap, text, limit) {
  const queries = [];
  const lines = wrap({
    measureText(candidate) {
      queries.push(candidate);
      return { width: measure(candidate) };
    },
  }, text, limit);
  return [Array.from(lines), queries];
}

function replaceOnce(text, from, to) {
  const offset = text.indexOf(from);
  assert.ok(offset !== -1);
  assert.equal(text.lastIndexOf(from), offset);
  return text.replace(from, to);
}

const wrapped = interpret(source);
const mutants = [
  ['greater-or-equal', 'equal-width', '> width', '>= width'],
  ['per-glyph-measure', 'kerning-over-width', 'measureText(next)', 'measureText(char)'],
  ['drop-trailing-empty', 'trailing-lf', "text.split('\\n')", "text.split('\\n').slice(0, text.endsWith('\\n') ? -1 : undefined)"],
];
const fixtures = [
  ['empty', '', 8, [''], []],
  ['single-lf', '\n', 8, ['', ''], []],
  ['leading-lf', '\na', 8, ['', 'a'], []],
  ['consecutive-lf', 'a\n\nb', 8, ['a', '', 'b'], []],
  ['trailing-lf', 'a\n', 8, ['a', ''], []],
  ['multiple-trailing-lf', 'a\n\n\n', 8, ['a', '', '', ''], []],
  ['crlf', 'a\r\n\r\nb\r', 8, ['a\r', '\r', 'b\r'], ['a\r', 'b\r']],
  ['standalone-cr', '\ra\r', 8, ['\ra\r'], ['\ra', '\ra\r']],
  ['spaces', '  a \t ', 8, ['  a', ' \t '], ['  ', '  a', '  a ', ' \t', ' \t ']],
  ['emoji', '🦀🙂', 20, ['🦀', '🙂'], ['🦀🙂']],
  ['combining', 'e\u0301A', 5, ['e\u0301', 'A'], ['e\u0301', 'e\u0301A']],
  ['joiner-sequence', '🦀\u200d🚀\ufe0f', 14, ['🦀\u200d', '🚀\ufe0f'], ['🦀\u200d', '🦀\u200d🚀', '🚀\ufe0f']],
  ['first-overwide', '🦀x', 7, ['🦀', 'x'], ['🦀x']],
  ['single-overwide', '🦀', 7, ['🦀'], []],
  ['equal-width', 'AV', 9, ['AV'], ['AV']],
  ['kerning-fits', 'AVA', 9, ['AV', 'A'], ['AV', 'AVA']],
  ['kerning-over-width', 'AV', 8.75, ['A', 'V'], ['AV']],
  ['zero-width', '\u0301abc', 0, ['\u0301', 'a', 'b', 'c'], ['\u0301a', 'ab', 'bc']],
  ['negative-width', '\r\u0301', -1, ['\r', '\u0301'], ['\r\u0301']],
  ['embedded-nul', 'a\0b', 8, ['a\0', 'b'], ['a\0', 'a\0b']],
  ['max-byte-count', '🦀'.repeat(1024), 28],
];

for (const [name, witness, from, to] of mutants) {
  const [, text, width] = fixtures.find(([key]) => key === witness);
  const mutated = interpret(replaceOnce(source, from, to));
  assert.notDeepEqual(execute(mutated, text, width)[0], execute(wrapped, text, width)[0], name);
}
console.error('MUTANTS killed: ' + mutants.map(([name]) => name).join(', '));

const seed = 0xa1e2026;
let state = seed;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
const alphabet = [
  'A', 'V', 'a', 'é', '中', 'Ω', ' ', '\t', '\n', '\n', '\r', '\0',
  '\u0301', '\u200d', '\ufe0f', '🦀', '🙂', '🚀', '\u{10ffff}', '🇰', '🇷',
];
const widths = [-50, -1, -0.25, 0, 0.25, 4, 6, 8.75, 9, 12, 14, 21, 28, 42, 90, 900];
const seededCount = 20_000;
for (let index = 0; index < seededCount; index += 1) {
  let text = '';
  const length = next() % 55;
  for (let j = 0; j < length; j += 1) text += alphabet[next() % alphabet.length];
  const width = widths[next() % widths.length];
  fixtures.push(['seed-' + index, text, width]);
}
console.error('FIXTURES: 21 fixed + ' + seededCount + ' seeded, xorshift32 0x' + seed.toString(16));

function checkReconstruction(text, lines, queries) {
  let lineIndex = 0;
  for (const paragraph of text.split('\n')) {
    let reconstructed = lines[lineIndex++];
    assert.equal(typeof reconstructed, 'string');
    while (reconstructed.length < paragraph.length) {
      const line = lines[lineIndex++];
      assert.ok(line?.length > 0);
      reconstructed += line;
    }
    assert.equal(reconstructed, paragraph);
  }
  assert.equal(lineIndex, lines.length);
  assert.ok(queries.length <= Array.from(text).length);
}

for (const [name, text, width, expectedLines, expectedQueries] of fixtures) {
  const [lines, queries] = execute(wrapped, text, width);
  checkReconstruction(text, lines, queries);
  if (expectedLines !== undefined) {
    assert.deepEqual(lines, expectedLines, name + ' lines');
    assert.deepEqual(queries, expectedQueries, name + ' queries');
  }
  process.stdout.write(JSON.stringify([name, width, text, lines, queries]) + '\n');
}

import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';

const signature = 'function quoted(text: string): string {';
const cut = readFileSync(process.argv[2], 'utf8');
if (!cut.startsWith(signature + '\n') || !cut.endsWith('\n}\n')) throw Error('unexpected cut');
const source = cut.replace(signature, 'function quoted(text) {');
const compile = code => new Function(code + '\nreturn quoted;')();
const oracle = compile(source);
const whitespace = [
  ...'\t\n\v\f\r ', '\u00a0', '\u1680',
  ...Array.from({ length: 11 }, (_, i) => String.fromCodePoint(0x2000 + i)),
  '\u2028', '\u2029', '\u202f', '\u205f', '\u3000', '\ufeff',
];
const nonWhitespace = ['\u0085', '\u180e', '\u200b', '\u2060', '\u001c', '\u001d', '\u001e', '\u001f'];
const fixed = [
  ['empty', '', '>'],
  ['all-whitespace', '\r\n\t \ufeff\u2029', '>'],
  ['leading-crlf', '\r\n\r\n  abc', '>   abc'],
  ['trailing-lf', 'abc\n\n', '> abc'],
  ['empty-interior', 'abc\n\n\nxyz', '> abc\n>\n>\n> xyz'],
  ['lone-cr', 'a\rb\r', '> a\n> b'],
  ['leading-line-spaces', '  \n xyz', '>\n>  xyz'],
  ['interior-leading-tabs', 'start\n\t end\t\nlast', '> start\n> \t end\n> last'],
  ['unicode-separators-do-not-split', 'a\u2028b\u2029c', '> a\u2028b\u2029c'],
  ['utf16-non-bmp', '🫠\r\n 🦕\t\n😀', '> 🫠\n>  🦕\n> 😀'],
  ['near-limit-multiline', '😀a\r\n'.repeat(1599) + '🙂b\n\t', '> 😀a\n'.repeat(1599) + '> 🙂b'],
  ...whitespace.map(ch => [
    'ws-' + ch.codePointAt(0).toString(16),
    'abc' + ch + '\nxy' + ch,
    ch === '\n' ? '> abc\n>\n> xy' : '> abc\n> xy',
  ]),
  ...nonWhitespace.map(ch => [
    'not-ws-' + ch.codePointAt(0).toString(16),
    'abc' + ch + '\nxy' + ch,
    '> abc' + ch + '\n> xy' + ch,
  ]),
];
for (const [label, text, expected] of fixed) {
  if (oracle(text) !== expected) throw Error('fixed expectation: ' + label);
}

const mutants = [
  ['omit-cr-normalization', String.raw`.replace(/\r\n?/g, '\n')`, ''],
  ['trim-both-line-ends', ' ${line}', ' ${line.trimStart()}'],
  ['preserve-outer-empty-lines', String.raw`.replace(/^\n+|\s+$/g, '')`, ''],
  ['rust-whitespace', String.raw`\s+`, String.raw`[\p{White_Space}]+`],
];
for (const [name, before, after] of mutants) {
  if (source.split(before).length !== 2) throw Error('mutation target: ' + name);
  const changed = source.replace(before, after);
  const mutant = compile(name === 'rust-whitespace' ? changed.replace('$/g', '$/gu').replace('.trimEnd()', String.raw`.replace(/[\p{White_Space}]+$/u, '')`) : changed);
  const witnesses = fixed.filter(([, text, expected]) => mutant(text) !== expected).map(([label]) => label);
  if (!witnesses.length) throw Error('surviving mutant: ' + name);
  console.error('mutant %s killed by %s', name, witnesses.join(','));
}

let state = 0x6f4d2003;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
const pick = values => values[next() % values.length];
const tokens = [...whitespace, ...nonWhitespace, '\r\n', 'a', '한', 'β', '\0', '😀', '🌎', 'e\u0301'];
const hex = text => Buffer.from(text, 'utf8').toString('hex');
const classified = [];
for (let i = 0; i <= 0x10ffff; ++i) {
  if ((i < 0xd800 || i > 0xdfff) && /^\s$/u.test(String.fromCodePoint(i))) {
    classified.push(i.toString(16));
  }
}
const rows = [classified.join(' ')];
function add(label, text) {
  rows.push([label, hex(text), hex(oracle(text))].join('\t'));
}
for (const [label, text] of fixed) add(label, text);
for (let i = 0; i < 20000; i += 1) {
  let text = pick(['', '\n', '\r', '\r\n\r\n', '  \n', pick(whitespace), pick(nonWhitespace)]);
  const count = next() % 70;
  for (let j = 0; j < count; ++j) text += pick(tokens);
  text += pick(['', '\n', '\r\n', pick(whitespace), pick(nonWhitespace)]);
  add('seeded', text);
}
const payload = rows.join('\n') + '\n';
console.error('seed=0x6f4d2003 fixed=%d seeded=20000 sha256=%s', fixed.length,
  createHash('sha256').update(payload).digest('hex'));
process.stdout.write(payload);

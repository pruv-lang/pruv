// Load the exact regex and getter from the pinned full TypeScript blob.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, statSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const revision = 'fc77541762ba81e87b48a98e6652b2d1523e753c';
const sourcePath = 'src/renderer/code-view/index.ts';
const expectedHash = 'c6bf0f1a72e9d558248e9b4a08afd6419e0a2ce48362da3f53f8a1dafe9a385d';
const [mode, location, rawSeed, rawCount] = process.argv.slice(2);

const blob = mode === 'git'
  ? execFileSync('git', ['-C', location || join(homedir(), 'Projects/lair'),
      'show', `${revision}:${sourcePath}`])
  : mode === 'copy'
    ? readFileSync(statSync(location).isDirectory() ? join(location, sourcePath) : location)
    : null;
if (!blob) throw new Error('select git or copy source mode');
const actualHash = createHash('sha256').update(blob).digest('hex');
if (actualHash !== expectedHash) throw new Error(`pinned blob SHA-256 mismatch: ${actualHash}`);

const lines = blob.toString('utf8').split('\n');
if (!lines[396].startsWith('const COMPLETION_TAIL = /') ||
    lines[398] !== 'class GhostWidget extends WidgetType {' ||
    !lines[401].startsWith('  get lineBreaks()') ||
    !lines[449].includes('new GhostWidget(ghost.text)') ||
    !lines[480].includes('COMPLETION_TAIL.test(line.text.slice(head - line.from))')) {
  throw new Error('pinned TypeScript extraction anchors have changed');
}
const regex = new Function(`${lines[396]}\nreturn COMPLETION_TAIL;`)();
const getter = Object.getOwnPropertyDescriptor(
  new Function(`return ({\n${lines[401]}\n});`)(), 'lineBreaks').get;

let seed = Number(rawSeed);
const generated = Number(rawCount);
if (!Number.isInteger(seed) || seed < 1 || seed > 0xffffffff ||
    !Number.isSafeInteger(generated) || generated < 0) {
  throw new Error('seed must be a nonzero u32 and generated count a nonnegative integer');
}
function pick(limit) {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return (seed >>> 0) % limit;
}

const whitespace = [0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x20, 0xA0, 0x1680,
  0x2000, 0x2001, 0x2002, 0x2003, 0x2004, 0x2005, 0x2006, 0x2007, 0x2008, 0x2009,
  0x200A, 0x2028, 0x2029, 0x202F, 0x205F, 0x3000, 0xFEFF];
const punctuation = [')', ']', '}', "'", '"', '`', ';', ','];
const allowed = [...whitespace.map(value => String.fromCodePoint(value)), ...punctuation];
const forbidden = ['(', '[', '{', '/', '\\', '\0', 'a', '한', '💡', '\u0085', '\u200B', '\u180E',
  '\u001C', '\u001D', '\u001E', '\u001F', '\u2060', '\uFEFE', '\uFF00', '\u200C', '\u200D',
  '\u200E', '\u200F', '\u202A', '\u202E', '\u2027', '\u205E', '\u2061', '\u2FFF',
  '\u3001', '\u00A1', '\u167F', '\u1681', '\uFEFD', '\uFFFF', '\u{10FFFF}'];
const cells = {
  'tail-valid': ' \uFEFF\u2004\u00A0);\r\n'.repeat(4096),
  'tail-reject-early': 'x' + ' \uFEFF\u2004\u00A0);\r\n'.repeat(4096).slice(1),
  'tail-reject-late': ' \uFEFF\u2004\u00A0);\r\n'.repeat(4096).slice(0, -1) + 'x',
  'lf-dense': '\n\n\r\n💡\n'.repeat(4096),
  'lf-free': 'a\r\u2028\u2029💡'.repeat(4096),
};
const pointName = text => `U+${text.codePointAt(0).toString(16).toUpperCase().padStart(4, '0')}`;
const fixed = [
  ['empty', ''], ['single LF', '\n'], ['lone CR', '\r'], ['CRLF', '\r\n'],
  ['CR and text', 'a\rb'], ['trailing LF', 'x\n'], ['consecutive LF', '\n\n\n'],
  ['LS alone', '\u2028'], ['PS alone', '\u2029'], ['mixed breaks', 'x\r\n\u2028\u2029\n'],
  ['invalid before final LS', '/\u2028'], ['invalid before final LF', '/\n'],
  ['LF around supplementary scalar', '\n💡\n'], ['all allowed', allowed.join('')],
  ...allowed.map(text => [`allowed ${pointName(text)}`, text]),
  ...forbidden.map(text => [`forbidden ${pointName(text)}`, text]),
  ...Object.entries(cells),
];

function choose(values) {
  return values[pick(values.length)];
}
function scalar() {
  const point = pick(0x110000 - 0x800);
  return String.fromCodePoint(point < 0xD800 ? point : point + 0x800);
}
function fragment(count, next) {
  let out = '';
  for (let i = 0; i < count; i++) out += next();
  return out;
}
function randomText(i) {
  const size = 1 + pick(72);
  switch (i % 6) {
    case 0: return fragment(size, () => choose(allowed));
    case 1: {
      const at = pick(size);
      return fragment(at, () => choose(allowed)) + choose(forbidden) +
        fragment(size - at - 1, () => choose(allowed));
    }
    case 2: return fragment(size, () => choose(['\n', '\n', '\r', '\r\n', '\u2028', '\u2029', scalar()]));
    case 3: return fragment(size, scalar);
    case 4: return fragment(size, () => String.fromCharCode(pick(128)));
    case 5: return fragment(size, () => choose([...allowed, ...forbidden]));
  }
}

function judge(name, text) {
  const input = Buffer.from(text, 'utf8').toString('hex');
  return [name, input, Number(regex.test(text)), getter.call({text})];
}
const cases = fixed.map(([name, text]) => judge(name, text));
for (let i = 0; i < generated; i++) cases.push(judge(`generated ${i}`, randomText(i)));
process.stdout.write(JSON.stringify({
  revision, sourcePath, sha256: actualHash, fixed: fixed.length, generated, cases,
  cells: Object.fromEntries(Object.entries(cells).map(([name, text]) => [name, Buffer.from(text).toString('hex')])),
}));

// Run the pinned Lair lines with the host values needed by each piece.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

const { values } = parseArgs({ options: {
  'lair-copy': { type: 'string' },
  seed: { type: 'string', default: '2026' },
  random: { type: 'string', default: '300' },
} });
const path = 'src/backend/coedit.ts';
const source = (values['lair-copy']
  ? readFileSync(join(values['lair-copy'], path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'),
    'show', '8bd72631:' + path], { encoding: 'utf8' })).split(/\r?\n/);

function pin(first, copy) {
  for (const [i, line] of copy.split('\n').entries()) {
    assert.equal(source[first - 1 + i], line, `8bd72631:${path}:${first + i}`);
  }
  return copy;
}

const windowDecl = pin(25, 'const AI_WINDOW = 24_000;');
const headLines = pin(36, '  if (bytes.subarray(0, 8000).includes(0)) return undefined;');
const endingLines = pin(39, String.raw`  const crlf = /\r\n/.test(text);
  const lf = /(^|[^\r])\n/.test(text);
  return { text, mixed: /\r(?!\n)/.test(text) || (crlf && lf) };`);
const normalizeDecl = pin(43, String.raw`const normalize = (text: string): string => text.replace(/\r\n?/g, '\n');`);
const totalDecl = pin(393, '    const total = text.length;');
const stopLines = pin(395, `    let stop = Math.min(total, offset + AI_WINDOW);
    // 창 끝이 서로게이트 쌍 가운데면 한 칸 당긴다.
    if (stop < total && stop > offset) {
      const code = text.charCodeAt(stop - 1);
      if (code >= 0xd800 && code <= 0xdbff) stop--;
    }`);
const buildDecl = pin(404, '    const build = (body: string, end: number): CoeditAiPage => ({ ...head, offset, end, total, ...(end < total ? { nextOffset: end } : {}), text: body });');
const replaceLines = pin(532, `    const old = buf.doc.toString();
    if (old === next) return undefined;
    const limit = Math.min(old.length, next.length);
    let prefix = 0;
    while (prefix < limit && old.charCodeAt(prefix) === next.charCodeAt(prefix)) prefix++;
    let suffix = 0;
    while (suffix < limit - prefix && old.charCodeAt(old.length - 1 - suffix) === next.charCodeAt(next.length - 1 - suffix)) suffix++;
    if (prefix > 0 && old.charCodeAt(prefix - 1) >= 0xd800 && old.charCodeAt(prefix - 1) <= 0xdbff) prefix--;
    if (suffix > 0 && old.charCodeAt(old.length - suffix) >= 0xdc00 && old.charCodeAt(old.length - suffix) <= 0xdfff) suffix--;
    return ChangeSet.of({ from: prefix, to: old.length - suffix, insert: next.slice(prefix, next.length - suffix) }, old.length);`);

const aiWindow = new Function(windowDecl + '\nreturn AI_WINDOW;')();
const hasNulHead = new Function('bytes', headLines + '\nreturn false;');
const mixedEndings = new Function('text', endingLines);
const normalize = new Function(normalizeDecl.replaceAll(': string', '') + '\nreturn normalize;')();
const pageStop = new Function('text', 'offset', [windowDecl, totalDecl, stopLines, 'return stop;'].join('\n'));
const continuation = new Function('end', 'total', `
  const head = {};
  const offset = 0;
  ${buildDecl.replace('body: string, end: number', 'body, end').replace(': CoeditAiPage', '')}
  return build('', end).nextOffset;
`);
const replacement = new Function('buf', 'next', 'ChangeSet', replaceLines);

const hex = text => Buffer.from(text, 'utf8').toString('hex');
const scalarBoundary = (text, unit) => unit >= 0 && unit <= text.length
  && !(text.charCodeAt(unit) >= 0xdc00 && text.charCodeAt(unit) <= 0xdfff);
const byteAt = (text, unit) => {
  assert(scalarBoundary(text, unit));
  return Buffer.byteLength(text.slice(0, unit));
};

const cases = [];
function add(label, fields, expected) {
  cases.push({ label, input: fields.join('\t'), expected: String(expected) });
}
function nul(label, bytes) {
  add(label, ['N', bytes.toString('hex')], Number(hasNulHead(bytes) === undefined));
}
function endings(label, text) {
  add(label, ['M', hex(text)], Number(mixedEndings(text).mixed));
  add(label, ['E', hex(text)], hex(normalize(text)));
}
function resume(label, end, total) {
  add(label, ['C', end, total], continuation(end, total) ?? 'none');
}
function page(label, text, offset) {
  const stop = pageStop(text, offset);
  assert(scalarBoundary(text, stop));
  add(label, ['P', byteAt(text, offset), offset, hex(text)], stop);
  resume(label + '/at-stop', stop, text.length);
}
function replace(label, old, next) {
  const result = replacement({ doc: { toString: () => old } }, next, {
    of(change, length) {
      assert.equal(length, old.length);
      return change;
    },
  });
  const fields = ['R', hex(old), hex(next)];
  if (result === undefined) {
    assert.equal(old, next);
    add(label, fields, '0 0 0 0 0 0 0 0 0 1');
    return;
  }
  const { from, to, insert } = result;
  assert(from <= to);
  const insertEnd = from + insert.length;
  assert.equal(old.slice(0, from) + insert + old.slice(to), next);
  assert.equal(next.slice(from, insertEnd), insert);
  add(label, fields, [1, from, to, from, insertEnd,
    byteAt(old, from), byteAt(old, to), byteAt(next, from), byteAt(next, insertEnd), 1].join(' '));
}

add('window', ['W'], aiWindow);
nul('nul-empty', Buffer.alloc(0));
nul('nul-binary-without-zero', Buffer.from([0xff, 0x80]));
for (const index of [0, 1, 7998, 7999, 8000, 8001]) {
  const bytes = Buffer.alloc(8002, 0x61);
  bytes[index] = 0;
  nul(`nul-at-${index}`, bytes);
  nul(`nul-at-final-${index}`, bytes.subarray(0, index + 1));
}
nul('nul-head-full', Buffer.alloc(8000, 0x61));

for (const [i, text] of [
  '', 'text', '\r', '\n', '\r\n', '\r\r', '\r\r\n', '\r\n\r', '\r\n\r\n', '\n\n',
  '\r\n\n', '\n\r\n', 'é\r字\n😀\r\n', '😀\r\n字', 'é\n😀', '😀\r',
  'a\r\n\u2028\r\n', '\0\r\n😀\0\n', 'a\nb\rc', 'é\u0085\u2028\u2029',
].entries()) endings(`endings-${i}`, text);

page('page-empty', '', 0);
page('page-end-astral', 'é😀', 3);
page('page-before-astral', 'é😀', 1);
page('page-below-window', 'a'.repeat(23999), 0);
page('page-at-window', 'a'.repeat(24000), 0);
page('page-over-window', 'a'.repeat(24001), 0);
page('page-crosses-pair-at-end', 'é'.repeat(23999) + '😀', 0);
page('page-crosses-pair-with-tail', 'é'.repeat(23999) + '😀字', 0);
page('page-pair-ends-at-window', '字'.repeat(23998) + '😀x', 0);
page('page-pair-starts-at-window', 'a'.repeat(24000) + '😀x', 0);
page('page-crosses-pair-at-aligned-offset', '😀' + 'é'.repeat(23999) + '😀x', 2);
page('page-all-pairs-at-offset', '😀'.repeat(12002), 2);
resume('host-empty-page-before-total', 0, 2);
resume('host-fitted-shorter-than-window', 1, 24000);
resume('host-fitted-reaches-total', 24000, 24000);

const u10000 = String.fromCodePoint(0x10000);
const u10400 = String.fromCodePoint(0x10400); // Same low surrogate as U+10000.
for (const [i, [old, next]] of [
  ['', ''], ['', '字😀'], ['😀字', ''], ['é😀字\r\n', 'é😀字\r\n'],
  ['abc', 'abcX'], ['abcX', 'abc'], ['abc', 'Xabc'], ['Xabc', 'abc'],
  ['aéz', 'aêz'], ['a字z', 'a語z'], ['a😀z', 'a😁z'],
  ['a😀', 'a😁😀'], ['a😁😀', 'a😀'], ['😀', '😁😀'], ['😁😀', '😀'],
  ['😀😀😀', '😀😀'], ['😀😀', '😀😀😀'],
  ['😀😁😀', '😀😀'], ['😀😀', '😀😁😀'],
  [u10000, u10400], ['q' + u10000, 'q' + u10400 + u10000],
  ['😀', '😁\u{1fa00}'], ['😁\u{1fa00}', '😀'],
  ['😀a\r\n😀é', '😀a\n😀é'], ['\0é', '\0à'],
].entries()) replace(`replace-${i}`, old, next);

let rng = Number(values.seed) >>> 0;
function pick(length) {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return Math.floor(rng * length / 2 ** 32);
}
const atoms = ['a', 'b', 'é', 'ê', '字', '😀', '😁', u10000, u10400, '\u{1fa00}', '\r', '\n', '\0'];
const sample = length => Array.from({ length }, () => atoms[pick(atoms.length)]);
const randomCount = Number(values.random);
assert(Number.isSafeInteger(randomCount) && randomCount >= 0);
for (let i = 0; i < randomCount; i++) {
  const chars = sample(pick(65));
  const text = chars.join('');
  const label = `random-${i}`;
  endings(label, text);
  page(label, text, chars.slice(0, pick(chars.length + 1)).join('').length);
  if (i % 20 === 0) {
    const run = sample(250).join('');
    page(label + '/past-window', '😀' + run.repeat(Math.ceil(24002 / run.length)), 2);
  }
  const start = pick(chars.length + 1);
  const end = start + pick(chars.length - start + 1);
  replace(label, text, [...chars.slice(0, start), ...sample(pick(9)), ...chars.slice(end)].join(''));
  const bytes = Buffer.from(sample(pick(24)).join(''));
  const padding = Buffer.alloc(i % 5 === 0 ? 7989 + pick(25) : pick(12), 0x61);
  nul(label, Buffer.concat([padding, bytes]));
}
process.stdout.write(JSON.stringify(cases));

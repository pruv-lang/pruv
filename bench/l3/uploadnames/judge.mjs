import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join, posix } from 'node:path';
import { parseArgs } from 'node:util';

const { values } = parseArgs({ options: {
  'lair-copy': { type: 'string' }, seed: { type: 'string', default: '1' },
  random: { type: 'string', default: '100' },
} });
const path = 'src/backend/browser-upload.ts';
const lines = (values['lair-copy']
  ? readFileSync(join(values['lair-copy'], path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'),
    'show', 'b7af0679:' + path], { encoding: 'utf8' })).split(/\r?\n/);
const pins = [
  [
    29,
    [
      "function copyName(name: string): string {",
      "  const clean = name.replace(/[\\\\/\\u0000-\\u001f\\u007f]/g, '_').replace(/^[. ]+|[. ]+$/g, '');",
      "  return clean.slice(0, 200) || 'file';",
      "}",
      ""
    ]
  ],
  [
    35,
    [
      "function uniqueName(name: string, taken: Set<string>): string {",
      "  const { name: stem, ext } = parse(name);",
      "  let candidate = name;",
      "  for (let n = 2; taken.has(candidate); n++) candidate = `${stem} (${n})${ext}`;",
      "  taken.add(candidate);",
      "  return candidate;",
      "}",
      "",
      "/**",
      " * 올릴 파일을 검사하고 destDir 에 사본을 만든다. 실패·취소(signal)면 만든 사본 폴더를 스스로 지운다."
    ]
  ],
  [
    149,
    [
      "function sameAsRecord(record: Attachment, meta: UploadMeta): boolean {",
      "  if (meta.size !== record.size) return false;",
      "  return record.mode === 'copy' ? meta.sha256 === record.sha256 : !record.sha256 || meta.sha256 === record.sha256;",
      "}",
      ""
    ]
  ]
];
const exact = pins.map(([first, expected]) => expected.map((line, i) => {
  assert.equal(lines[first + i - 1], line, path + ':' + (first + i));
  return lines[first + i - 1];
}).join('\n'));

// Line 44 ends inside a comment, so evaluate only the complete functions.
const body = [exact[0], exact[1].split('\n').slice(0, 7).join('\n'), exact[2]].join('\n')
  .replace(/: Set<string>|: (?:Attachment|UploadMeta|string|boolean)\b/g, '');
const oracle = new Function('parse', body + '\nreturn { copyName, uniqueName, sameAsRecord };')(posix.parse);

const cases = [];
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
function add(op, label, args, expected) {
  cases.push({ label: op + '/' + label, input: [op, ...args].join(' '), expected: String(expected) });
}
function copy(label, name) {
  let expected = oracle.copyName(name);
  if (/[\uD800-\uDBFF]$/.test(expected)) expected = expected.slice(0, -1);
  add('copy', label, [hex(name)], hex(expected));
}
function extension(label, name) {
  const { ext } = posix.parse(name);
  add('ext', label, [hex(name)], Buffer.byteLength(name.slice(0, name.length - ext.length)));
}
function unique(label, name, taken, ops = ['unique-n', 'unique-name']) {
  assert.ok(name && !name.includes('\n'));
  const names = new Set(taken ? taken.split('\n') : []);
  let round = 0;
  const has = names.has.bind(names);
  names.has = candidate => {
    round++;
    return has(candidate);
  };
  const expected = oracle.uniqueName(name, names);
  const outputs = { 'unique-n': round, 'unique-name': hex(expected) };
  for (const op of ops) add(op, label, [hex(name), hex(taken)], outputs[op]);
}
function record(label, copyMode, recSize, hasSha, recSha, metaSize, metaSha) {
  const expected = oracle.sameAsRecord(
    { mode: copyMode ? 'copy' : 'link', size: recSize, sha256: hasSha ? recSha : undefined },
    { size: metaSize, sha256: metaSha },
  );
  add('record', label, [Number(copyMode), recSize, Number(hasSha), hex(recSha), metaSize, hex(metaSha)], expected);
}

for (const [i, name] of [
  '', '...', ' . ', ' .report.pdf.  ', '/', '\\', '\0\n\x1f\x7f',
  'a/b\\c\0d\x7fe', ' . 한😀.txt . ', '　report　',
  ...[199, 200, 201, 250].map(n => 'a'.repeat(n)),
  'a'.repeat(198) + '😀tail', 'a'.repeat(199) + '😀tail',
  'a'.repeat(200) + '😀tail', 'a'.repeat(199) + '한tail',
  'a'.repeat(200) + '한tail', 'a'.repeat(199) + '.tail',
].entries()) copy('edge/' + i, name);

// Direct basename edges also cover dots that copyName normally trims.
for (const [i, name] of ['.', '..', '.bashrc', 'a.', 'a.b.c', '...', ' .a', '한😀.txt', '한😀'].entries()) {
  extension('edge/' + i, name);
}
for (const [i, args] of [
  ['a.txt', ''], ['a.txt', 'a.txt'], ['a.txt', 'a.txt\na (2).txt'],
  ['a.txt', ['a.txt', ...Array.from({ length: 36 }, (_, j) => 'a (' + (j + 2) + ').txt')].join('\n')],
  ['plain', 'plain\n'], ['.bashrc', '.bashrc\n.bashrc (2)'],
  ['한😀.txt', '한😀.txt\n한😀 (2).txt\n'], ['a.txt', 'aa.txt\na (2).txt'],
].entries()) unique('edge/' + i, ...args);

const max = Number.MAX_SAFE_INTEGER;
for (const [i, args] of [
  [true, 0, false, '', 0, ''], [true, 0, true, '', 0, ''],
  [true, max, true, 'sha', max, 'sha'], [true, max, true, 'sha', max, 'other'],
  [false, max, false, 'ignored', max, 'meta'], [false, max, true, '', max, 'meta'],
  [false, 0, true, 'sha', 0, 'sha'], [false, 0, true, 'sha', 0, 'other'],
  [false, max, false, '', max - 1, ''], [true, 0, true, 'sha', 1, 'sha'],
].entries()) record('edge/' + i, ...args);

const count = Number(values.random);
const seed = Number(values.seed);
assert.ok(Number.isSafeInteger(count) && count >= 0 && Number.isSafeInteger(seed));
let state = seed >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}
const alphabet = ['a', '.', ' ', 'é', '한', '😀', '/', '\\', '\0', '\x7f'];
function randomText(length) {
  return Array.from({ length }, () => alphabet[pick(alphabet.length)]).join('');
}
for (let i = 0; i < count; i++) {
  const label = 'random/' + i;
  switch (i % 5) {
    case 0:
      copy(label, randomText(pick(300)));
      break;
    case 1:
      extension(label, oracle.copyName(randomText(pick(60))));
      break;
    case 2:
    case 3: {
      const name = oracle.copyName(randomText(pick(60)));
      const taken = new Set();
      const chain = pick(12);
      for (let j = 0; j < chain; j++) oracle.uniqueName(name, taken);
      unique(label, name, [...taken, oracle.copyName(randomText(5))].join('\n'),
        [i % 5 === 2 ? 'unique-n' : 'unique-name']);
      break;
    }
    case 4: {
      const size = pick(2) ? max - pick(16) : pick(16);
      const sha = randomText(pick(5));
      record(label, Boolean(pick(2)), size, Boolean(pick(2)), sha,
        pick(2) ? size : pick(16), pick(2) ? sha : randomText(pick(5)));
      break;
    }
  }
}
process.stdout.write(JSON.stringify(cases) + '\n');

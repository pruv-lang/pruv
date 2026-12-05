import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [copy, stage, seed, count] = process.argv.slice(2);
const lines = readFileSync(join(copy, 'src/renderer/review-comments.ts'), 'utf8')
  .split('\n').slice(113, 159);

// One SHA-256 per original source line, including comments and empty lines.
const hashes = `9efab10540e2bac6e88faa0c0cd47bef90b9442bff6a8679d58837c3cff8005f
80f4e1dbe9f2cf4b0d39e8567bfc334c5dc051f1315a7451c62811637753d26a
b652ea6ff538497f77ed9b05e33bd737b9337a94153879c468f166006541af82
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
f9ccaf213dfd647b5a34a25eabb4094a0db82a2af209e9b46bb75aa44109a1ac
7fddb6ea788c041b74a39475837236e8b1d10b64973d49a951ebcb3dc121ae8e
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
cfe696a9f24f4564a1b806ab670c3aa45168bb42a225a6b0185f447e17636904
fb4a0ddd76487f9a5bb06181eb407251c452669586f5bc3f2d8e7aa523315347
c8bcf68261404964e8270eea160227e287d9650eab13f0b721a852aff5983367
354c1211c423e6fa4562da16ea9a4c14db6e7ead79ace1c8c12d97f783c2f966
77922d62ef9337c5ad67f15d89969494a4f9e7844b47a529b167ed7ae19805bd
5921b63780e8853d39bb0619342c6348895774bab0e834b9171d2587722c23f9
302f1e6b79c9d3fde538d95aed5263246315e05b6162c8d827e5c60ecec4eaae
c7e2b78d772bbb486759ecaefc3f6a383c0b67d37eb03f0ff344bcbc8c8d23b0
f9ab0c3015bd0b8c06cca7ceb353afb8c03f035f717bd80d43a5308019fdec41
0b3408a44d0524cd79d9514d431a0cf9c3857549f3ba2aaa5f149f5a934e46e2
bb010fb79f97e39d2a0c8d15b9aa6627c18da19d3202f02623147ba8889d529e
02996248453de03887cccabb4571bd795bc79ba52e2b9b6ae79cfde2f047142f
200a81c85354986521f62e02ce88deba38a196f30124fc39db2ecc3bd6261ebc
b6864510dbd1407d84b0ab2ba6e39bf486fcabc768f2c02c0fecfa90bb77cbba
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
65cbbf0fa40e09e5c2b8f003ffae2e6c2713aa4f44aab50ccc115dac4aa1a4bc
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
b060c9c00dbd1b4c3e66a368f70379d2f48d0a4f2337fb89cea4a75550a6a774
b24f6b023205e10264b0ec70a5a0efee25ee7e123fd3eb7a0a454ee0b4ed9642
0fbada1cffc300af1fee35f7edfcfeb47074f5b4d240c83b767b173d257502cf
571db0fdd290c26700f52b51b5948529bd12bf73b6c02bbac7196005c3fb36f9
cbbd0226ce7054064053e011e127c7b333f567cea30a0d1cabdc1a099ffe9281
1cbaedbbe88933eaed66b4b81e8750b1b728b1e537058698127cb6d48aad573a
d71f20e8ddf18ffeb45bb029ea2da859175f768dc7a9739be7c141bfb9b5b5c0
808e094eabf0d1fc022bf1bfa8751fb6da71a32cc2ff34ea19c18ae2656dead9
c49e95ac06d788be1fa9c8dfa4abba9fc9efde8670e13daa812816c465ba386c
37dd0eb0d33bfa7c034c2520a91dab10cc71f66d89c7b94305cb46911e754fcd
9153e11a7abe177f2e6a382ac0c23733509eb6f7756ba93cd472446abfc7c6b2
28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af
b1b12f55a720d14323cdb00ba56b0a7e25c7eda3dfa18fda9613da8cd4ccd10a
4e7b24b4dba91ba48e3dd0f5930076ffc4a3341782aafef125786135531e598a
1abb8c3648424e25ceabe65bec58cf3cfdaa2e82fb14042113b9e49a9d61e413
e2b58c164169291224c42d7a7a8dbddf590589002beed43c0dbb81285f32dc1a
10462c70893cf290c5ce5b0ceeb748b570cc62ad1dc75cfcd34b0e9d52a766d0
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
7c2079f03609a0e711774e52688f2fb6dacb40bfb34bf47f5aedf585ba672785
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2`.split('\n');
assert.equal(lines.length, hashes.length);
lines.forEach((line, i) => {
  assert.equal(createHash('sha256').update(line).digest('hex'), hashes[i], 'Pinned Lair line ' + (114 + i));
});

const snippet = lines.join('\n') + '\n';
writeFileSync(join(stage, 'review-comments.ts'), snippet);
let store = [];
let notifications = 0;
const commentsIn = () => [...store];
const removeComment = id => { store = store.filter(c => c.id !== id); };
const notify = () => { notifications++; };
const oracle = new Function('commentsIn', 'removeComment', 'notify',
  stripTypeScriptTypes(snippet).replace('export function reattach', 'function reattach')
    + '\nreturn { splitLines, docLines, contextOf, findUnique, reattach };'
)(commentsIn, removeComment, notify);

const cases = [];
const hex = s => Buffer.from(s).toString('hex') || '-';
const strings = xs => 'v' + xs.map(hex).join(',');
const numbers = xs => 'v' + xs.join(',');
const add = (label, words, expected) => cases.push({
  label, input: words.join(' '), expected: expected.join(','),
});
const statuses = ['saved', 'inserted', 'resolved', 'lost'];

function match(label, doc, text, before = [], after = []) {
  const expected = oracle.findUnique(oracle.docLines(doc), { text, before, after });
  add(label, ['F', hex(doc), hex(text), strings(before), strings(after)], [expected ?? 0]);
}

function attach(label, doc, comments) {
  const relevant = comments.map((c, id) => ({
    rel: 'file', id, from: 999, to: 1000, verified: true, ...c,
  }));
  const outside = { rel: 'other', id: -1, status: 'saved', verified: true };
  store = [...relevant, { ...outside }];
  notifications = 0;
  oracle.reattach('folder', 'scope', 'file', doc);
  assert.equal(notifications, 1);
  assert.deepEqual(store.find(c => c.id === -1), outside);
  const expected = relevant.flatMap((c, i) => {
    if (!store.includes(c)) return [0, 0, 0, 2];
    if (!c.verified) return [0, 0, 0, 1];
    return [c.from, c.to, 1, comments[i].status === 'lost' && c.status === 'saved' ? 3 : 0];
  });
  const ends = key => {
    let end = 0;
    return numbers(comments.map(c => (end += c[key].length)));
  };
  add(label, ['R', hex(doc), strings(comments.map(c => c.text)),
    strings(comments.flatMap(c => c.before)), ends('before'),
    strings(comments.flatMap(c => c.after)), ends('after'),
    numbers(comments.map(c => statuses.indexOf(c.status)))], expected);
}

function contextCase(n, from, to) {
  const captured = [];
  const lines = Array.from({ length: n }, (_, i) => String(i));
  const slice = lines.slice.bind(lines);
  lines.slice = (lo, hi) => {
    captured.push(Math.min(n, lo), Math.min(n, hi));
    return slice(lo, hi);
  };
  oracle.contextOf(lines, from, to);
  add('context ' + [n, from, to].join('/'), ['C', n, from, to], captured);
}

for (const doc of ['', 'a\n', 'a\n\n', '\u03b1\r\n\ud55c\r\u{1f600}\n', '\r\n', '\r\r\n\n', 'a\u0000b']) {
  for (const variant of ['doc', 'range']) {
    // Translate each oracle line back to byte offsets in the original input.
    let offset = 0;
    const expected = oracle[variant === 'doc' ? 'docLines' : 'splitLines'](doc).flatMap(line => {
      const start = offset;
      offset += line.length;
      const end = offset;
      if (doc.slice(offset, offset + 2) === '\r\n') offset += 2;
      else offset++;
      return [Buffer.byteLength(doc.slice(0, start)), Buffer.byteLength(doc.slice(0, end))];
    });
    add('spans ' + variant + ' ' + JSON.stringify(doc), ['S', hex(doc), variant === 'doc' ? 1 : 0], expected);
  }
}
for (const n of [0, 1, 4]) {
  for (const from of [1, 2, 3, 8]) {
    for (const to of [0, 1, 4, 8]) contextCase(n, from, to);
  }
}

match('empty document', '', '');
match('one final newline', 'a\n', '');
match('two final newlines', 'a\n\n', '');
match('range ends in newline', 'a\r\n\r\n', 'a\n');
match('head with short context', 'a\rb\r\nc', 'a', [], ['b', 'c']);
match('tail with short context', 'a\nb\n\ud55c', '\ud55c', ['a', 'b'], []);
match('two matches', 'x\nx\n', 'x');
match('no matches', 'x', 'y');
match('before resolves duplicate', 'a\nx\nb\nx', 'x', ['b'], []);
match('after resolves duplicate', 'x\na\nx\nb', 'x', [], ['b']);
attach('no comments', 'a', []);
for (const status of statuses) {
  attach('empty singleton ' + status, '', [{ text: '', before: [], after: [], status }]);
}
attach('all status transitions', 'a\r\nb\r\ud55c\n', statuses.flatMap(status => [
  { text: 'b\r\ud55c', before: ['a'], after: [], status },
  { text: 'missing', before: [], after: [], status },
]));
attach('offsets with uneven contexts', 'a\r\nb\r\u03b1\n\u{1f600}', [
  { text: 'a', before: [], after: ['b', '\u03b1'], status: 'lost' },
  { text: '\u03b1', before: ['a', 'b'], after: ['\u{1f600}'], status: 'saved' },
  { text: '\u{1f600}', before: ['\u03b1'], after: [], status: 'inserted' },
]);

let state = Number(seed) >>> 0;
const random = n => {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return Math.floor(state / 4294967296 * n);
};
const alphabet = ['', 'a', 'b', '\ud55c', '\u{1f600}'];
const line = () => alphabet[random(alphabet.length)];
const joinLines = xs => xs.reduce((s, x, i) =>
  s + (i ? ['\r\n', '\r', '\n'][random(3)] : '') + x, '');
for (let i = 0; i < Number(count); i++) {
  const doc = joinLines(Array.from({ length: 1 + random(12) }, line));
  const lines = oracle.docLines(doc);
  const comments = Array.from({ length: 1 + random(5) }, () => {
    const from = 1 + random(lines.length);
    const to = Math.min(lines.length, from + random(3));
    const context = oracle.contextOf(lines, from, to);
    return {
      text: random(4) ? joinLines(lines.slice(from - 1, to)) : line(),
      before: random(3) ? context.before : [],
      after: random(3) ? context.after : [],
      status: statuses[random(4)],
    };
  });
  const { text, before, after } = comments[0];
  match('random match ' + i, doc, text, before, after);
  attach('random batch ' + i, doc, comments);
}
console.log(JSON.stringify(cases));

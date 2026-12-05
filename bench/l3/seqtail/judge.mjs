import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [mode, work, source, seed, count] = process.argv.slice(2);
const read = name => readFileSync(join(work, name), 'utf8').trimEnd().split('\n');

if (mode === 'check') {
  const expected = read('expected.txt');
  const actual = readFileSync(source, 'utf8').trimEnd().split('\n');
  assert.equal(actual.length, expected.length, 'answer count');
  let differences = 0;
  for (let i = 0; i < expected.length; i++) {
    if (actual[i] !== expected[i] && differences++ < 5) {
      console.error(`case ${i + 1}: expected ${expected[i].slice(0, 60)}, got ${actual[i].slice(0, 60)}`);
    }
  }
  console.log(`${expected.length} cases, ${differences} differences`);
  process.exit(differences ? 2 : 0);
}

assert.equal(mode, 'prepare');
const excerpt = readFileSync(source, 'utf8').split('\n').slice(32, 70);
const pins = `hGR05nX8N1iZXwsBl8e22buVvhxjmm9WAcRy/12k+QY=
47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=
m691CzrUgtrCnzVQuiShaVL/5QW6HEQEJObDPRV7J6w=
jH+huzLqjtMs49p9p8YcustvWbeqNlpJtdeMOqg2oYU=
47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=
xx3ccIxD4NJXHtGz15ol6UWAZhXAIMJiVkUMgwAUyAU=
trCmYqBvZQEaUo4Bkb4vRFS3FbTKIv2K7rI5cWQ/QJk=
Y9bf+wY04AQyRJrCyGbZIkjBFHxfWpmG25hMKgFWPT4=
kYrbCwU8k9J5tC9z9hlsUHfLO3mcCLWd5pK7hrYXLWI=
lzmuClW8L6iFk/imSAfWyq3cS57XJC0CjwC52JKo8JU=
c32xZsea6Y5Eu+WtQ+A783dPezaWBohC1Wpy6GPf6yA=
2U5HlfdivaIXfak2j0UufH1ysrimv0qRC25y2UGtD6k=
0Qs2qnSlm89KiBhYN/ZYr682Ru/yuxbDko0OkzXpRdI=
47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=
80dRq4zKKYJCwI2laY2ke3X6gsfS+SEiZ0nn1fNqT4g=
C4X2OqKWp92O93TRDHznN1bDQP7aO49ghAWgXrVjNxQ=
wfvmYgAyVxwLCYS9HlEzoWdfBFuFwDDYWIwiQmyWX70=
zYmIcbSpaW6TeGx48oIPj+Rk23QVB0thurH23cU31Ik=
qsjtHlWz0hH67FZIA1iGWN6dKnU9h3u5o8Hl6B6KIJs=
hckRz+m/500d1MvTTzCZkergWQt3gvWlsBB/3kDNqM4=
XMsvKH+I5LPWpBNXUYiVdhclr3w9oSorhlVlqoySaaI=
6D3JsULgEqs7pqfxm6z0tNsxKFGXcYCmBUKuQk2VS7I=
VKxQDB62MzZ9IvRAIUlEWOpRO0pOl+t5McQhbOkFjUs=
c32xZsea6Y5Eu+WtQ+A783dPezaWBohC1Wpy6GPf6yA=
9+wGciUghedAVj7bCJLSdNMF1obPVNpNV2fRU8RtsQc=
TpVTeKla/igeYYjHEZlR4sBfbrWGV5bS09jxVYPkZ9g=
X0BJbMSJXQXrRHVeZU501R7k/w7iOo13c+CuSyDxfBQ=
9akDCENHYV3cXYa6x4lEjARNNIUJ70j5AfnSuGT2kbo=
NcBMcjAUyp8QmMFiJZCYIXo0VGRbNmOvprsgqOi2+U4=
0Qs2qnSlm89KiBhYN/ZYr682Ru/yuxbDko0OkzXpRdI=
47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=
Z3HPuX9ez0PsN49vgqogi+qeC9IyPpoBmjj73f2rAZY=
lU47JDKdifUd3zwemFSdYqmcfZ/Z9dD9TNJ1D5uan+A=
IMEN2O3A4IzRw4csTr75Y2ICvB73/t3VCsEceNU0TP8=
feqKyBsjYrr6qXDTfL6ojxgVjp9aERqi9kRrgHyeanA=
IBzrZo+9DkUODPklGfkm6x1X6/+00259cUqUps3sBmc=
vdmSLlip0GLFpULb8NomG8Ualj+Sinao5PRfRCgz10o=
0Qs2qnSlm89KiBhYN/ZYr682Ru/yuxbDko0OkzXpRdI=`.split('\n');
assert.equal(excerpt.length, pins.length);
excerpt.forEach((line, i) => {
  assert.equal(createHash('sha256').update(line).digest('base64'), pins[i], `model-worker.ts:${33 + i}`);
});
// Strip only the type annotations of the three pinned functions and their table.
const js = excerpt.join('\n').replace(': Record<number, string>', '')
  .replaceAll(': string', '').replace(/\): (number|boolean|string) \{/g, ') {');
const { lastIntroducer, sequenceDone, nextTail } =
  new Function(js + '\nreturn { lastIntroducer, sequenceDone, nextTail };')();

const input = [];
const expected = [];
function hex(s) {
  const bytes = Buffer.from(s, 'utf8');
  assert.equal(bytes.toString('utf8'), s, 'Rust cases must be valid Unicode scalars');
  return bytes.toString('hex') || '-';
}
function emit(op, result, ...args) {
  input.push([op, ...args.map(hex)].join(' '));
  expected.push(String(result));
}
function tail(previous, data) {
  const result = nextTail(previous, data);
  emit('tail', hex(result), previous, data);
  return result;
}
function check(text) {
  const at = lastIntroducer(text);
  emit('last', at < 0 ? -1 : Buffer.byteLength(text.slice(0, at)), text);
  emit('done', Number(sequenceDone(text)), text);
  tail('', text);
}

const esc = '\x1b';
const c1 = ['\x9b', '\x9d', '\x90', '\x9f', '\x9e', '\x98'];
const st = '\x9c';
const bel = '\x07';
const prefixes = [...c1, ...[...'[]P_^X()*+-./#% '].map(kind => esc + kind)];
for (const a of ['', esc, ...c1, st, '©', '한', '😀', 'z', '\0']) {
  for (const b of ['', esc, ...c1, st, '©', '한', '😀', ...'[]P_^X()*+-./#% ']) {
    check(a + b);
    check(a + b + '0');
  }
}
for (const prefix of prefixes) {
  for (const body of ['', '0', '?', '@', '~', '\x7f', '한😀', bel, st, esc + '\\']) {
    check(prefix + body);
    check('한😀' + esc + prefix + body);
  }
}
for (const seq of [...prefixes.map(p => p + '12한😀' + st), esc + '[31m',
  esc + ']0;title' + bel, esc + 'Ppayload' + esc + '\\', esc + '(B']) {
  const chars = [...seq];
  for (let i = 0; i <= chars.length; i++) {
    const previous = tail('', chars.slice(0, i).join(''));
    tail(previous, chars.slice(i).join(''));
  }
  let previous = '';
  for (const char of chars) previous = tail(previous, char);
}
for (const limit of [65535, 65536, 65537]) {
  for (const char of ['0', '한', '😀']) {
    const n = limit - 2;
    const body = char.repeat(Math.floor(n / char.length)) + '0'.repeat(n % char.length);
    check(esc + ']' + body);
    tail(esc + ']', body);
  }
}

let state = Number(seed) >>> 0;
function random(n) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % n;
}
const atoms = [...prefixes, esc, st, bel, '한', '😀', '©', '[', ']', '?', '@', '0', '\\'];
function chunk() {
  const size = random(20);
  return Array.from({ length: size }, () => {
    const scalar = random(0x110000 - 0x800);
    return random(4) ? atoms[random(atoms.length)] :
      String.fromCodePoint(scalar >= 0xd800 ? scalar + 0x800 : scalar);
  }).join('');
}
for (let i = 0; i < Number(count); i++) {
  const data = chunk();
  check(data);
  tail(chunk(), data);
}
writeFileSync(join(work, 'cases.txt'), input.join('\n') + '\n');
writeFileSync(join(work, 'expected.txt'), expected.join('\n') + '\n');
console.log(`${input.length} cases from pinned Lair source`);

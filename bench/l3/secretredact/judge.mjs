import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

const [source, wirePath, seed, randomCount] = process.argv.slice(2);
const file = 'desktop/browser/secret-guard.ts';
const pins = {
  "35": [
    "dd328dc0807a37fc8eeeb0a30d1ca46fc3001a6f3043cd3652a81afa93d22d24"
  ],
  "43": [
    "2e9dc1a21b74a4c730ca345dea2de9ddba2e5fd928a95e6291e7b99a34863760",
    "ee5a6d64e15bf903ccc2e13d7c9a7b89e6c150e56a48951fa4dc54b171b0a26c",
    "6ecd70d6873af96a55d6d2e6420e641115ce7debd07148977d9a5a7510de5cc5",
    "eb6ca65c409249418a08b03288f2ad264f74bf26788de43a70c321a02e3e6876",
    "74afa8dd02922f88edd1a681e780880600efd4376692e01f5dc16d5e9980b95d",
    "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
  ],
  "50": [
    "ef96f678a2b0cc08e95c6124a15e863ac58c7cc6e371da2042b8fdf16d91d3f3",
    "838e14561d242c2b5f7b7c330041aac61191d8b0f8436fbc74a225ab853b330c",
    "6832b808b4151d448c112c8fb33ae8fe706d8ce570c7470a686ce2d16f88b73f",
    "1e655da27b30d175a26654cf0d36b38723d67f0ee0c89731a772c9ca788d7102",
    "9effc0ed2bc1622a692607e3bcdfbc19da60f312772ed69f9b99143d83789e0e",
    "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
    "20d0f7451411bfb72226f1be12e936d3b2ba74b5d1bf76812bf7ceacaa4c7883",
    "50c74b2b7e7d5819288967318da13bbad7f631676902f75509980b5c35bde7f3",
    "05b49b58048f6b7a19a4d5ee9e5c6c988b6fb389e71939bbe061393923cc6d12",
    "5be5a2a50ac9e7d6e9ea206ff76cd22afdfd87bbb0ab960dddf4a94d2861c465",
    "0b4c86c09a7a13b417178d49717dcc71099b61d02371ac733b7193c1aec2aa62",
    "7bfc66bb3c210c5227e4dfcf0e52fdccc43b73ef74e29abfe9622eb498620ac9",
    "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
    "5c71e049e403e8a12015a205291dc326a75a4ee0a287c8de31098105f22fac66",
    "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
  ],
  "66": [
    "59cd752ba5342ea69d99270d9021ad6d1ee185772c33ea2fa01e44b0fd165979"
  ],
  "72": [
    "b62e8bce55edbd4fa068b9a818a09f279d6c688ab1ceb04e44abeb60864cbdd7",
    "41df33f9f338d41034ef50cd0bf42b5b587b26d753365ce4dc096a404228bdab",
    "7d96f875555f50897be7c4d7f45ce68bf329b782b49678deaa68834ffa4cd588",
    "f1f53ba3e61b1878fb69e793b3fee8fa5cf7fc6db2f11f0af81e96c347c66406",
    "c985d489a6957ec392d9520ad6a6e7e0df7f93bb71bda54a3c8bd52bebbbeb83",
    "8817cd81a67da2710671db66d1cfcc7635eb233388e21e2e2b6b8b96c4ff299e",
    "fff6be8984d90d7dfe577117593705277d3bf7db72f400ecd8d69d5d1f61d23c",
    "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
  ],
  "81": [
    "f18e0dd66b824cbbe4a178125f4028589344c35d364929f9615ae9ce4452774c",
    "b25c4e51075fdc48a9317d17f79c4b1ac4f2cd35e5f39fade0592f607c625255",
    "1b08d9a82eb949679dcde709d661275a13aa6a62b5d5f1e150f445b7a58a96de",
    "73e3e4e6be11e14e04d48f5ff3d87e265a66cf2453060735055fe4fe3a385a15",
    "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
  ]
};

const lines = readFileSync(join(source, 'src', file), 'utf8').split('\n');
const pinned = Object.entries(pins).flatMap(([start, hashes]) => hashes.map((hash, offset) => {
  const number = Number(start) + offset;
  const line = lines[number - 1];
  assert.notEqual(line, undefined, file + ':' + number);
  assert.equal(createHash('sha256').update(line).digest('hex'), hash, file + ':' + number);
  return line;
})).join('\n').replace(/^export /gm, '');

// Host fakes for the two callees that stay on the host: unknownSecretNodes and secretCaptureNodes.
const unknown = new WeakSet();
const fieldNodes = new WeakMap();
const {redactSecretText, networkSecretRedactor, rebuildSecrets, secrets, recentSecrets} = new Function(
  'unknownSecretNodes', 'secretCaptureNodes',
  stripTypeScriptTypes(pinned) + '\nreturn {redactSecretText, networkSecretRedactor, rebuildSecrets, secrets, recentSecrets};'
)(tab => unknown.has(tab), tab => fieldNodes.get(tab) ?? []);

// xorshift32 from the seed
let state = (Number(seed) >>> 0) || 1;
const rnd = n => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state % n; };
const pick = list => list[rnd(list.length)];

const hex = text => 'x' + Buffer.from(text).toString('hex');
const rows = [];
const counts = {R: 0, K: 0, V: 0, N: 0, W: 0};
const push = (tag, ...fields) => { counts[tag]++; rows.push([tag, ...fields].join(' ')); };
const lensWord = values => values.length ? values.map(v => Buffer.byteLength(v)).join(',') : '-';
const joined = values => hex(values.join(''));
// Values reach the entry in Set insertion order (deduplicated), as the TS iterates them.
function setOf(values) { return new Set(values); }

function redactRow(text, values) {
  const tab = {};
  const set = setOf(values);
  secrets.set(tab, set);
  const expected = redactSecretText(tab, text);
  const vs = [...set];
  push('R', hex(text), joined(vs), lensWord(vs), hex(expected));
}
function emptyRow(text) {
  const tab = {};
  secrets.set(tab, new Set());
  const expected = redactSecretText(tab, text);
  push('R', hex(text), 'x', '-', hex(expected));
}
function keepRow(text) {
  const tab = {};
  fieldNodes.set(tab, [{text}]);
  rebuildSecrets(tab);
  const kept = secrets.get(tab)?.has(text) ? 1 : 0;
  push('K', text.length, kept);
}
function verdictRow(hasValues, unknownNodes) {
  const tab = {};
  if (hasValues) secrets.set(tab, new Set(['abc']));
  if (unknownNodes) unknown.add(tab);
  const out = redactSecretText(tab, 'xabcx');
  push('V', hasValues ? 1 : 0, unknownNodes ? 1 : 0, out === 'xabcx' ? 0 : out === '\u25a0' ? 1 : (assert.equal(out, 'x\u25a0x'), 2));
}
function networkRow(hasCurrent, hasRecent, unknownNodes) {
  const tab = {};
  if (hasCurrent) secrets.set(tab, new Set(['abc']));
  if (hasRecent) recentSecrets.set(tab, new Set(['def']));
  if (unknownNodes) unknown.add(tab);
  const out = networkSecretRedactor(tab)('xabcxdefx');
  const code = out === 'xabcxdefx' ? 0 : out === '\u25a0' ? 1 : 2;
  if (code === 2) assert.equal(out, 'x' + (hasCurrent ? '\u25a0' : 'abc') + 'x' + (hasRecent ? '\u25a0' : 'def') + 'x');
  push('N', hasCurrent ? 1 : 0, hasRecent ? 1 : 0, unknownNodes ? 1 : 0, code);
}
function composeRow(text, current, recent) {
  const tab = {};
  if (current) secrets.set(tab, setOf(current));
  if (recent) recentSecrets.set(tab, setOf(recent));
  const expected = networkSecretRedactor(tab)(text);
  const c = current ? [...setOf(current)] : [];
  const r = recent ? [...setOf(recent)] : [];
  push('W', hex(text), joined(c), lensWord(c), joined(r), lensWord(r), hex(expected));
}

// Deterministic boundaries.
const BOX = '\u25a0';
const fixed = [
  ['', ['abc']], ['abc', ['abc']], ['xabcx', ['abc']], ['abcabc', ['abc']], ['aaaa', ['aa']], ['aaa', ['aa']],
  ['aaaaa', ['aaa', 'aa']], ['abcdef', ['abc', 'bcd', 'cde']], ['abcdef', ['bcd', 'abcdef']],
  ['abcdef', ['abcdef', 'bcd']], ['abcdef', ['abc', 'def']], ['abcdef', ['bcd', 'ef']], ['abcdef', ['xyz']],
  ['ab' + BOX + 'ab', [BOX + 'ab', 'ab']], [BOX + BOX, [BOX]], ['a\u00e9b\u00e9', ['\u00e9']],
  ['\ud83d\ude00x\ud83d\ude00', ['\ud83d\ude00']], ['a\u00e9\u00e9\u00e9b', ['\u00e9\u00e9', '\u00e9']],
  ['abcdefgh', ['abc', 'cdefgh', 'bcdefg']], ['abcabcabc', ['abca', 'bcab', 'cabc']],
  ['hello pass1234 world pass1234', ['pass1234', 'ss12']], ['xxxx', ['xx', 'x']], ['abab', ['ab']],
  ['abab', ['aba', 'bab']], ['abcabc', ['abcabc', 'cab']],
];
for (const [text, values] of fixed) redactRow(text, values);
emptyRow('abc'); emptyRow('');
redactRow('', []); redactRow('abc', []);
for (const hasValues of [false, true]) for (const unknownNodes of [false, true]) verdictRow(hasValues, unknownNodes);
for (const c of [false, true]) for (const r of [false, true]) for (const u of [false, true]) networkRow(c, r, u);
for (const text of ['', 'ab', 'abc', 'abcd', '\u00e9\u00e9', '\u00e9\u00e9\u00e9', '\ud83d\ude00', '\ud83d\ude00a', '\ud83d\ude00\ud83d\ude00', '\u4e2d\u6587', '\u4e2d\u6587\u5b57', BOX + BOX + BOX, 'a'.repeat(200), 'a'.repeat(201)]) keepRow(text);
composeRow('xabcxdefx', ['abc'], ['def']); composeRow('xabcxdefx', ['abc'], null); composeRow('xabcxdefx', null, ['def']);
composeRow('abcdef', ['abc'], ['bcd']); composeRow('abcdef', ['cde'], ['abc', 'def']); composeRow('', ['abc'], ['def']);
composeRow('a' + BOX + 'b', ['a' + BOX], [BOX + 'b']); composeRow('abcabc', ['abc'], [BOX]);

// Random rows over a small alphabet so overlaps are frequent.
const alphabet = ['a', 'b', 'ab', BOX, '\u00e9', '\ud83d\ude00', 'c', '\u4e2d'];
const word = max => { let s = ''; const n = 1 + rnd(max); for (let i = 0; i < n; i++) s += pick(alphabet); return s; };
const count = Number(randomCount);
for (let i = 0; i < count; i++) {
  const values = []; const k = 1 + rnd(5);
  for (let j = 0; j < k; j++) values.push(word(1 + rnd(3)));
  let text = ''; const n = rnd(14);
  for (let j = 0; j < n; j++) text += rnd(4) === 0 ? word(2) : pick(values);
  if (i % 5 === 4) {
    const recent = []; const m = 1 + rnd(3);
    for (let j = 0; j < m; j++) recent.push(word(2));
    composeRow(text, i % 10 === 4 ? values : null, recent);
  } else redactRow(text, values);
}
// A few long rows.
for (let i = 0; i < 20; i++) {
  const values = []; for (let j = 0; j < 8; j++) values.push(word(3));
  let text = ''; for (let j = 0; j < 200; j++) text += rnd(3) === 0 ? word(3) : pick(values);
  redactRow(text, values);
}
writeFileSync(wirePath, rows.join('\n') + '\n');
console.log(rows.length + ' rows: ' + Object.entries(counts).map(([k, v]) => k + ' ' + v).join(', '));

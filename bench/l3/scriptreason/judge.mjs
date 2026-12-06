import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

const [source, wirePath, seed, randomCount] = process.argv.slice(2);
function excerpt(path, start, hashes) {
  const lines = readFileSync(join(source, path), 'utf8').split('\n');
  return hashes.map((hash, i) => {
    const line = lines[start + i - 1];
    assert.notEqual(line, undefined, path + ':' + (start + i));
    assert.equal(createHash('sha256').update(line).digest('hex'), hash, path + ':' + (start + i));
    return line;
  }).join('\n');
}

const script = 'src/backend/automation/script-host.ts';
const lines = [
  excerpt(script, 93, [
    'ec0fbabf471891a3e43834635783b48a747a862b294c5b69be0bc72c86076282',
  ]),
  excerpt(script, 105, [
    '2409d01412a46db9ea193213b293da0322b02ad9711faa82b8bce88b4be15a3b',
    '5c85d3f1026b19fc0c086537ae91d8e2b283407df8663c22db4b0ea0dad1e11c',
    'ada45dc78d941e9e5ff4cd5f8a7bf0c36d1cd4964ba6b7c800997b632461cb53',
    '9f0fd2669c56643d1dda920f9a990c561d15fc486461790bd1f45ea17800fca3',
    '884c0027ac7be5ea30610cf6a15553bdde20b5137e227353f333d17950b4e7a1',
    '32e18c9edb0819f8008b16c025bb628bd58c32322fbca4c8f544b213e00c6a09',
    '1542501af8efb2288bd4727aab84223d118316de67c0f94163ba8765bd03cdee',
    '10461e627d7bec9bb4378dec6dcb4eefb3a59f140d5462952df341045cad3f66',
    '9209e16f76556b88b6e726418804a6769550c6f7f0aa946a00137f55bfef4e38',
    '38caf1be5ea22b42d69a7525a51cd7cdbbec10d70f1d845ef3eba703ef3196ed',
    'd9d5ce33600b5e50d4ffdc2b27dbf12cff18f966d5509fe490a8804eae7b5c65',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    '9c646a47d463fa2769d67175e479e991dd753821978ccfe774ffe54c5ba0879f',
    '10f9bc7f5761357d502e27cbefc1ef3ab89724e6f4012b50251d6a03b071853e',
    '3726d4302ea3c293ab364456d61283e333e27eb0506daa1a351009169e95c5d9',
  ]),
  excerpt(script, 123, [
    '092d2f90d1f67e4fc3e0f1e1f88af3b22bea2b454881a875f26376a649163380',
    '4abea6b8c82b62a44e8b3d9e4a94a3b8d97c87a6e2ce751781cddd8356f50223',
    '29a0ad51f5c08eea266903e86ddcf9a21745fa4e09be4c4c43f6653db08a7b48',
    'e27fd21e457595457c6a6acd48787d933d0b044c673bd3d4750c6bcd4b44c471',
    'e4f70809f0d2b7af599af9654d791f4f64cddf3cf781fcbf0dfb87f21d0f7b1e',
    '7146cf775c14b3468bddc94c7542514dc2dce39f9870b73c6466da42330bd6b5',
    '16a9df787c656357fbf7efedc9e67f26fbb80844635405fed1536401f11d1963',
    '28917ebbeb5eed34079a2c3403f23542fae924a23b0466144fff53520a1582a4',
    'b4182715966f2a644a7df3d15e2c1840eb53b5700ba8ec89baaa98d36bb35d8d',
    'c32a2a6bd4578189fed15b300882430841de4618b48a0472a8f58a627d09b797',
    '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
    'e2ce0c91c8d1639bae3460ecf7c5262423754ed1be56a345f92b454aac4423e3',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  ]),
  excerpt('src/shared/task-actions.ts', 28, [
    '7e04090ae17894915019a3b9d6e6681864d74757b65781e66b2de1a84944efbc',
    'd8562abb7de423b5fceca4591891aae21d4bd6843f3a18dffe0015ce330bd010',
    '490749d2f2f30aebc09edcecbd25cf6028fa379ef7116b75947cf96e659ee3fc',
    'd416792ed37ee8f75d0f8a76fe57c0f991575cba5e25cd11f64e8b552aa5e35c',
    '01fa57cdc0a6fc9a398241ebbc0da2f9c3c21ce211ddfd261df0261ff139a83e',
    '8c2557951240652fb60dc14c686511210ca0ce649684aeb42eaaab243f03617b',
    '5efdb21d03ded95f532618bd0193b942a6eed58c07110f79725ab167b4aeaae2',
    '69294f700c57c1d5c3340ca350f1c9b2c7322dfaf3a41ef1ec26ced7dbfde8c2',
    '4370303bb88a4d5e4bffe96ea6d45b3f53dffbe4c4feff1de4dc646e0842bab9',
    'ba9801d22e0a4c850a6197b4a4127fd02bf4d9e7c10f9d31d797605a540c1065',
  ]),
];
const oracle = new Function(stripTypeScriptTypes(lines.join('\n').replace(/^export /gm, '')) +
  '\nreturn {stderrReason, text, whole, needsOf, TASK_EVENT_LIMITS};')();
const limits = oracle.TASK_EVENT_LIMITS;
const rows = [];
const counts = {stderr_reason: 0, text_ok: 0, whole_kind: 0, needs_plan: 0};
let kd = 0;
const hex = s => 'x' + Buffer.from(s).toString('hex');
const list = xs => xs.length ? xs.join(',') : '-';
function row(group, tag, ...fields) {
  counts[group]++;
  rows.push([tag, ...fields].join(' '));
}

// Projection for cuts that leave an unpaired UTF-16 surrogate.
function project(s) {
  const projected = s.replace(/[\uD800-\uDFFF]/gu, '');
  if (projected !== s) kd++;
  return projected;
}

function stderrCase(input) {
  row('stderr_reason', 'S', hex(input), hex(project(oracle.stderrReason(input) ?? '')));
}
function textCase(input, max) {
  const string = typeof input === 'string';
  row('text_ok', 'T', +string, string ? input.length : 0, max, +(oracle.text(input, max) !== undefined));
}
function wholeCase(input, max) {
  const kind = input === undefined ? 0 : Number.isSafeInteger(input) ? 2 : 1;
  const result = oracle.whole(input, max);
  row('whole_kind', 'W', kind, kind === 2 ? input : 0, max,
    result === undefined ? -1 : result === null ? -2 : result);
}
function needsCase(raw, count = limits.needsMax, nameMax = limits.needNameMax, labelMax = limits.needLabelMax) {
  // The function closes over the pinned object. Reuse it for parameter-boundary fixtures.
  const saved = {...limits};
  let expected;
  try {
    Object.assign(limits, {needsMax: count, needNameMax: nameMax, needLabelMax: labelMax});
    expected = oracle.needsOf(raw);
  } finally {
    Object.assign(limits, saved);
  }
  let names = '', labels = '';
  const layout = [], firstIndex = new Map();
  for (const item of Array.isArray(raw) ? raw : []) {
    const entry = item && typeof item === 'object' ? item : {};
    const name = typeof entry.name === 'string' ? entry.name : '';
    const label = typeof entry.label === 'string' ? entry.label : undefined;
    if (!firstIndex.has(name)) firstIndex.set(name, layout.length / 2);
    layout.push(Buffer.byteLength(name), label === undefined ? -1 : Buffer.byteLength(label));
    names += name;
    labels += label ?? '';
  }
  const rendered = expected.flatMap(({name, label}) => [firstIndex.get(name), hex(name), hex(project(label))]).join(',');
  row('needs_plan', 'N', hex(names), hex(labels), list(layout), count, nameMax, labelMax, rendered || '-');
}

const invalid = [null, false, true, [], {}, 0, 1, NaN, Infinity, -Infinity];
for (const max of [-1, 0, 1, 64, 2000]) {
  for (const input of [undefined, ...invalid, '', ' ', '\0', '한', '😀']) textCase(input, max);
  for (const n of [max - 1, max, max + 1].filter(n => n >= 0)) {
    textCase('한'.repeat(n), max);
    textCase('😀'.repeat(Math.floor(n / 2)) + 'a'.repeat(n % 2), max);
  }
}
const safe = Number.MAX_SAFE_INTEGER;
for (const max of [-1, 0, 1, 20, safe - 1, safe, safe + 1]) {
  for (const input of [undefined, ...invalid, '1', -0, -1, -safe, -safe - 1, 0.5, -0.5,
    max - 1, max, max + 1, safe - 1, safe, safe + 1, 1n]) wholeCase(input, max);
}

const errorWords = ['error', 'not found', 'cannot find', 'no such file', 'denied', 'enoent', 'eacces', 'exception'];
for (const word of errorWords) stderrCase('before\nprefix ' + word.toUpperCase() + ' suffix\nlast plain');
const spaces = [9, 10, 11, 12, 13, 32, 0xa0, 0x1680, ...Array.from({length: 11}, (_, i) => 0x2000 + i),
  0x2028, 0x2029, 0x202f, 0x205f, 0x3000, 0xfeff].map(n => String.fromCodePoint(n));
for (const space of spaces) {
  stderrCase(space + 'Error' + space + '\n' + space + '^^' + space + '\nNode.js v9' + space);
  stderrCase('Error\nat' + space + 'foo:3:4\nFile "backup.py", line 9');
}
for (const ext of ['js','cjs','mjs','ts','cts','mts','py','sh','rb','ps1','JS','json','jsx','ps2']) {
  for (const ending of [':1', ':1:2', ':1:2:3', ':1:', ':x:2', ':١', ':1)', ':1\rX']) {
    stderrCase('Error\nx.' + ext + ending + '\nlast plain');
  }
}
for (const trace of [
  '', '\n\n', 'Node.js v20\n^^^\n \t', 'node.js v2', 'Node.js vX', 'Node.js v１', 'atx',
  'at x:0:0', 'at x :0:0', 'at :0:0', 'at ::0:0', 'at x:0:0))', 'at x\nplain',
  'at node:foo:1:2', 'at xnode:foo:1:2', 'at Node:foo:1:2', 'at x:1:2:3', 'at x\r:1:2',
  'at x:1:2\u2028', 'at \u2029x:1:2', 'at 😀:0:0', 'atx.js:1', 'at x:1:2\nordinary',
  'Error\nFile "", line 1', 'Error\nFile "x\rq", line 1', 'Error\nFile "x", line 1\u2029suffix',
  'Error\nFile "x", line bad "y", line 2', 'Error\nFile "x", line ２',
  'x.js:1\nx.js:1', 'File "x", line 1\nFile "x", line 1', 'node:x.js:1\nordinary',
  'xnode:x.js:1\nordinary', 'error\nx.js:1\nFile "foo", line 3\nFile "bar", line 4',
  'error\nx.js:1\nFile "foo", line 3\nat a:1:2\nat b:3:4',
  '\x85Error\x85\n\u180e\u200b',
]) stderrCase(trace);

for (const char of ['a', '한', '😀']) {
  for (const n of [198, 199, 200, 201, 202]) {
    const fill = width => char.repeat(Math.floor(width / char.length)) + 'a'.repeat(width % char.length);
    stderrCase('Error' + fill(n - 5));
    stderrCase('Error\nat ' + fill(n - 7) + ':1:2');
  }
}
stderrCase('Error' + 'a'.repeat(194) + '😀tail');
stderrCase('Error\nat 😀' + 'a'.repeat(194) + ':1:2');

const middle = Array.from({length: 2800}, (_, i) => [
  'plain ' + i, 'at node:core:1:2', '^^', 'Node.js v26', 'at malformed',
][i % 5]);
stderrCase(['Error first', 'at first:1:2', ...middle, 'EXCEPTION last', 'at last:3:4', 'plain end'].join('\n'));
stderrCase(['Error first', 'a.py:1', 'File "first", line 1', ...middle,
  'File "last", line 2', 'z.py:9', 'plain end'].join('\n'));
stderrCase(['a.py:1', ...middle, 'z.py:3', 'plain end'].join('\n'));

for (const raw of [undefined, ...invalid, [undefined, ...invalid], ['loose', {name: ''}], [{name: 'x', label: ''}],
  [{name: 'a\0b', label: 'x\0y'}, {name: 'a'}, {name: 'a\0b', label: 'later'}],
  [{name: 'x', label: null}, {name: 'y', label: 4}, {name: 'z', label: []}]]) needsCase(raw);
for (const count of [0, 1, limits.needsMax - 1, limits.needsMax, limits.needsMax + 1]) {
  const unique = Array.from({length: count}, (_, i) => ({name: 'field' + i}));
  needsCase(unique);
  needsCase([null, {name: 'x'.repeat(65)}, ...unique.flatMap(x => [x, {...x, label: 'later'}]), {name: 'tail'}]);
}
for (const nameMax of [0, 1, limits.needNameMax - 1, limits.needNameMax, limits.needNameMax + 1]) {
  for (const labelMax of [0, 1, limits.needLabelMax - 1, limits.needLabelMax, limits.needLabelMax + 1]) {
    for (const delta of [-1, 0, 1]) {
      const n = Math.max(0, nameMax + delta), l = Math.max(0, labelMax + delta);
      needsCase([{name: '한'.repeat(n), label: '한'.repeat(l)},
        {name: '😀'.repeat(Math.floor(n / 2)) + 'x'.repeat(n % 2), label: '😀'.repeat(Math.ceil(l / 2))},
        {name: 'z', label: 'a'.repeat(Math.max(0, labelMax - 1)) + '😀'}],
      limits.needsMax, nameMax, labelMax);
    }
  }
}
needsCase([{name: 'x'}], 0);

let state = Number(seed) >>> 0;
function random(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const tokens = ['error', 'x.js', 'at ', 'node:', 'File "', '", line ', '😀', '\u2028', '\r',
  '\n', ':', '12', 'x', ')', '^^', '\t', '\0', 'DENIED', ' ', 'Node.js v1', '.py'];
const alphabet = ['q', 'é', '한', '😀', 'a\0b', ' ', 'x'];
for (let i = 0; i < Number(randomCount); i++) {
  const noise = Array.from({length: random(30)}, () => tokens[random(tokens.length)]).join('');
  const traces = [noise, 'Error\nat ' + noise + ':1:2', 'Error\nFile "' + noise + '", line 1',
    'Error\n' + noise + '.py:1'];
  stderrCase(traces[random(traces.length)]);
  const name = () => alphabet[random(alphabet.length)].repeat(random(72));
  needsCase(Array.from({length: random(37)}, () =>
    ({name: name(), label: random(3) ? name() : null})));
}
writeFileSync(wirePath, rows.join('\n') + '\n');
console.log(Object.entries(counts).map(([key, n]) => key + '=' + n).join(' '), 'KD projections=' + kd, 'seed=' + seed);

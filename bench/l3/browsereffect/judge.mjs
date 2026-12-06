import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

const [source, wirePath, seed, randomCount] = process.argv.slice(2);
function excerpt(path, start, hashes) {
  const lines = readFileSync(join(source, path), 'utf8').split('\n');
  return hashes.map((hash, offset) => {
    const line = lines[start + offset - 1];
    assert.notEqual(line, undefined, path + ':' + (start + offset));
    assert.equal(createHash('sha256').update(line).digest('hex'), hash, path + ':' + (start + offset));
    return line;
  }).join('\n');
}

const calls = excerpt('src/backend/browser-tool-call.ts', 46, [
  'd25fbfa06c94d37bf0157538191dac71767425c2c4f6d1e5d966dbee3d8afd47',
  'ab8a32b04e8257f088a1ba32c0170fde318f74f561fe5f27b3a7731504459c05',
  'aa35f3435abd3ca5368ef83f74556f23440abe9ad5cfa191460cc74c08045053',
  '9abd100498e726bf4eaab3d5659a5e28b61bfa6a800d1940d30a0a2ba02929d0',
  'a89c8a0e7fb8ef0b7debbe576aae08ed7a6561f49e2c16c1829e43c1f11102cb',
  'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
  '9d645307072b97a867ab33daffc34e78382c29d4602b806dd278e194a48829c8',
  '966fd659a05047c780e9df261bbac0d989da81291eda42e3d3f6f14ea19a6596',
  '0398ee786696b31443c57d58b46dad2a5383f597a7a80ccdcd354d8da86a1798',
  'd050e5fa8b155bb4eccd25c2ab446b7c8217bd6d624ab7ae1c89e6bdb778dca9',
  'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
  'dde1e4ca435723135e0eae851458ba4bb2b7d1ec357219e824dac18753085ad6',
  '989ae372536b36715d16e52a7e1c04dc567c55edd283cf4a43aeb40741da10c6',
  'b254a2c63d52a469f28b9b08d294c08b559d15f54aa5f5050d3ab98286070c64',
  '6d75a5113036b7d73be8c3de6490a724db6769c0be0adb439bb24deb634cd2e7',
  '3b20c7485ab437c78e4846be031f816e1e1f04ce7c0bc78024c80a350eb28d20',
  'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
  '684623e58ea83d2583aae43531e04f53cfeb1abc0c47c2ee06089151278af5c0',
]);
const limits = excerpt('src/backend/browser-tools.ts', 27, [
  'ef36a0e4a22863167871acdd59ce588a0b5ce1671276bf3eae00b5e52458d8d5',
  '9e7ce674d5a57131a4c692a5d61a0992ce97a1d8727b920c38b88ba6a3e7ca12',
]);

const tabPattern = calls.match(/return (\/[^/\n]+\/)\.test\(action\.tabId\)/)[1];
const {effectResult, effectTarget, stepImageAllowed, tabIdOk} = new Function(
  stripTypeScriptTypes(limits.replace(/^export /gm, '') + '\n' + calls) +
  '\nreturn {effectResult, effectTarget, stepImageAllowed, tabIdOk: text => ' + tabPattern + '.test(text)};'
)();

const rows = [];
const counts = {tab_id_ok: 0, effect_target: 0, effect_result: 0, step_image_allowed: 0};
function row(group, tag, ...fields) {
  counts[group]++;
  rows.push([tag, ...fields].join(' '));
}

const hex = text => 'x' + Buffer.from(text).toString('hex');
const tabCase = text => row('tab_id_ok', 'I', hex(text), +tabIdOk(text));
function targetCase(hasTab, text) {
  const result = effectTarget(hasTab ? {tabId: text} : {});
  let code;
  if (!hasTab) {
    assert.equal(result, 'new-tab');
    code = 0;
  } else if (result === 'tab' && (text !== 'tab' || !tabIdOk(text))) {
    code = 1;
  } else {
    assert.equal(result, text);
    code = 2;
  }
  row('effect_target', 'T', +hasTab, hex(text), code);
}

const resultCodes = ['done', 'failed', 'unknown'];
function resultCase(kind, outcome, acted, input) {
  const code = resultCodes.indexOf(effectResult(input));
  assert.notEqual(code, -1);
  row('effect_result', 'R', kind, outcome, +Boolean(acted), code);
}
for (const [kind, value] of [undefined, 'ended', 'timeout'].entries()) {
  resultCase(kind, 0, false, value);
}
const outcomes = ['done', 'navigated', 'dialog', 'blocked', 'timeout', 'needs-origin',
  'refused', 'stale', 'user', 'cancelled', 'needs-approval'];
for (const [code, outcome] of outcomes.entries()) {
  for (const acted of [false, true, undefined]) {
    resultCase(3, code, acted, acted === undefined ? {outcome} : {outcome, acted});
  }
}

function stepCase(steps, dropped, images, pending, browserPresent = true) {
  const id = 'turn';
  const turn = {id};
  if (browserPresent) {
    turn.browser = {
      steps: Array.from({length: steps}, (_, i) => i < images ? {image: 'image'} : {}),
      stepsDropped: dropped,
    };
  }
  const browserStepPending = new Map(pending === undefined ? [] : [[id, pending]]);
  const allowed = stepImageAllowed({browserStepPending}, turn);
  row('step_image_allowed', 'S', steps, dropped ?? 0, images, pending ?? 0, +allowed);
}

for (const length of [0, 1, 63, 64, 65, 200]) tabCase('a'.repeat(length));
for (let i = 0; i < 128; i++) {
  const char = String.fromCharCode(i);
  for (const [left, right] of [['', 'aa'], ['a', 'a'], ['aa', '']]) tabCase(left + char + right);
}
for (const text of ['/', ':', '@', '[', '\x60', '{', '^', '.', ' ', '\n', '\0', 'abc\n',
  'é', '한', '😀', 'é'.repeat(32)]) tabCase(text);
targetCase(false, '');
targetCase(false, 'abc');
for (const text of ['abc_9-', 'tab', 'new-tab', 'a'.repeat(64), '', 'bad/id', 'abc\n',
  'a'.repeat(65), '한']) targetCase(true, text);

const splits = total => [...new Set([0, 1, Math.floor(total / 2), total - 1, total])]
  .filter(part => 0 <= part && part <= total);
for (const total of [0, 1, 198, 199, 200, 201]) {
  for (const steps of splits(total)) {
    for (const imageTotal of [0, 1, 58, 59, 60, 61]) {
      for (const images of splits(imageTotal).filter(images => images <= steps)) {
        stepCase(steps, total - steps, images, imageTotal - images);
      }
    }
  }
}
stepCase(0, undefined, 0, undefined, false);
stepCase(1, undefined, 1, undefined);

let state = Number(seed) >>> 0;
function random(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const valid = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-';
for (let i = 0; i < Number(randomCount); i++) {
  const alphabet = random(2) ? [...valid] : [...valid, ' ', '/', '\n', '\0', 'é', '😀'];
  tabCase(Array.from({length: random(81)}, () => alphabet[random(alphabet.length)]).join(''));
  const steps = random(220);
  stepCase(steps, random(60), random(Math.min(steps, 70) + 1), random(70));
}

writeFileSync(wirePath, rows.join('\n') + '\n');
console.log(Object.entries(counts).map(([group, n]) => group + '=' + n).join(' '), 'seed=' + seed);

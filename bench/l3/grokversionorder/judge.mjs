import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const revision = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const path = 'src/backend/grok-engine.ts';
const expectedHash = 'd6ed44cb72653b8009117bd63f04230972b21a9dff47da299300a3e315aa4ce6';
const [mode, directory, seedArg, countArg] = process.argv.slice(2);
const blob = mode === 'copy' ? readFileSync(join(directory, path))
  : execFileSync('git', ['-C', directory, 'cat-file', 'blob', `${revision}:${path}`]);
const digest = createHash('sha256').update(blob).digest('hex');
assert.equal(digest, expectedHash);
const lines = blob.toString('utf8').split('\n');
const source = [lines[23], ...lines.slice(59, 70), 'export { older, parseVersion };'].join('\n');
const js = stripTypeScriptTypes(source);
const { MINIMUM_VERSION: gate, older, parseVersion } =
  await import(`data:text/javascript;base64,${Buffer.from(js).toString('base64')}`);
assert.deepEqual(gate, [1, 0, 41]);

const huge = '9'.repeat(400);
const roundedMajor = parseVersion('grok 9007199254740993.0.40');
const hugeMajor = parseVersion(`grok ${huge}.0.40`);
const hugePatch = parseVersion(`grok 1.0.${huge}`);
assert.deepEqual(roundedMajor, [9007199254740992, 0, 40]);
assert.deepEqual(hugeMajor, [Infinity, 0, 40]);
assert.deepEqual(hugePatch, [1, 0, Infinity]);
const common = Array(4096).fill(7);
const fixed = [
  ['first', [0, 9, 999], gate, true],
  ['middle', [1, 1, 0], gate, false],
  ['last', [1, 0, 40], gate, true],
  ['equal', [1, 0, 41], gate, false],
  ['empty', [], [], false],
  ['empty-minimum', hugeMajor, [], false],
  ['zero-tail', [1], [1, 0, 0], false],
  ['missing-nonzero', [1], gate, true],
  ['empty-installed-zero', [], [0], false],
  ['ignored-suffix', [1, 0, 41, 999], gate, false],
  ['rounded-major', roundedMajor, gate, false],
  ['rounded-tie', roundedMajor, [9007199254740992, 0, 40], false],
  ['huge-major', hugeMajor, gate, false],
  ['huge-patch', hugePatch, gate, false],
  ['infinity-tie', hugeMajor, [Infinity, 0, 41], true],
  ['long-last', [...common, 0], [...common, 1], true],
  ['long-tie', [...common, 1, Infinity], [...common, 1], false],
];

const seed = Number(seedArg);
const count = Number(countArg);
let state = seed;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
const values = [0, 1, 2, 41, 100, 2 ** 53, 1e100, Number.MAX_VALUE, Infinity];
const component = () => values[next() % values.length];
function generated(i) {
  const length = i % 23 === 0 ? 256 + next() % 257 : next() % 32;
  const minimum = i % 4 === 0 ? gate : Array.from({ length }, component);
  const installed = minimum.slice();
  for (let j = next() % (minimum.length + 1); j < installed.length; j++) {
    installed[j] = component();
  }
  if (i % 5 === 0) installed.length = next() % (installed.length + 1);
  if (i % 7 === 0) installed.push(component());
  return [`seed-${i}`, installed, minimum];
}

const word = new DataView(new ArrayBuffer(8));
function encode(list) {
  return list.map(value => {
    word.setFloat64(0, value);
    return word.getBigUint64(0).toString(16);
  }).join(' ');
}
console.log(JSON.stringify({ revision, path, digest, seed, count, fixed: fixed.length }));
for (const [name, installed, minimum, witness] of [...fixed, ...Array.from({ length: count }, (_, i) => generated(i))]) {
  const value = older(installed, minimum);
  if (witness !== undefined) assert.equal(value, witness, name);
  console.log(`${name}\t${encode(installed)}|${encode(minimum)}\t${Number(value)}`);
}

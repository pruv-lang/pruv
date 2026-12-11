import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const revision = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const path = 'src/desktop/theme/files.ts';
const pin = 'd3d713c3e62e85eb6252f04658f5bea70fe74ddb3aed9d7bf59e08dbd21bd920';
const [mode, directory, seedArg, countArg] = process.argv.slice(2);
assert.ok(mode === 'git' || mode === 'copy');
const bytes = mode === 'git'
  ? execFileSync('git', ['-C', directory, 'cat-file', 'blob', `${revision}:${path}`])
  : readFileSync(join(directory, path));
assert.equal(createHash('sha256').update(bytes).digest('hex'), pin, path);
const source = bytes.toString('utf8');

let names;
let failure;
const readdir = async () => {
  if (failure) throw Object.assign(new Error(failure), { code: failure });
  return names;
};
const stat = async () => ({ isSymbolicLink: () => false, isFile: () => true, size: 1 });
const declarations = [
  ['export async function historyList(', 'export async function readBytesIfExists('],
  ['export async function fitHistory(', 'export async function removeUnused('],
].map(([start, stop]) => {
  const from = source.indexOf(start);
  const to = source.indexOf(stop, from);
  assert.ok(from >= 0 && to > from, start);
  return source.slice(from, to).replaceAll('export async function', 'async function');
}).join('\n');
const { historyList, fitHistory } = new Function('readdir', 'join', 'stat',
  stripTypeScriptTypes('const fileBytes = async path => (await stat(path)).size;\n' +
    declarations) + '\nreturn { historyList, fitHistory };')(readdir, join, stat);

names = ['2.json', '010.json', '10.json', '0.json', '999999999.json',
  '.json', '7.JSON', '1000000000.json', '0000000000.json', '-1.json', 'foo.json'];
const adapter = await historyList('synthetic');
assert.deepEqual(adapter, [999999999, 10, 10, 2, 0]);
failure = 'ENOENT';
assert.deepEqual(await historyList('synthetic'), []);
failure = 'EACCES';
assert.equal(await historyList('synthetic'), null);
failure = undefined;

const visited = [];
const fit = await fitHistory({
  historyDir: 'synthetic', imagesDir: 'synthetic-images', keep: 4, limit: 10,
  now: new Set(), prev: new Set(),
  refsOf: async number => { visited.push(number); return new Set(); },
});
assert.deepEqual(visited, [999999999, 10, 10]);
assert.deepEqual(fit, { drop: [2, 0], fits: true });
const sort = source.match(/\.sort\((\(a, b\) => b - a)\)/)?.[1];
assert.ok(sort);
const compare = new Function(`return ${sort}`)();

const seed = Number(seedArg);
const count = Number(countArg);
assert.ok(Number.isInteger(seed) && seed >= 1 && seed <= 0xffffffff);
assert.ok(Number.isSafeInteger(count) && count >= 0);
let state = seed;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}

const fixed = [
  ['empty', []], ['singleton', [0]], ['lexical-witness', [2, 10]],
  ['duplicate-witness', [10, 10, 2]], ['sorted-ascending', [0, 1, 2, 3]],
  ['sorted-descending', [3, 2, 1, 0]], ['equal-heavy', [7, 1, 7, 7, 7, 1]],
  ['shuffled-endpoints', [99, 999999999, 0, 1, 98]], ['adapter-input', [2, 10, 10, 0, 999999999]],
  ['short-equal', [9, 9]], ['long-shuffled', Array.from({ length: 4096 }, () => next() % 1000000000)],
];
process.stdout.write(JSON.stringify({ revision, path, pin, seed, count, fixed: fixed.length }) + '\n');
function row(label, input) {
  const result = [...input].sort(compare);
  process.stdout.write(JSON.stringify([label, input, result]) + '\n');
}
for (const [label, input] of fixed) row(label, input);
for (let i = 0; i < count; i++) {
  const shape = next() % 8;
  const length = shape === 0 ? 257 + next() % 512 : next() % 97;
  const input = Array.from({ length }, (_, at) => {
    if (shape === 1) return at;
    if (shape === 2) return length - at;
    return next() % (shape === 3 ? 4 : 1000000000);
  });
  row(`seed-${i}`, input);
}

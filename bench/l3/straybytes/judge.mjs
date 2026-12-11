import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const path = 'src/desktop/theme/store.ts';
const pin = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const sha256 = 'f594759e0d341f66b06bd4fd101872acb840b01b3e3572f3fb2b2ee55ad1af65';
const [seed, count, copy] = process.argv.slice(2);
const blob = copy ? readFileSync(join(copy, path)) : execFileSync(
  'git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'), 'show', `${pin}:${path}`],
);
assert.equal(createHash('sha256').update(blob).digest('hex'), sha256);

const line = blob.toString('utf8').split('\n')[223].trim();
const reduced = line.match(/(\.reduce\(.*\))\s*;$/)?.[1];
assert.ok(reduced);
const sum = new Function('sizes', `return sizes${reduced};`);
const load = new Function('names', 'isThemeId', 'pathBytes', 'join', 'root', `
  let strays = null;
  return async () => {
    ${line}
    return strays;
  };
`);

const max = Number.MAX_SAFE_INTEGER;
const cases = [
  ['empty', []],
  ['zero-singleton', [0]],
  ['nonzero-singleton', [7]],
  ['all-zero', [0, 0, 0, 0]],
  ['repeated', [8, 8, 8]],
  ['last-only', [0, 0, 9]],
  ['above-u32', [2 ** 32 + 5, 9]],
  ['cross-u32', [2 ** 31, 2 ** 31]],
  ['safe-max-singleton', [max]],
  ['safe-max-split', [2 ** 52, 2 ** 52 - 1, 0]],
  ['long-sparse', Array.from({ length: 8192 }, (_, i) => i % 1024 === 0 ? 2 ** 32 + i : 0)],
  ['long-dense', Array.from({ length: 8192 }, (_, i) => 2 ** 32 + i)],
];

for (const [name, entries, values] of [
  ['cache-nonzero', ['theme-id', 'state.json', '.trash'], [12, 21]],
  ['cache-zero', ['theme-id', 'state.json'], [0]],
  ['cache-empty', ['theme-id'], []],
]) {
  const paths = entries.filter(entry => entry !== 'theme-id');
  const seen = [];
  const read = load(entries, entry => entry === 'theme-id', async (path) => {
    seen.push(path);
    assert.ok(paths.includes(path), path);
    return values[paths.indexOf(path)];
  }, (_root, entry) => entry, 'synthetic');
  const first = await read();
  assert.equal(first, sum(values), name);
  assert.deepEqual(seen, paths, name);
  assert.equal(await read(), first, name);
  assert.deepEqual(seen, paths, name);
  cases.push([name, values, first]);
}

let state = Number(seed) >>> 0;
function next() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state ^ (state >>> 16)) >>> 0;
}
for (let index = 0; index < Number(count); index++) {
  const sizes = [];
  const length = next() % (index % 29 === 0 ? 1024 : 33);
  let remaining = max;
  for (let pos = 0; pos < length; pos++) {
    const wide = (next() % 2 ** 21) * 2 ** 32 + next();
    const candidate = index % 4 === 0 ? wide : index % 4 === 1 ? wide % 8192 :
      index % 4 === 2 && pos % 9 !== 0 ? 0 : wide % (2 ** 34);
    const size = index % 17 === 0 && pos === length - 1 ? remaining : Math.min(candidate, remaining);
    sizes.push(size);
    remaining -= size;
  }
  cases.push([`seeded-${index}`, sizes, max - remaining]);
}

console.log(JSON.stringify(cases.map(([name, sizes, exact]) => {
  const expected = sum(sizes);
  assert.ok(Number.isSafeInteger(expected) && expected >= 0, name);
  if (exact !== undefined) assert.equal(expected, exact, name);
  return { name, input: sizes.join(' '), expected: [expected] };
})));

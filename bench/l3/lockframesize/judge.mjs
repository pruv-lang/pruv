import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const path = 'src/desktop/mac-lock-screen.ts';
const pin = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const sha256 = '716c88dec547dea4685daafc7d1f1aa38309556792648aea5584537574bac63b';
const [seed, count, copy] = process.argv.slice(2);
const blob = copy ? readFileSync(join(copy, path)) : execFileSync(
  'git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'), 'show', `${pin}:${path}`],
);
assert.equal(createHash('sha256').update(blob).digest('hex'), sha256);
const lines = blob.toString('utf8').split('\n');
const code = lines.slice(63, 66).join('\n');
assert.match(code, /const sw = /);
assert.match(code, /this\.size = /);
assert.match(lines[130], /thumbnailSize: \{ width: this\.size\.width, height: this\.size\.height \}/);
const start = new Function('display', 'max', `${code}\nreturn this.size;`);

const intMax = 2147483647;
const cases = [
  ['zero', 0, 0, 0, 0], ['one', 1, 1, 1, 1], ['empty-display', 0, 0, 100, 100],
  ['subminimum-cap', 50, 40, 1, 0], ['even-fit', 1920, 1080, 1920, 1080],
  ['odd-fit', 1921, 1081, 1921, 1081], ['no-upscale', 14, 10, 100, 80],
  ['width-only', 1920, 1080, 960, 1080], ['height-only', 1920, 1080, 1920, 540],
  ['shared-tie', 1920, 1080, 640, 360], ['round-down', 9, 9, 7, 7],
  ['even-boundary-below', 44, 44, 29, 44], ['rounded-below-even', 44, 44, 30, 44],
  ['even-boundary-above', 44, 44, 31, 44], ['even-boundary-exact', 44, 44, 32, 44],
  ['height-rounded-below-even', 44, 44, 44, 30], ['secondary-axis-near-even', 13, 20, 14, 12],
  ['wide', intMax, 1, intMax, 1], ['tall', 1, intMax, 1, intMax],
  ['limit', intMax, intMax, intMax, intMax], ['limit-to-small', intMax, intMax, 3, 4],
  ['thin-height-cap', intMax, 2, intMax, 1], ['thin-width-cap', 2, intMax, 1, intMax],
];

let state = Number(seed) >>> 0;
function pick(limit) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return ((state ^ (state >>> 16)) >>> 0) % limit;
}
for (let index = 0; index < Number(count); index++) {
  const size = index % 3 === 0 ? intMax + 1 : index % 3 === 1 ? 8193 : 65;
  const width = pick(size);
  const height = pick(size);
  const capWidth = index % 4 === 0 ? Math.max(0, width + pick(5) - 2) : pick(size);
  const capHeight = index % 4 === 1 ? Math.max(0, height + pick(5) - 2) : pick(size);
  cases.push([`seeded-${index}`, width, height, Math.min(intMax, capWidth), Math.min(intMax, capHeight)]);
}

console.log(JSON.stringify(cases.map(([name, width, height, capWidth, capHeight]) => {
  const result = start.call({}, { size: { width, height } }, { width: capWidth, height: capHeight });
  for (const [value, source, limit] of [[result.width, width, capWidth], [result.height, height, capHeight]]) {
    assert.ok(Number.isInteger(value) && value >= 2 && value % 2 === 0, name);
    assert.ok(value <= Math.max(source, 2) && value <= Math.max(limit, 2), name);
  }
  return {
    name, input: [width, height, capWidth, capHeight].join(' '),
    expected: [result.width, result.height],
  };
})));

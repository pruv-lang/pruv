import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const revision = 'bdec96293d22c7dbe69f647d5186e995d2643cc8';
const sourcePath = 'src/desktop/svg-raster.ts';
const expectedSha = '2694babfa1d0774062e4532a481d122efc39d23e4fc2512d51520f6a977bb8f5';
const [mode, root, seed, generated] = process.argv.slice(2);
assert.ok(mode === 'git' || mode === 'copy', 'expected Git or copy source');
const blob = mode === 'git'
  ? execFileSync('git', ['-C', root, 'show', `${revision}:${sourcePath}`])
  : readFileSync(join(root, sourcePath));
const sha256 = createHash('sha256').update(blob).digest('hex');
assert.equal(sha256, expectedSha, `${mode} source SHA-256`);
const declaration = blob.toString('utf8').split(/\r?\n/).slice(41, 49).join('\n');
assert.ok(declaration.startsWith('function painted(bitmap: Buffer): boolean {'));
const js = declaration.replace('bitmap: Buffer): boolean', 'bitmap)');
const painted = new Function(`${js}\nreturn painted;`)();

const cases = [];
function judge(name, bitmap, expected) {
  const actual = painted(bitmap);
  if (expected !== undefined) assert.equal(actual, expected, name);
  cases.push([name, bitmap.toString('hex'), Number(actual)]);
}

function uniform(pixel, count, tail = []) {
  const result = Buffer.alloc(count * 4 + tail.length);
  for (let at = 0; at < count * 4; at += 4) result.set(pixel, at);
  result.set(tail, count * 4);
  return result;
}

function changed(bitmap, pixel, channel, mask = 1) {
  bitmap[pixel * 4 + channel] ^= mask;
  return bitmap;
}

const white = [255, 255, 255, 255];
const transparentColor = [17, 5, 233, 0];
const black = [0, 0, 0, 255];
const semitransparentWhite = [255, 255, 255, 128];
for (let length = 0; length <= 11; length++) {
  judge(`length-${length}`, uniform(black, 3).subarray(0, length), length >= 8);
}
judge('second-pixel-differs', changed(uniform(white, 4), 1, 0), true);
for (const [channel, label] of ['r', 'g', 'b', 'alpha'].entries()) {
  judge(`last-complete-${label}-only`, changed(uniform(white, 7, [20, 30, 40]), 6, channel), true);
}
judge('all-white', uniform(white, 17), false);
judge('transparent-uniform-color', uniform(transparentColor, 17), false);
judge('opaque-black', uniform(black, 17), true);
judge('semitransparent-white', uniform(semitransparentWhite, 17), true);
judge('nonmatching-tail', uniform(white, 3, [254, 13, 20]), false);
judge('hidden-rgb-changes', changed(uniform(transparentColor, 3), 2, 1), true);
judge('second-alpha-only', changed(uniform(white, 2), 1, 3), true);
const fixed = cases.length;

// Seeded xorshift32. Include raw byte noise and controlled uniform, single-channel, and tail variants.
let state = Number(seed) >>> 0;
assert.notEqual(state, 0, 'xorshift32 needs a nonzero seed');
function next(bound) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % bound;
}
const byte = () => next(256);
const pixel = () => [byte(), byte(), byte(), byte()];
for (let i = 0; i < Number(generated); i++) {
  const count = next(257);
  const tail = Array.from({ length: next(4) }, byte);
  const base = [white, transparentColor, black, semitransparentWhite, pixel()][next(5)];
  let bitmap = uniform(base, count, tail);
  switch (next(6)) {
    case 0:
      for (let at = 0; at < bitmap.length; at++) bitmap[at] = byte();
      break;
    case 1:
      if (count >= 2) changed(bitmap, 1, next(4), 1 + next(255));
      break;
    case 2:
      if (count >= 2) changed(bitmap, count - 1, next(4), 1 + next(255));
      break;
    case 3:
      if (count >= 2) changed(bitmap, 1 + next(count - 1), next(4), 1 + next(255));
      break;
  }
  judge(`seeded-${i}`, bitmap);
}

console.log(JSON.stringify({ revision, sourcePath, sha256, fixed, generated: cases.length - fixed, cases }));

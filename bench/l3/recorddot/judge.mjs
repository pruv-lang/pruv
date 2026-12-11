import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, statSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const pin = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const source = 'src/desktop/board-recording.ts';
const digest = '4a55d88f13ec31c06674120bf28896270e9fce26299fb54c71229bbecd33ad84';
const [mode, location, ...lanes] = process.argv.slice(2);
assert(['git', 'copy'].includes(mode));
const blob = mode === 'copy'
  ? readFileSync(statSync(location).isDirectory() ? join(location, source) : location)
  : execFileSync('git', ['-C', location || join(homedir(), 'Projects/lair'), 'show', `${pin}:${source}`]);
assert.equal(createHash('sha256').update(blob).digest('hex'), digest);
const lines = blob.toString('utf8').split('\n');
const body = lines.slice(100, 115).join('\n');
const tray = lines.map(line => line.match(/new Tray\(recordDotImage\(\)\)/)).find(Boolean);
assert(tray, 'tray consumer');

function build(declaration) {
  const nativeImage = {
    createFromBitmap: (bytes, options) => ({bytes, options}),
  };
  class Tray {
    constructor(image) { this.image = image; }
  }
  const js = stripTypeScriptTypes(declaration);
  return new Function('nativeImage', 'Tray', js + '\nreturn () => (' + tray[0] + ').image;')(nativeImage, Tray);
}

const expected = Buffer.alloc(4096);
let covered = 0;
for (let pixel = 0; pixel < 1024; pixel++) {
  const x = (pixel % 32) * 2 - 31;
  const y = Math.floor(pixel / 32) * 2 - 31;
  if (x * x + y * y <= 26 * 26) {
    expected.set([48, 59, 255, 255], pixel * 4);
    covered++;
  }
}
const rasterize = build(body);
const options = {width: 32, height: 32, scaleFactor: 2};
const first = rasterize();
assert.deepEqual(first.options, options);
assert.deepEqual(first.bytes, expected);

const seed = 0x32a1d07;
let state = seed;
const offsets = [];
const observed = Buffer.alloc(20_000);
let rerenders = 0;
let image = first;
for (let i = 0; i < observed.length; i++) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  const offset = state >>> 20;
  offsets.push(offset);
  if (i % 257 === 0) {
    image.bytes[offset] ^= 255;
    const fresh = rasterize();
    assert.deepEqual(fresh.options, options);
    assert.deepEqual(fresh.bytes, expected);
    assert.notEqual(image.bytes[offset], fresh.bytes[offset]);
    image = fresh;
    rerenders++;
  }
  observed[i] = image.bytes[offset];
  assert.equal(observed[i], expected[offset]);
}

const mutants = [
  ['red-blue swap', 'buffer[at] = 0x30', 'buffer[at] = 0xff', 'buffer[at + 2] = 0xff', 'buffer[at + 2] = 0x30'],
  ['integer centers', 'x + 0.5', 'x', 'y + 0.5', 'y'],
  ['radius plus one', 'size / 2 - 3', 'size / 2 - 2'],
];
for (const [name, ...edits] of mutants) {
  let mutant = body;
  for (let i = 0; i < edits.length; i += 2) {
    assert.equal(mutant.split(edits[i]).length, 2, name);
    mutant = mutant.replace(edits[i], edits[i + 1]);
  }
  const actual = build(mutant)();
  const witness = actual.bytes.findIndex((value, i) => value !== expected[i]);
  assert(witness >= 0, `surviving mutant: ${name}`);
  console.log(`mutant ${name}: byte ${witness}, ${actual.bytes[witness]} != ${expected[witness]}`);
}
const input = offsets.join('\n') + '\n';
for (const lane of lanes) {
  const actual = execFileSync(lane, {input});
  assert.deepEqual(actual.subarray(0, 4096), expected, lane);
  assert.deepEqual(actual.subarray(4096), observed, lane);
  console.log(`${lane}: 4096 exhaustive bytes, ${observed.length} observations, ${rerenders} fresh allocations`);
}
console.log(`${mode} SHA-256 ${digest}; 1024 pixels (${covered} covered); seed 0x${seed.toString(16)}; 20000 observations over one image, ${rerenders} ownership checks; 3/3 mutants`);

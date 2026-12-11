import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const source = readFileSync(0, 'utf8');
const seed = 0xa65b4a7d;
const seededCount = 20_000;
const fixed = [
  ['zero-height', 3, 0, [], false, ''],
  ['first-alpha-0', 3, 1, [[0, 0, 0]], true, '0,0,3,1'],
  ['first-alpha-254', 3, 1, [[0, 0, 254]], true, '0,0,3,1'],
  ['first-and-last-opaque-dark-rgb', 3, 1, [[0, 0, 255], [0, 2, 255]], false, '0,0,3,1'],
  ['last-alpha-0', 3, 255, [[254, 2, 0]], true, '0,0,3,255'],
  ['last-alpha-254', 3, 256, [[255, 2, 254]], true, '0,0,3,256'],
  ['opaque-256', 3, 256, [], false, '0,0,3,256'],
  ['stop-at-row-255', 3, 257, [[255, 2, 254], [256, 0, 0]], true, '0,0,3,256'],
  ['read-row-256', 3, 257, [[255, 2, 255], [256, 0, 0]], true, '0,0,3,256;0,256,3,1'],
  ['opaque-257', 3, 257, [], false, '0,0,3,256;0,256,3,1'],
  ['opaque-511', 1, 511, [], false, '0,0,1,256;0,256,1,255'],
  ['last-alpha-255', 1, 512, [[511, 0, 255]], false, '0,0,1,256;0,256,1,256'],
  ['last-row-third-band', 7, 513, [[512, 6, 254]], true, '0,0,7,256;0,256,7,256;0,512,7,1'],
  ['long-opaque', 2, 1025, [], false, '0,0,2,256;0,256,2,256;0,512,2,256;0,768,2,256;0,1024,2,1'],
];

function evaluate(text) {
  return new Function(`${stripTypeScriptTypes(text)}\nreturn hasTransparency;`)();
}

class ReadbackViolation extends Error {}

function measureReadback(hasTransparency, width, height, patches) {
  let sealed = false;
  const requests = [];
  const context = {
    getImageData(left, top, columns, rows) {
      requests.push([left, top, columns, rows]);
      if (sealed) throw new ReadbackViolation('read after the first transparent band');
      if (left !== 0 || columns !== width || rows <= 0 || top < 0 || top + rows > height) {
        throw new ReadbackViolation('rectangle outside the fixture canvas');
      }
      const data = new Uint8ClampedArray(rows * columns * 4);
      for (let at = 0; at < data.length; at += 4) {
        data[at] = 7;
        data[at + 1] = 13;
        data[at + 2] = 23;
        data[at + 3] = 255;
      }
      for (const [row, column, alpha] of patches) {
        if (row >= top && row < top + rows) {
          data[((row - top) * columns + column) * 4 + 3] = alpha;
          if (alpha < 255) sealed = true;
        }
      }
      return { data };
    },
  };
  const transparent = hasTransparency(context, width, height);
  return [transparent, requests.join(';')];
}

function emit(label, width, height, patches, result) {
  console.log([label, width, height, patches.join(';'), ...result].join('\t'));
}

const hasTransparency = evaluate(source);
for (const [name, width, height, patches, transparent, requests] of fixed) {
  const result = measureReadback(hasTransparency, width, height, patches);
  assert.deepEqual(result, [transparent, requests], name);
  emit(`fixed/${name}`, width, height, patches, result);
}

const mutations = [
  ['final-band-length', [['Math.min(ALPHA_BAND_ROWS, height - top)', 'ALPHA_BAND_ROWS']]],
  ['band-step', [['top += ALPHA_BAND_ROWS', 'top += ALPHA_BAND_ROWS - 1']]],
  ['early-stop', [
    ['  for (let top', '  let hit = false;\n  for (let top'],
    ['if (data[at] < 255) return true;', 'if (data[at] < 255) { hit = true; break; }'],
    ['  return false;', '  return hit;'],
  ]],
  ['channel-index', [['let at = 3;', 'let at = 2;']]],
];

for (const [mutation, replacements] of mutations) {
  let changed = source;
  for (const [before, after] of replacements) {
    assert.equal(changed.split(before).length, 2, `${mutation} source anchor`);
    changed = changed.replace(before, after);
  }
  const scan = evaluate(changed);
  const kills = [];
  for (const [name, width, height, patches, transparent, requests] of fixed) {
    try {
      const [value, trace] = measureReadback(scan, width, height, patches);
      if (value !== transparent || trace !== requests) kills.push([name, 'result differs']);
    } catch (error) {
      if (!(error instanceof ReadbackViolation)) throw error;
      kills.push([name, error.message]);
    }
  }
  assert.ok(kills.length, `${mutation} survived`);
  if (mutation === 'early-stop') {
    assert.deepEqual(kills[0], ['stop-at-row-255', 'read after the first transparent band']);
  }
  console.error(`JS mutant ${mutation}: killed by ${kills[0].join(' / ')}`);
}

let state = seed;
function random(limit) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % limit;
}

const boundaryHeights = [1, 255, 256, 257, 511, 512, 513, 1025];
for (let index = 0; index < seededCount; index++) {
  const width = 1 + random(8);
  const height = index % 2 ? boundaryHeights[random(boundaryHeights.length)] : 1 + random(1025);
  const patches = [];
  if (index % 4 !== 0) {
    const boundaryRows = [0, 255, 256, 511, 512, height - 1].filter(row => row < height);
    const row = index % 3 ? random(height) : boundaryRows[random(boundaryRows.length)];
    const column = random(width);
    patches.push([row, column, [0, 254, 255, random(256)][random(4)]]);
    // Add an independent later hit on some cases, without patching a pixel twice.
    if (index % 5 === 0 && row + 1 < height) {
      patches.push([row + 1 + random(height - row - 1), random(width), random(255)]);
    }
  }
  emit(`seeded/${index}`, width, height, patches, measureReadback(hasTransparency, width, height, patches));
}
console.error(`seed=0x${seed.toString(16)} fixed=${fixed.length} seeded=${seededCount}`);

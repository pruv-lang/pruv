import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [placement, caller] = readFileSync(process.argv[2], 'utf8').split('\n// --- pinned caller ---\n');
const encode = new DataView(new ArrayBuffer(8));
function bits(value) {
  encode.setFloat64(0, value);
  return encode.getBigUint64(0).toString(16).padStart(16, '0');
}

function bind(cut, rounding) {
  return new Function(`
    const window = {};
    ${stripTypeScriptTypes(cut, { mode: 'strip' })}
    return ([vw, vh, left, top, right, bottom, width, height]) => {
      window.innerWidth = vw;
      window.innerHeight = vh;
      const rect = { left, top, right, bottom };
      const bubble = { style: {} };
      ${rounding}
      return [spot.left, spot.top, bubble.style.left, bubble.style.top];
    };
  `)();
}

const fixed = [
  ['below-and-above-fit', [100, 100, 40, 40, 60, 60, 20, 20], [40, 70, '40px', '70px']],
  ['above', [100, 100, 40, 70, 60, 90, 20, 20], [40, 40, '40px', '40px']],
  ['right', [100, 100, 5, 10, 15, 90, 55, 50], [25, 10, '25px', '10px']],
  ['left', [100, 100, 80, 10, 90, 90, 55, 50], [15, 10, '15px', '10px']],
  ['oversized', [100, 100, 40, 40, 60, 60, 120, 120], [6, 6, '6px', '6px']],
  ['below-at-margin', [100, 100, 40, 40, 60, 64, 20, 20], [40, 74, '40px', '74px']],
  ['below-past-margin', [100, 100, 40, 40, 60, 64 + 2 ** -45, 20, 20], [40, 10, '40px', '10px']],
  ['above-at-margin', [100, 100, 40, 36, 60, 99, 20, 20], [40, 6, '40px', '6px']],
  ['right-at-margin', [100, 100, 5, 15, 29, 99, 55, 50], [39, 15, '39px', '15px']],
  ['left-at-margin', [100, 100, 71, 15, 99, 99, 55, 50], [6, 15, '6px', '15px']],
  ['no-fit-fallback', [100, 100, 40, 40, 60, 60, 65, 75], [29, 19, '29px', '19px']],
  ['offscreen-left-top', [100, 100, -82, -30, -60, -20, 25, 25], [6, 6, '6px', '6px']],
  ['offscreen-right-bottom', [100, 100, 120, 140, 130, 160, 25, 25], [69, 69, '69px', '69px']],
  ['fractional-css-ties', [100, 100, 24.5, 25, 57.25, 32.5, 20.25, 18], [24.5, 42.5, '25px', '43px']],
  ['fractional-neighbors', [100, 100, 24.5 - 2 ** -47, 25, 57.25, 32.5 + 2 ** -46, 20.25, 18],
    [24.5 - 2 ** -47, 42.5 + 2 ** -46, '24px', '43px']],
  ['zero-size', [0, 0, 0, 0, 0, 0, 0, 0], [6, 6, '6px', '6px']],
];

const oracle = bind(placement, caller);
for (const [label, input, expected] of fixed) assert.deepEqual(oracle(input), expected, label);

const mutants = [
  ['swapped-side-order', 'placement', /(    \{ left: clampX\(rect.left\), top: rect.bottom[^\n]+\n)(    \{ left: clampX\(rect.left\), top: rect.top[^\n]+\n)/, '$2$1'],
  ['strict-fit', 'placement', / <= h| >= PAD| <= w/g, (match) => match.replace('=', '')],
  ['last-candidate-fallback', 'placement', /spots\[0\]/, 'spots[3]'],
  ['reversed-clamp-nesting', 'placement', /Math\.max\(PAD, Math\.min\(([xy]), ([wh] - (?:width|height) - PAD)\)\)/g, 'Math.min($2, Math.max(PAD, $1))'],
  ['floor-css-pixels', 'caller', /Math\.round/g, 'Math.floor'],
];
for (const [name, scope, pattern, replacement] of mutants) {
  const original = scope === 'placement' ? placement : caller;
  const changed = original.replace(pattern, replacement);
  assert.notEqual(changed, original);
  const mutant = scope === 'placement' ? bind(changed, caller) : bind(placement, changed);
  const witness = fixed.find(([, input, expected]) => JSON.stringify(mutant(input)) !== JSON.stringify(expected));
  assert.ok(witness, `JS mutant survived: ${name}`);
  console.error(`JS mutant ${name}: killed by ${witness[0]}`);
}

const seed = 0xaf7fc775;
let random = seed;
function roll(limit) {
  random ^= random << 13;
  random ^= random >>> 17;
  random ^= random << 5;
  return (random >>> 0) % limit;
}
const rows = [];
function row(label, input) {
  const [left, top, cssLeft, cssTop] = oracle(input);
  rows.push(`${label}\tspot ${input.map(bits).join(' ')}\t${bits(left)} ${bits(top)} ${cssLeft} ${cssTop}`);
}
for (const [label, input] of fixed) row(label, input);
for (let i = 0; i < 20000; i++) {
  const width = roll(25601) / 16;
  const height = roll(19201) / 16;
  const left = (roll(33601) - 8000) / 16;
  const top = (roll(25601) - 6400) / 16;
  const right = left + roll(14401) / 16;
  const bottom = top + roll(12001) / 16;
  const bubbleWidth = roll(20801) / 16;
  const bubbleHeight = roll(16001) / 16;
  row('seeded', [width, height, left, top, right, bottom, bubbleWidth, bubbleHeight]);
}
console.error(`seed=0x${seed.toString(16)} fixed=${fixed.length} seeded=20000`);
process.stdout.write(rows.join('\n') + '\n');

import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

const pin = 'fc7754176';
const path = 'src/renderer/conversation-color-fix.ts';
const sha256 = 'e01741f8418601eef22a60eea30649ce2dfaa1e89d985ef011f012b187d5ce5c';
const [lairCopy, seed, count] = process.argv.slice(2);
const blob = lairCopy
  ? readFileSync(join(lairCopy, path))
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'), 'show', `${pin}:${path}`]);
const actual = createHash('sha256').update(blob).digest('hex');
if (actual !== sha256) throw new Error(`${path}: expected SHA-256 ${sha256}, got ${actual}`);

const lines = blob.toString('utf8').split('\n');
const cut = (lo, hi) => lines.slice(lo - 1, hi).join('\n');
const source = stripTypeScriptTypes([
  cut(10, 10), cut(16, 23), cut(29, 32), cut(39, 51), cut(95, 103),
].join('\n'));
const expose = text => runInNewContext(
  `${text}\n({ weakest, toRgb, toLinear, luminance, ratio, mix, threshold: MIN_RATIO })`);
const oracle = expose(source);
if (oracle.threshold !== 4.6) throw new Error('Unexpected threshold');

const cases = [];
function add(label, operation, args, expected) {
  cases.push({ label, input: [operation, ...args].join(' '), expected });
}
function color(label, hex, dark) {
  const score = oracle.weakest(hex, dark);
  add(label, 'score', [hex, +dark], [score, +(score >= oracle.threshold)]);
}
function rgbHex(value) {
  return '#' + value.toString(16).padStart(6, '0');
}

const colors = [
  '#000000', '#ffffff', '#ff0000', '#00ff00', '#0000ff', '#0a0a0a', '#0b0b0b',
  '#777777', '#64a3ec', '#aa7c13', '#0d1117', '#161b22', '#21262d', '#f2f2f0', '#e7e7e3',
];
for (const [hex, dark, expected] of [
  ['#777777', true, 3.0746217212423574], ['#777777', false, 3.3348616716684933],
  ['#ffffff', true, 9.117549867317246], ['#ffffff', false, 1.10026213643826],
]) {
  const score = oracle.weakest(hex, dark);
  if (Math.abs(score - expected) > 1e-12) throw new Error(`Pinned score changed for ${hex}, dark=${dark}`);
}
for (const hex of colors) {
  for (const dark of [false, true]) color(`fixed-${hex}-${+dark}`, hex, dark);
  for (let channel = 0; channel < 3; channel++) {
    add(`rgb-${hex}-${channel}`, 'rgb', [hex, channel], [oracle.toRgb(hex)[channel]]);
  }
}
for (const channel of [0, 10, 255 * 0.04045 - 0.001, 255 * 0.04045, 255 * 0.04045 + 0.001, 11, 255]) {
  add(`linear-${channel}`, 'linear', [channel], [oracle.toLinear(channel)]);
}
for (const rgb of [[255, 0, 0], [0, 255, 0], [0, 0, 255], [10.3, 10.32, 76.6], [255, 255, 255]]) {
  add(`luminance-${rgb.join('-')}`, 'luminance', rgb, [oracle.luminance(rgb)]);
}
for (const [a, b] of [['#77aa31', '#1a2b3c'], ['#1a2b3c', '#77aa31'], ['#aaaaaa', '#aaaaaa']]) {
  add(`ratio-${a}-${b}`, 'ratio', [a, b], [oracle.ratio(oracle.toRgb(a), oracle.toRgb(b))]);
}
for (const [front, amount, base] of [['#64a3ec', 0.2, '#161b22'], ['#aa7c13', 0.16, '#f2f2f0']]) {
  const mixed = oracle.mix(oracle.toRgb(front), amount, oracle.toRgb(base));
  for (let channel = 0; channel < 3; channel++) {
    add(`mix-${front}-${channel}`, 'mix', [front, amount, base, channel], [mixed[channel]]);
  }
}

// Scan complete blue ramps for a deterministic grid of red and green channels.
// Keep the nearest scores on both sides, plus the immediate RGB neighbors.
const thresholdWitnesses = [];
for (const dark of [false, true]) {
  let below = { score: -Infinity }, above = { score: Infinity };
  for (let red = 0; red <= 255; red += 17) {
    for (let green = 0; green <= 255; green += 17) {
      for (let blue = 0; blue <= 255; blue++) {
        const value = (red << 16) | (green << 8) | blue;
        const score = oracle.weakest(rgbHex(value), dark);
        if (score < oracle.threshold && score > below.score) below = { value, score };
        if (score >= oracle.threshold && score < above.score) above = { value, score };
      }
    }
  }
  for (const [side, witness] of [['below', below], ['above', above]]) {
    if (!Number.isFinite(witness.score)) throw new Error(`No threshold witness: ${side}`);
    thresholdWitnesses.push([dark, side, rgbHex(witness.value), witness.score]);
    for (const delta of [-1, 0, 1]) {
      const blue = (witness.value & 255) + delta;
      if (blue >= 0 && blue <= 255) {
        color(`threshold-${+dark}-${side}-${delta}`, rgbHex(witness.value + delta), dark);
      }
    }
  }
}

const fixed = cases.length;
let state = Number(seed) >>> 0;
for (let index = 0; index < Number(count); index++) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  color(`seed-${index}`, rgbHex(state >>> 8), !!(state & 1));
}

function replaceOnce(text, old, replacement) {
  if (text.split(old).length !== 2) throw new Error(`Mutation anchor drift: ${old}`);
  return text.replace(old, replacement);
}
const swappedWeights = replaceOnce(source, '0.2126 * toLinear(rgb[0]) + 0.7152 * toLinear(rgb[1])',
  '0.7152 * toLinear(rgb[0]) + 0.2126 * toLinear(rgb[1])');
const linearMix = replaceOnce(source, 'front[at] * amount + base[at] * (1 - amount)',
  'fromLinear(toLinear(front[at]) * amount + toLinear(base[at]) * (1 - amount))') + '\n' + stripTypeScriptTypes(cut(34, 37));
const noRaised = replaceOnce(source, 'ratio(color, toRgb(theme.raised)), ', '');
const wrongTint = replaceOnce(source, 'mix(color, theme.tint, bg)', 'mix(color, 0.1, bg)');
const noInk = replaceOnce(source, 'dark ? Math.min(least, ratio(toRgb(DARK.ink), color)) : least', 'least');
const mutants = [
  ['swapped-luminance-weights', swappedWeights], ['linear-space-tint', linearMix],
  ['omitted-raised-background', noRaised], ['wrong-tint-fraction', wrongTint], ['omitted-dark-ink', noInk],
].map(([name, text]) => {
  const mutated = expose(text);
  const witness = cases.find(({ input, expected }) => {
    const [op, hex, dark] = input.split(' ');
    return op === 'score' && Math.abs(mutated.weakest(hex, dark === '1') - expected[0]) > 1e-12;
  });
  if (!witness) throw new Error(`Surviving oracle mutant: ${name}`);
  return [name, witness.label];
});

process.stdout.write(JSON.stringify({ cases, fixed, mutants, thresholdWitnesses, excluded: [] }));

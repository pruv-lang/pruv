import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const source = readFileSync(process.argv[2], 'utf8');
const seed = 0xafafc775;
let state = seed;
function random() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}

const hex = bytes => Buffer.from(bytes).toString('hex');
const forwardUndo = [10, 20, 30, 0, 10, 11, 255, 128];
const forwarded = [10, 20, 30, 0, 5, 6, 128, 128];
const fixed = [
  ['empty', [], false, [[255, 0], false, []]],
  ['empty-undo', [], true, [[255, 0], false, []]],
  ['opaque', [10, 20, 30, 255, 7, 41, 5, 255], false, [[5, 41], false, [10, 20, 30, 255, 7, 41, 5, 255]]],
  ['transparent-first', [2, 18, 24, 0, 7, 41, 5, 255], false, [[2, 41], true, [2, 18, 24, 0, 7, 41, 5, 255]]],
  ['transparent-last', [99, 20, 2, 255, 100, 20, 200, 0], false, [[2, 200], true, [99, 20, 2, 255, 100, 20, 200, 0]]],
  ['forward', forwardUndo, false, [[10, 255], true, forwarded]],
  ['undo-forwarded', forwarded, true, [[5, 128], true, [0, 0, 0, 0, 10, 12, 255, 128]]],
  ['undo-independent', forwardUndo, true, [[10, 255], true, [0, 0, 0, 0, 20, 22, 255, 128]]],
  ['undo-half-and-saturate', [1, 2, 3, 2], true, [[1, 3], true, [128, 255, 255, 2]]],
  ['undo-opaque', [255, 0, 17, 255], true, [[0, 255], false, [255, 0, 17, 255]]],
];

function evaluate(text) {
  return new Function(stripTypeScriptTypes(text) + '\nreturn { channelRange, hasTransparency, premultiply };')();
}

function calculate(api, data, undo, prefix = [17, 254, 51], suffix = [7, 129, 19, 0, 201]) {
  const backing = Uint8ClampedArray.from([...prefix, ...data, ...suffix]);
  const view = backing.subarray(prefix.length, prefix.length + data.length);
  const range = api.channelRange(view);
  const transparent = api.hasTransparency(view);
  api.premultiply(view, undo);
  assert.equal(hex(backing.subarray(0, prefix.length)), hex(prefix));
  assert.equal(hex(backing.subarray(prefix.length + data.length)), hex(suffix));
  return { summary: [range, transparent, [...view]], backing };
}

function emit(api, label, data, undo, prefix, suffix) {
  const { summary: [range, transparent], backing } = calculate(api, data, undo, prefix, suffix);
  const input = [Number(undo), prefix.length, data.length, hex([...prefix, ...data, ...suffix])];
  console.log([label, input.join(' '), [...range, Number(transparent), hex(backing)].join(' ')].join('\t'));
}

const api = evaluate(source);
const prefix = [17, 254, 51];
const suffix = [7, 129, 19, 0, 201];

for (const [name, data, undo, expected] of fixed) {
  assert.deepEqual(calculate(api, data, undo).summary, expected, name);
  emit(api, name, data, undo, prefix, suffix);
}

const mutants = [
  ['alpha-in-range', 'channel < 3; channel += 1) {', 'channel < 4; channel += 1) {'],
  ['first-pixel-only-transparency', 'at += 4) if (data[at]', 'at += data.length) if (data[at]'],
  ['floor-instead-of-round', /Math\.round/g, 'Math.floor', 2],
  ['clear-zero-alpha-on-forward', 'alpha === 255 || alpha === 0 && !undo', 'alpha === 255'],
  // Removing Math.min alone is masked by the clamping store; model a wrapping byte store here.
  ['missing-saturation', 'Math.min(255, Math.round(data[at + channel] * 255 / alpha))', '(Math.round(data[at + channel] * 255 / alpha) & 255)'],
];

for (const [name, from, to, count = 1] of mutants) {
  assert.equal(typeof from === 'string' ? source.split(from).length - 1 : [...source.matchAll(from)].length, count);
  const changed = evaluate(source.replace(from, to));
  const witness = fixed.find(([, data, undo, expected]) =>
    JSON.stringify(calculate(changed, data, undo).summary) !== JSON.stringify(expected));
  assert.ok(witness, name);
  console.error(`mutant ${name}: killed by ${witness[0]}`);
}

for (let i = 0; i < 20_000; i++) {
  const mode = i % 4;
  const dense = mode >= 2;
  const undo = mode % 2 === 1;
  const data = [];
  const pixels = random() % 65;
  for (let pixel = 0; pixel < pixels; pixel++) {
    data.push(random() & 255, random() & 255, random() & 255);
    const draw = random();
    data.push(draw % 16 < (dense ? 13 : 1) ? (draw >>> 16) & 255 : 255);
  }
  const guard = length => Array.from({ length }, () => random() & 255);
  emit(api, 'seeded', data, undo, guard(1 + random() % 7), guard(1 + random() % 7));
}
console.error(`seed=0x${seed.toString(16)} fixed=${fixed.length} seeded=20000`);

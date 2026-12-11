import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const source = readFileSync(process.argv[2], 'utf8');
const encode = new DataView(new ArrayBuffer(8));
function bits(value) {
  encode.setFloat64(0, value);
  return encode.getBigUint64(0).toString(16).padStart(16, '0');
}

function controllerFactory(cut) {
  return new Function(`
    let natW, natH, stageW, stageH;
    let min = 1, scale = 1, x = 0, y = 0, touched = false, schedules = 0;
    function schedule() { schedules++; }
    ${stripTypeScriptTypes(cut, { mode: 'strip' })}
    return ([nw, nh, sw, sh], [action, next, cx, cy]) => {
      [natW, natH, stageW, stageH] = [nw, nh, sw, sh];
      if (action === 'fit') fit(); else zoomAt(next, cx, cy);
      return [min, scale, x, y, touched, schedules];
    };
  `);
}

const regular = [200, 100, 100, 100];
const tall = [100, 200, 100, 100];
const tiny = [1e6, 1e6, 1, 1];
const fit = ['fit'];
const zoom = (value, x, y) => ['zoom', value, x, y];
const fixed = [
  ['pointer-sequence', [
    [regular, fit, [0.5, 0.5, 0, 25, false, 1]],
    [regular, zoom(1, 25, 50), [0.5, 1, -25, 0, true, 2]],
    [regular, zoom(1.0000005, 25, 50), [0.5, 1, -25, 0, true, 2]],
    [regular, fit, [0.5, 0.5, 0, 25, false, 3]],
  ]],
  ['tall-height-limit', [[tall, fit, [0.5, 0.5, 25, 0, false, 1]],
    [tall, zoom(4, 100, 100)], [tall, zoom(2, -100, -100)]]],
  ['unloaded', [[[0, 0, 100, 100], fit], [[0, 0, 100, 100], zoom(2, 30, 30)]]],
  ['missing-natural-height', [[regular, fit], [[200, 0, 60, 50], fit]]],
  ['hidden', [[regular, fit], [[200, 100, 0, 100], fit], [[200, 100, 100, 0], fit],
    [[200, 100, 0, 100], zoom(2, 30, 30)]]],
  ['native-small', [[[20, 10, 100, 100], fit, [1, 1, 40, 45, false, 1]]]],
  ['cap-and-edges', [[regular, fit], [regular, zoom(40, -500, -500), [0.5, 8, 0, 0, true, 2]],
    [regular, zoom(4, -500, -500), [0.5, 4, -250, -250, true, 3]],
    [regular, zoom(9, 1100, 800), [0.5, 8, -1500, -700, true, 4]],
    [regular, zoom(-4, 0, 0), [0.5, 0.5, 0, 25, false, 5]]]],
  ['epsilon-below', [[tiny, fit], [tiny, zoom(2e-6 - Number.EPSILON * 2e-6, 0, 0)]]],
  ['epsilon-exact', [[tiny, fit], [tiny, zoom(2e-6, 0, 0), [1e-6, 2e-6, 0, 0, false, 2]]]],
  ['epsilon-above', [[tiny, fit], [tiny, zoom(2e-6 + Number.EPSILON * 2e-6, 0, 0)]]],
  ['signed-zero', [[regular, fit], [regular, zoom(4, -0, 0)]]],
];

const mutants = [
  ['center-instead-of-pointer', /const ratio = target \/ scale;/, '$& cx = stageW / 2; cy = stageH / 2;'],
  ['width-only-fit', /Math\.min\(1, stageW \/ natW, stageH \/ natH\)/, 'Math.min(1, stageW / natW)'],
  ['missing-upper-cap', /Math\.min\(Math\.max\(next, min\), Math\.max\(MAX_SCALE, min\)\)/, 'Math.max(next, min)'],
  ['unconditional-scheduling', /if \(Math\.abs\(target - scale\) < EPSILON\) return;/, 'if (Math.abs(target - scale) < EPSILON) { schedule(); return; }'],
  ['inclusive-epsilon', /Math\.abs\(target - scale\) < EPSILON/, 'Math.abs(target - scale) <= EPSILON'],
];

const output = ([min, scale, x, y, touched, schedules]) =>
  [bits(min), bits(scale), bits(x), bits(y), Number(touched), schedules].join(' ');

const controller = controllerFactory(source);
const rows = [];
function sequence(label, actions) {
  const oracle = controller();
  for (const [i, [dims, action, expected]] of actions.entries()) {
    const result = oracle(dims, action);
    if (expected) assert.equal(output(result), output(expected), label);
    rows.push(`${label}\t${action[0]} ${i === 0 ? 1 : 0} ${dims.concat(action.slice(1)).map(bits).join(' ')}\t${output(result)}`);
  }
}
for (const [name, actions] of fixed) sequence(name, actions);
for (const [name, pattern, replacement] of mutants) {
  assert.match(source, pattern);
  const changed = source.replace(pattern, replacement);
  const mutantController = controllerFactory(changed);
  const witness = fixed.find(([, actions]) => {
    const expected = controller();
    const mutant = mutantController();
    return actions.some(([dims, action]) => output(expected(dims, action)) !== output(mutant(dims, action)));
  });
  assert.ok(witness, `JS mutant survived: ${name}`);
  console.error(`JS mutant ${name}: killed by ${witness[0]}`);
}

const seed = 0xaf6fc775;
let random = seed;
function roll() {
  random ^= random << 13;
  random ^= random >>> 17;
  random ^= random << 5;
  return random >>> 0;
}
const dimension = () => (roll() % 24001) / 8;
for (let i = 0; i < 4000; i++) {
  const dims = Array.from({ length: 4 }, dimension);
  const hidden = [...dims];
  hidden[i % 4] = 0;
  const actions = [[dims, fit]];
  for (let j = 0; j < 3; j++) {
    const next = (roll() % 6145 - 1024) / 512;
    const x = (roll() % 64001 - 16000) / 16;
    const y = (roll() % 64001 - 16000) / 16;
    actions.push([j === 2 && i % 3 === 0 ? hidden : dims, zoom(next, x, y)]);
  }
  actions.push([i % 2 === 0 ? hidden : dims, fit]);
  sequence('seeded', actions);
}
console.error(`seed=0x${seed.toString(16)} fixed=${rows.length - 20000} seeded=20000`);
process.stdout.write(rows.join('\n') + '\n');

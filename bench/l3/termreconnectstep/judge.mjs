import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const [copy, seedText, randomText] = process.argv.slice(2);
const commit = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const path = 'src/web/bridge-terminal.ts';
const bytes = copy
  ? readFileSync(join(copy, path))
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(process.env.HOME, 'Projects/lair'),
    'show', `${commit}:${path}`]);
assert.equal(createHash('sha256').update(bytes).digest('hex'),
  '73abfa5e55c5be9a037e91119381f7255bfb73a2aa5c236012865735d98b4b2c');
const lines = bytes.toString('utf8').split('\n');
const body = lines.slice(90, 93).join('\n');
function build(cut) {
  return new Function('backoff', 'sample', `
    const Math = Object.assign(Object.create(globalThis.Math), {random: () => sample});
    const connect = () => {};
    let delay;
    const setTimeout = (_, ms) => { delay = ms; };
    let reconnectTimer;
    ${cut}
    return [delay, backoff];
  `);
}
const oracle = build(body);
const view = new DataView(new ArrayBuffer(8));
function bits(value) {
  view.setFloat64(0, value);
  return view.getBigUint64(0);
}
function adj(value, shift) {
  view.setBigUint64(0, bits(value) + shift);
  return view.getFloat64(0);
}

const largest = adj(1, -1n);
const fixed = [
  ['zero', 1000, 0, [1000, 2000]],
  ['negative-zero', 15000, -0, [15000, 15000]],
  ['largest-unit', 15000, largest, [15199, 15000]],
  ['before-cap', 7499, 0.75, [7649, 14998]],
  ['exact-cap', 7500, 0.75, [7650, 15000]],
  ['first-cap-crossing', 8000, 0.5, [8100, 15000]],
  ['saturated', 15000, 0.5, [15100, 15000]],
];
for (let threshold = 1; threshold < 200; threshold++) {
  const sample = threshold / 200;
  fixed.push([`threshold-${threshold}-below`, 1000, adj(sample, -1n)],
    [`threshold-${threshold}-at`, 7500, sample],
    [`threshold-${threshold}-above`, 15000, adj(sample, 1n)]);
}

const lifecycle = new Function('samples', `
  ${lines[12]}
  ${lines[13]}
  let index = 0;
  const Math = Object.assign(Object.create(globalThis.Math), {random: () => samples[index++]});
  const connect = () => {};
  let reconnectTimer, delay;
  const setTimeout = (_, ms) => { delay = ms; };
  const ws = {};
  ${lines[62]}
    ${lines[63]}
  };
  ws.onclose = () => {
    ${lines.slice(89, 94).join('\n')}
  };
  const events = [];
  function close() {
    delay = null;
    const before = backoff;
    const draws = index;
    ws.onclose();
    events.push([before, delay, backoff, index - draws]);
  }
  for (let i = 0; i < 6; i++) close();
  ws.onopen();
  close();
  stopped = true;
  close();
  return events;
`);
const samples = [0, 0.125, 0.25, 0.5, largest, 0.75, 0];
const trace = lifecycle(samples);
assert.deepEqual(trace, [
  [1000, 1000, 2000, 1], [2000, 2025, 4000, 1], [4000, 4050, 8000, 1],
  [8000, 8100, 15000, 1], [15000, 15199, 15000, 1], [15000, 15150, 15000, 1],
  [1000, 1000, 2000, 1], [2000, null, 2000, 0],
]);
for (let i = 0; i < samples.length; i++) {
  const [backoff, delay, next] = trace[i];
  fixed.push([`lifecycle-close-${i}`, backoff, samples[i], [delay, next]]);
}

let seed = Number(seedText) >>> 0;
function draw() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}
const cases = fixed.slice();
for (let i = 0; i < Number(randomText); i++) {
  const backoff = 1000 + draw() % 14001;
  const sample = (draw() * 2 ** 21 + (draw() >>> 11)) / 2 ** 53;
  cases.push([`random-${i}`, backoff, sample]);
}
const results = cases.map(([name, backoff, sample, expected]) => {
  const pair = oracle(backoff, sample);
  if (expected) assert.deepEqual(pair, expected, name);
  return { name, wire: `${backoff} ${bits(sample).toString(16)}`, expected: pair.join(' ') };
});
for (const [name, source] of [
  ['doubled-timer', body.replace('backoff + jitter', 'backoff * 2 + jitter')],
  ['jitter-in-state', body.replace('backoff * 2,', 'backoff * 2 + jitter,')],
  ['capped-timer', body.replace('backoff + jitter', 'Math.min(backoff + jitter, 15000)')],
]) {
  assert.notEqual(source, body, name);
  const mutant = build(source);
  const kills = cases.filter(([, backoff, sample], i) =>
    mutant(backoff, sample).join(' ') !== results[i].expected);
  assert.ok(kills.length, name);
  console.error(`mutant ${name}: killed by ${kills[0][0]} (${kills.length} cases)`);
}
console.error(`oracle ${copy ? 'copy' : 'git'}: ${fixed.length} fixed + ${randomText} seeded, seed ${seedText}; lifecycle 8 events`);
console.log(JSON.stringify(results));

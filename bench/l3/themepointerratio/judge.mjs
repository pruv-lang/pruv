import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';

const [path, count] = process.argv.slice(2);
const source = readFileSync(path, 'utf8');
const require = createRequire(import.meta.url);
const ts = require(process.env.GROK_TS_TRANSPILER || 'typescript');
const bits = new DataView(new ArrayBuffer(8));
function hex(value) {
  bits.setFloat64(0, value);
  return bits.getBigUint64(0).toString(16).padStart(16, '0');
}
function between(start, end) {
  const first = source.indexOf(start);
  const last = source.indexOf(end, first + start.length);
  assert(first >= 0 && last > first, start);
  return source.slice(first, last);
}
function mutate(code, before, after) {
  assert.equal(code.split(before).length, 2, before);
  return code.replace(before, after);
}

const gap = source.match(/^const POINTER_GAP_MS = .*;$/m)?.[0];
assert(gap);
const send = between('function send(', 'function sendColors(');
const events = between('function startEvents(', '\n}') + '\n}';
const ratio = events.match(/const ratio = (.*);/)?.[1];
assert(ratio);
const transpile = code => ts.transpileModule(code, {
  compilerOptions: { target: ts.ScriptTarget.ES2022 },
}).outputText;

function verifyAdapter(code) {
  const listeners = new Map();
  const sent = [];
  const readExtents = [];
  const doc = { addEventListener() {}, removeEventListener() {} };
  const win = {
    get innerWidth() { readExtents.push('x'); return 80; },
    get innerHeight() { readExtents.push('y'); return 40; },
    addEventListener(name, listener, opts) {
      assert.deepEqual(opts, { passive: true });
      listeners.set(name, listener);
    },
    removeEventListener(name, listener) {
      assert.equal(listener, listeners.get(name));
      listeners.delete(name);
    },
  };
  const frame = { el: { contentWindow: { postMessage: (message, target) => sent.push([message, target]) } } };
  const start = Function('document', 'window', 'frame', 'doneSource', transpile(
    gap + '\n' + send + '\n' + code + '\nreturn startEvents;'
  ))(doc, win, frame, undefined);
  const stop = start();
  for (const [timeStamp, clientX, clientY] of [
    [49, 40, 10], [50, -1, 40], [99, 40, 10], [100, 20.5, 70], [150, -0, 5.5],
  ]) listeners.get('pointermove')({ timeStamp, clientX, clientY });
  stop();
  assert.equal(listeners.size, 0);
  assert.deepEqual(sent, [[0, 1], [0.25625, 1], [0, 0.1375]].map(([x, y]) =>
    [{ type: 'lair', event: 'pointer', x, y }, '*']));
  assert.deepEqual(readExtents, ['x', 'y', 'x', 'y', 'x', 'y']);
}
verifyAdapter(events);
for (const [name, mutant] of [
  ['swapped extents', mutate(events, 'window.innerWidth), y: ratio(event.clientY, window.innerHeight',
    'window.innerHeight), y: ratio(event.clientY, window.innerWidth')],
  ['missing upper clamp', mutate(events, 'Math.min(1, Math.max(0, size > 0 ? value / size : 0))',
    'Math.max(0, size > 0 ? value / size : 0)')],
  ['inclusive throttle', mutate(events, '< POINTER_GAP_MS', '<= POINTER_GAP_MS')],
]) {
  assert.throws(() => verifyAdapter(mutant), { code: 'ERR_ASSERTION' }, name);
  console.error('adapter mutant killed:', name);
}

const evaluate = Function(transpile('const ratio = ' + ratio + ';\nreturn ratio;'))();
const fixed = [
  [-0, 80], [0, 80], [-0, -0], [1, 0], [-1, -10], [0.25, 1], [-0.25, 1],
  [80, 80], [81, 80], [79.99999999999999, 80], [20.5, 80], [5.5, 40], [1, 3],
  [Number.MIN_VALUE, 2], [-Number.MIN_VALUE, 2],
  [Number.MIN_VALUE, 1], [Number.MAX_VALUE, 1], [-Number.MAX_VALUE, 1],
  [123.75, 2147483647],
];
assert.equal(hex(evaluate(-0, 80)), '0000000000000000');
function emit(value, extent) {
  console.log(hex(value), hex(extent), hex(evaluate(value, extent)));
}
for (const [value, extent] of fixed) emit(value, extent);
let state = 0xa1bc0321;
function random() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
for (let i = 0; i < Number(count); i++) {
  const extent = i % 7 === 0 ? (random() | 0) : 1 + random() % 8192;
  bits.setUint32(0, random());
  bits.setUint32(4, random());
  const raw = bits.getFloat64(0);
  const typical = (random() / 2 ** 32 * 1.5 - 0.25) * extent;
  emit(i % 3 === 0 && Number.isFinite(raw) ? raw : typical, extent);
}
console.error('pointer adapter passed; seed=0xa1bc0321 fixed=' + fixed.length + ' generated=' + count);

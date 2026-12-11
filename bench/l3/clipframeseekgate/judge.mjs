import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const source = readFileSync(process.argv[2]);
const seed = Number(process.argv[3]);
assert.equal(createHash('sha256').update(source).digest('hex'),
  '96dcd83c1ad2af59c8ae8dc54ca45785de4ea46625dcb9503366ae2bdeec5f6d');
const declaration = source.toString().match(/const PAGE_SCRIPT = (\[[\s\S]*?\]\.join\('\\n'\));/);
assert.ok(declaration, 'missing PAGE_SCRIPT');
const page = vm.runInNewContext(declaration[1]);

function change(code, old, replacement) {
  assert.equal(code.split(old).length, 2, old);
  return code.replace(old, replacement);
}

const replay = process.argv[4] === 'replay' ? JSON.parse(readFileSync(0, 'utf8')) : null;
const cells = [];
function lookup(entry, ...inputs) {
  const key = [entry, ...inputs].join(' ');
  assert.ok(Object.hasOwn(replay, key), `missing replay scalar: ${key}`);
  return replay[key];
}
function decoded(token) {
  return token === 'nan' ? NaN : number(BigInt('0x' + token));
}
const word = new DataView(new ArrayBuffer(8));
function bits(x) {
  word.setFloat64(0, x);
  return word.getBigUint64(0);
}
function scalar(x) {
  return Number.isNaN(x) ? 'nan' : bits(x).toString(16);
}
function number(raw) {
  word.setBigUint64(0, raw);
  return word.getFloat64(0);
}
function targetSeconds(ms) {
  if (replay) return decoded(lookup('target_seconds', bits(ms).toString(16)));
  const target = ms / 1000;
  cells.push(['target_seconds', bits(ms).toString(16), scalar(target)]);
  return target;
}
function near(current, target) {
  if (replay) return lookup('is_near', bits(current).toString(16), bits(target).toString(16)) === '1';
  const result = Math.abs(current - target) < 0.0005;
  cells.push(['is_near', bits(current).toString(16), bits(target).toString(16), Number(result)]);
  return result;
}

const timeExpression = 'ms / 1000';
const nearExpression = 'Math.abs(video.currentTime - target) < 0.0005';
const readiness = ' && video.readyState >= 2';
const port = change(change(page, timeExpression, 'targetSeconds(ms)'), nearExpression,
  'near(video.currentTime, target)');

async function execute(code, fixture) {
  const trace = [];
  const record = (type, ...values) => trace.push([type, ...values]);
  const listeners = new Map();
  let current = fixture.current;
  let ready = fixture.ready;
  let duration = fixture.duration ?? 24;
  let seeking = false;
  let seekIndex = 0;
  let draws = 0;

  function dispatch(name) {
    record('dispatch', name);
    for (const handler of [...(listeners.get(name) ?? [])]) handler();
  }

  const video = {
    addEventListener(name, handler) {
      record('listen', name);
      if (!listeners.has(name)) listeners.set(name, new Set());
      listeners.get(name).add(handler);
    },
    removeEventListener(name, handler) {
      record('unlisten', name);
      listeners.get(name).delete(handler);
    },
    set src(url) {
      record('src', url);
      queueMicrotask(() => dispatch('loadedmetadata'));
    },
    get duration() { record('duration', duration); return duration; },
    get seeking() { record('seeking', seeking); return seeking; },
    get videoWidth() { record('width'); return 640; },
    get videoHeight() { record('height'); return 360; },
    get readyState() { record('ready', ready); return ready; },
    get currentTime() { record('time', current); return current; },
    set currentTime(value) {
      record('seek', value);
      seeking = true;
      const opening = !Number.isFinite(duration);
      const fails = !opening && ++seekIndex === fixture.errorAt;
      setImmediate(() => {
        if (opening) { duration = 24; dispatch('durationchange'); }
        setImmediate(() => {
          seeking = false;
          if (!fails) {
            current = opening ? duration : value;
            ready = 2;
          }
          dispatch(fails ? 'error' : 'seeked');
        });
      });
    },
    removeAttribute(name) { record('remove', name); },
    load() { record('load'); },
  };
  const canvas = {
    getContext(kind) {
      record('context', kind);
      return {
        drawImage(element, x, y, width, height) {
          assert.equal(element, video);
          record('draw', x, y, width, height, current, seeking);
          draws++;
        },
      };
    },
    toDataURL(format, quality) {
      record('encode', format, quality);
      return `data:image/jpeg;base64,${draws}@${current}`;
    },
  };
  const globals = {
    targetSeconds, near, setTimeout, clearTimeout,
    fetch: async (url) => {
      record('fetch', url);
      return { ok: true, blob: async () => 'synthetic-blob' };
    },
    document: { createElement(kind) {
      record('create', kind);
      assert.ok(kind === 'video' || kind === 'canvas');
      return kind === 'video' ? video : canvas;
    } },
    URL: {
      createObjectURL(blob) { record('object-url', blob); return 'blob:synthetic'; },
      revokeObjectURL(url) { record('revoke', url); },
    },
  };
  let shots;
  let error;
  try {
    shots = Array.from(await vm.runInNewContext(code, globals)('test:clip', fixture.times, 500));
  } catch (caught) {
    error = caught.message;
  }
  // Normalize the realm prototypes without losing -0, infinities, or event ordering.
  return { trace, shots: shots?.map(({ ms, data }) => ({ ms, data })), error };
}

const edge = 0.0005;
const below = number(bits(edge) - 1n);
const above = number(bits(edge) + 1n);
const fixtures = [
  ['eight', { times: [0, 0, 1000, 1000, 650, 2300, 460, 460], current: 0, ready: 2 }, 4],
  ['exact', { times: [0], current: edge, ready: 2 }, 1],
  ['below', { times: [0], current: below, ready: 2 }, 0],
  ['above', { times: [0], current: above, ready: 2 }, 1],
  ['negative exact', { times: [0], current: -edge, ready: 2 }, 1],
  ['negative below', { times: [0], current: -below, ready: 2 }, 0],
  ['negative above', { times: [0], current: -above, ready: 2 }, 1],
  ['unready', { times: [0], current: 0, ready: 1 }, 1],
  ['near lower', { times: [1000], current: 0.9999, ready: 2 }, 0],
  ['near upper', { times: [1000], current: 1.0001, ready: 2 }, 0],
  ['seek error', { times: [0, 1000, 2000], current: 0, ready: 2, errorAt: 1 }, 1, 'load'],
  ['nonfinite duration', { times: [1000], current: 0, ready: 1, duration: Infinity }, 2],
];
const witnesses = new Map();
for (const [name, fixture, seekCount, error] of fixtures) {
  const original = await execute(page, fixture);
  assert.equal(original.error, error, name);
  const seeks = original.trace.filter(([type]) => type === 'seek');
  assert.equal(seeks.length, seekCount, name);
  assert.ok(original.trace.filter(([type]) => type === 'draw').every((event) => !event.at(-1)), name);
  assert.deepEqual(original.trace.at(-1), ['revoke', 'blob:synthetic'], name);
  if (!error) assert.deepEqual(original.shots.map(({ ms }) => ms), fixture.times, name);
  assert.deepEqual(await execute(port, fixture), original, name);
  witnesses.set(name, [fixture, original]);
}
if (replay) process.exit(0);
const hostCells = cells.length;
const mutants = [
  ['inclusive boundary', 'exact', change(page, nearExpression, nearExpression.replace('<', '<='))],
  ['drops readiness', 'unready', change(page, readiness, '')],
  ['omits conversion', 'eight', change(page, timeExpression, 'ms')],
  ['draw before seeked', 'exact', change(page, 'await seeked;', 'void seeked;')],
];
for (const [name, witness, code] of mutants) {
  const [fixture, expected] = witnesses.get(witness);
  assert.notDeepEqual(await execute(code, fixture), expected, name);
  console.error(`killed: ${name} (${witness})`);
}

for (const x of [-0, +0, 1, -1, 1e9, Number.MIN_VALUE, -Number.MIN_VALUE, Number.MAX_VALUE,
  -Number.MAX_VALUE, Infinity, -Infinity, NaN]) {
  targetSeconds(x);
  near(x, x);
  near(x, 0);
  near(0, x);
}
let state = seed >>> 0;
function next() {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return state;
}
function raw() {
  return (BigInt(next()) << 32n) | BigInt(next());
}
for (let i = 0; i < 20000; i++) {
  const ms = i % 3 === 0 ? number(raw()) : next() / 2 ** 32 * 1e9;
  const target = targetSeconds(ms);
  const current = i % 3 === 0 ? number(raw()) : target + (next() / 2 ** 32 - 0.5) * 0.002;
  near(current, target);
}
console.error(`host: ${fixtures.length} ordered traces, 4/4 mutants killed; seed ${seed}`);
process.stdout.write(String(hostCells) + '\n' + cells.map((row) => row.join(' ')).join('\n') + '\n');

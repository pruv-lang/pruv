import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [copy, executable, seedText, countText] = process.argv.slice(2);
const revision = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const path = 'src/desktop/browser/page-wheel.ts';
const digest = 'ccf1417db96e98426cb769f27e4f24d1326df8adc523235f58a572f1bd8ecb8d';
const sha256 = value => createHash('sha256').update(value).digest('hex');
const bytes = copy ? readFileSync(join(copy, path)) : execFileSync('git', [
  '-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'), 'show', revision + ':' + path,
]);
assert.equal(sha256(bytes), digest);
const source = bytes.toString();
const constants = Object.fromEntries([...source.matchAll(
  /^const (STEP_MS|WHEEL_IDLE_MS|WHEEL_SEND) = (\d+);$/gm,
)].map(([, name, value]) => [name, value]));
const script = source.match(/export const PAGE_WHEEL_SCRIPT = String.raw`([\s\S]+?)`;/)[1]
  .replace(/\$\{(\w+)\}/g, (_, name) => {
    assert.ok(Object.hasOwn(constants, name));
    return constants[name];
  });
const site = /    const unit = ([^;]+);\n    const delta = ([^;]+);/;
const [, selectUnit, multiply] = script.match(site);
const evaluate = new Function('event', `const unit = ${selectUnit}; return ${multiply};`);
const replaced = script.replace(site, '    const delta = normalize(event.deltaMode, event.deltaY);');

const bits = value => { const buf = Buffer.alloc(8); buf.writeDoubleBE(value); return buf.toString('hex'); };
const number = value => Buffer.from(value, 'hex').readDoubleBE();
const key = (mode, delta) => `${mode} ${bits(delta)}`;
const event = (at, deltaY, deltaMode = 0, extra = {}) => (
  { at, deltaY, deltaMode, ctrlKey: true, metaKey: false, defaultPrevented: false, ...extra }
);

function trace(code, events, normalize) {
  const listeners = [];
  const notifications = [];
  let now;
  runInNewContext(code, {
    addEventListener: (type, listener, options) => {
      assert.equal(type, 'wheel');
      listeners.push({ listener, capture: Boolean(options.capture) });
    },
    __lairWheel: value => notifications.push(value),
    Date: { now: () => now },
    normalize,
  });
  assert.deepEqual(listeners.map(({ capture }) => capture), [true, false]);
  return events.map(spec => {
    let prevents = 0;
    const input = { ...spec, preventDefault() { prevents++; this.defaultPrevented = true; } };
    now = spec.at;
    for (const { listener } of listeners) listener(input);
    return { prevents, notifications: notifications.splice(0) };
  });
}

const fixedTrace = [
  event(500, 2.5), event(510, 0.125, 1), event(520, 0.003125, 2),
  event(521, 0.25, 1), event(522, -0.0125, 2),
  event(600, 4, 3), event(1000, 6, 3),
  event(1100, 4), event(1501, 6), event(1502, 4),
  event(1503, 900, 1, { defaultPrevented: true }),
  event(1504, -0), event(1505, 0),
  event(1600, -1, 0, { ctrlKey: false, metaKey: true }),
  event(1699, 1, 0, { ctrlKey: false, metaKey: true }),
  event(1700, 1, 0, { ctrlKey: false, metaKey: true }),
];
const notifications = ['n10', 'd10', 'n-10', 'n10', 'n10', '1', '-1'];
const baseline = trace(script, fixedTrace);
assert.deepEqual(baseline.flatMap(result => result.notifications), notifications);
assert.deepEqual(baseline.map(result => result.prevents), [1,1,1,1,1,1,1,1,1,1,0,0,0,1,1,1]);

const fixed = [0, 1, 2, 3, 0xffffffff].flatMap(mode =>
  [0, -0, 0.125, -0.0125, Number.MIN_VALUE, -Number.MIN_VALUE, -1e6, 1e6]
    .map(delta => [mode, delta]));
let seed = Number(seedText);
const count = Number(countText);
assert.ok(Number.isInteger(seed) && seed > 0 && seed <= 0xffffffff);
assert.ok(Number.isInteger(count) && count >= 20_000);
function next() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}
const random = Array.from({ length: count }, () => {
  const mode = [0, 1, 2, 3, next()][next() % 5];
  // Vary both significand and magnitude within the judged range.
  const delta = (next() / 0x80000000 - 1) * 2 ** (19 - next() % 1094);
  return [mode, delta];
});
let at = 0;
const randomTrace = random.map(([mode, delta], i) => {
  at += [1, 250, 400, 401][next() % 4];
  return event(at, delta, mode, { defaultPrevented: i % 47 === 0 });
});
const cases = [...fixed, ...random, ...fixedTrace.map(spec => [spec.deltaMode, spec.deltaY])];
const payload = cases.map(([mode, delta]) => key(mode, delta)).join('\n') + '\n';
const expected = cases.map(([mode, delta]) => bits(evaluate({ deltaMode: mode, deltaY: delta })));
const traces = [baseline, trace(script, randomTrace)];

const mutants = [
  ['swap-line-page', (mode, delta) => delta * (mode === 1 ? 800 : mode === 2 ? 40 : 1)],
  ['unknown-as-lines', (mode, delta) => delta * (mode > 2 ? 40 : mode === 2 ? 800 : mode === 1 ? 40 : 1)],
  ['truncate-fraction', (mode, delta) => evaluate({ deltaMode: mode, deltaY: Math.trunc(delta) })],
];
for (const [name, mutant] of mutants) {
  assert.notDeepEqual(trace(replaced, fixedTrace, mutant), baseline, name);
  console.error(`killed ${name} in fixed trace`);
}
console.error(`oracle ${digest}; fixtures ${sha256(JSON.stringify({ payload, expected, traces }))}; seed ${seedText}`);
if (executable) {
  for (const lane of ['hand', 'port']) {
    const actual = execFileSync(executable, [lane], { input: payload, encoding: 'utf8', maxBuffer: 8 << 20 })
      .trimEnd().split('\n');
    assert.equal(actual.length, cases.length, lane);
    for (const [i, value] of actual.entries()) assert.equal(value, expected[i], `${lane}, scalar row ${i}`);
    const outputs = new Map(cases.map(([mode, delta], i) => [key(mode, delta), number(actual[i])]));
    const normalize = (mode, delta) => {
      const id = key(mode, delta);
      assert.ok(outputs.has(id), id);
      return outputs.get(id);
    };
    assert.deepEqual(trace(replaced, fixedTrace, normalize), traces[0], lane);
    assert.deepEqual(trace(replaced, randomTrace, normalize), traces[1], lane);
    console.error(`${lane}: ${cases.length} scalar results and ${fixedTrace.length + randomTrace.length} event traces, zero differences`);
  }
}
process.stdout.write(payload);

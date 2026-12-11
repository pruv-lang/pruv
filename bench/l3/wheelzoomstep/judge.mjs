import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [copy, seedText, countText, skipMutants] = process.argv.slice(2);
function pinned(path, digest) {
  const bytes = copy
    ? readFileSync(join(copy, path))
    : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(process.env.HOME, 'Projects/lair'), 'show', 'fc7754176:' + path]);
  assert.equal(createHash('sha256').update(bytes).digest('hex'), digest, path);
  return bytes.toString().split('\n');
}
const renderer = pinned('src/renderer/ui-zoom.ts', '1c7e917805573cc7dfa369c47cfaf77c2b15ab380e25666146f187f72ba4a8c6');
const shared = pinned('src/shared/ui-zoom.ts', '7356fe31acbbfe904e1f0fdc016bffda190a73c42f50cfc75ed8a937f89e07ae');
const source = [...shared.slice(0, 2), ...renderer.slice(11, 17), ...renderer.slice(41, 86)]
  .join('\n').replace('export const UI_ZOOM_STEPS', 'const UI_ZOOM_STEPS');
const build = text => new Function('window', 'MAC_KEYS', 'factor', `
  ${stripTypeScriptTypes(text)}
  return { onWheel, snapshot: () => [wheelPixels, wheelDirection, wheelAt, pendingFactor] };
`);
const oracle = build(source);

const e = (deltaY, timeStamp, overrides = {}) => ({
  deltaY, timeStamp, mode: 0, ctrl: true, meta: false, excluded: false,
  prevented: false, view: 0, panel: false, target: 0, ...overrides,
});
const seq = (name, factor, events, mac = false, calls) => ({ name, factor, events, mac, calls });
const fixed = [
  seq('idle-250-pending', 1, [e(-30, 0), e(-20, 250), e(-50, 251)], false, ['P', 'P,S1.1', 'P,S1.25']),
  seq('idle-251', 1, [e(-30, 0), e(-20, 251)], false, ['P', 'P']),
  seq('app-browser-app', 1, [e(-50, 0), e(-50, 1, { panel: true }), e(-50, 2)], false, ['P,S1.1', 'P,I', 'P,S1.25']),
  seq('aux-scale', 2, [e(-25, 0, { view: 1 }), e(-25, 1, { view: 1 })], false, ['P', 'P,I']),
  seq('main-scale', 2, [e(-25, 0)], false, ['P,S2.5']),
  seq('remainder', 1, [e(-35, 0), e(-35, 1), e(-30, 2)], false, ['P', 'P,S1.1', 'P,S1.25']),
  seq('direction', 1, [e(-40, 0), e(30, 1), e(20, 2)], false, ['P', 'P', 'P,S0.9']),
  seq('zero-and-prevented', 1, [e(-25, 0), e(-0, 1), e(-90, 2, { prevented: true }), e(-25, 3)], false, ['P', '', '', 'P,S1.1']),
  seq('excluded-precedes-prevented', 1, [e(-30, 0), e(-30, 1, { excluded: true, prevented: true }), e(-20, 2)], false, ['P', '', 'P']),
  seq('unmodified-precedes-excluded', 1, [e(-30, 0), e(-30, 1, { excluded: true, ctrl: false }), e(-20, 2)], false, ['P', '', 'P,S1.1']),
  seq('line-page', 1, [e(-1, 0, { mode: 1 }), e(1, 1, { mode: 2, panel: true })], false, ['P,S1.1', 'P,O']),
  seq('unknown', null, [e(-50, 0, { view: 2 }), e(-50, 1, { panel: true })], false, ['P', 'P,I']),
  seq('epsilon-inside', 1 - 0.0000005, [e(-1, 0, { mode: 1 })], false, ['P,S1.1']),
  seq('epsilon-outside', 1 - 0.000002, [e(-1, 0, { mode: 1 })], false, ['P,S1']),
  seq('epsilon-down-inside', 1 + 0.0000005, [e(1, 0, { mode: 1 })], false, ['P,S0.9']),
  seq('epsilon-down-outside', 1 + 0.000002, [e(1, 0, { mode: 1 })], false, ['P,S1']),
  seq('max', 3, [e(-1, 0, { mode: 1 })], false, ['P']),
  seq('min', 0.5, [e(1, 0, { mode: 1 })], false, ['P']),
  seq('meta-mac', 1, [e(-50, 0, { ctrl: false, meta: true }), e(-50, 1, { meta: false })], true, ['P,S1.1', 'P,S1.25']),
  seq('meta-other', 1, [e(-50, 0, { ctrl: false, meta: true }), e(-50, 1, { target: 1 })], false, ['', 'P,S1.1']),
  seq('noncallable-closest', 1, [e(-50, 0, { target: 2 })], false, ['P,S1.1']),
];

const bits = value => {
  const buffer = Buffer.allocUnsafe(8);
  buffer.writeDoubleBE(value);
  return buffer.toString('hex');
};

function observe(factory, input, checkCalls = true) {
  let calls = [];
  const window = { lair: {
    uiZoom: { set(value) { calls.push(['S', value]); } },
    runMenuCommand(command) {
      assert.ok(command === 'zoom-in' || command === 'zoom-out');
      calls.push([command === 'zoom-in' ? 'I' : 'O']);
    },
  } };
  const { onWheel, snapshot } = factory(window, input.mac, input.factor);
  return input.events.map((event, i) => {
    calls = [];
    onWheel({
      deltaY: event.deltaY, timeStamp: event.timeStamp, deltaMode: event.mode,
      ctrlKey: event.ctrl, metaKey: event.meta, defaultPrevented: event.prevented,
      view: event.view === 0 ? window : event.view === 1 ? {} : null,
      preventDefault() { calls.push(['P']); },
      target: event.target === 1 ? null : event.target === 2 ? { closest: false } : {
        closest(selector) {
          if (selector === '.image-viewer, .lair-screen-stage, .browser-relay-image, .xterm') {
            return event.excluded ? {} : null;
          }
          assert.equal(selector, '#browser-panel, .browser-panel');
          return event.panel ? {} : null;
        },
      },
    });
    if (checkCalls && input.calls) assert.equal(calls.map(call => call.join('')).join(','), input.calls[i], input.name);
    const [pixels, direction, at, pending] = snapshot();
    return [bits(pixels), direction, bits(at), pending === null ? '-' : bits(pending),
      ...calls.map(([op, value]) => value === undefined ? op : op + bits(value))].join(' ');
  }).join(' | ');
}

if (!skipMutants) {
  for (const [name, from, to, witness] of [
    ['inclusive-timeout', '> WHEEL_IDLE_MS', '>= WHEEL_IDLE_MS', 'idle-250-pending'],
    ['observed-only-steps', 'pendingFactor ?? factor', 'factor', 'app-browser-app'],
    ['scale-auxiliary-deltas', 'inAux ? 1 : factor ?? 1', 'factor ?? 1', 'aux-scale'],
    ['consume-excluded-events', '{ wheelPixels = 0; return; }', '{ event.preventDefault(); wheelPixels = 0; return; }', 'excluded-precedes-prevented'],
  ]) {
    const input = fixed.find(c => c.name === witness);
    assert.ok(source.includes(from), name);
    assert.notEqual(observe(build(source.replace(from, to)), input, false), observe(oracle, input), name);
    console.error(`mutant ${name}: killed by ${witness}`);
  }
}

let seed = Number(seedText) >>> 0;
function rand(n) {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return (seed >>> 0) % n;
}
const coin = n => rand(n) === 0;
const factors = [0.5, 0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3];
const random = Array.from({ length: Number(countText) }, (_, i) => {
  const factor = coin(8) ? null : factors[rand(factors.length)] + [0, 0, -0.0000005, 0.000002][rand(4)];
  let time = rand(100);
  const events = Array.from({ length: 2 + rand(10) }, () => {
    time += [0, 1, 16, 100, 249, 250, 251][rand(7)];
    return e((rand(481) - 240) / 4, time, {
      mode: coin(8) ? 1 + rand(2) : 0, ctrl: !coin(5), meta: coin(3), excluded: coin(9),
      prevented: coin(8), view: coin(5) ? 1 + rand(2) : 0, panel: coin(4), target: coin(8) ? 1 + rand(2) : 0,
    });
  });
  return seq(`seeded-${i}`, factor, events, coin(2));
});

function row(input) {
  const wire = [
    +(input.factor !== null), input.factor ?? 0, +input.mac, input.events.length,
    ...input.events.flatMap(event => [
      bits(event.deltaY), event.timeStamp, event.mode, +event.ctrl, +event.meta,
      +(event.target === 0 && event.excluded), +event.prevented, +(event.view !== 2), +(event.view === 0),
      +(event.target === 0 && event.panel),
    ]),
  ].join(' ');
  return { name: input.name, expected: observe(oracle, input), wire };
}
console.log(JSON.stringify([...fixed, ...random].map(row)));
console.error(`oracle: ${fixed.length} fixed, ${random.length} seeded`);

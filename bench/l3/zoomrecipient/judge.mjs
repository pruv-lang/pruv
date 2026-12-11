import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [copy, seedText, countText, skipMutants] = process.argv.slice(2);
const path = 'src/desktop/browser/zoom-target.ts';
const bytes = copy
  ? readFileSync(join(copy, path))
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(process.env.HOME, 'Projects/lair'), 'show', 'fc7754176:' + path]);
assert.equal(createHash('sha256').update(bytes).digest('hex'),
  'bbd1707eb51db1e1853745920ef958bc26d3c7aff3515a04474ad7561f443067', path);
const source = bytes.toString().split('\n').slice(22, 38).join('\n');
const compile = text => new Function('screen', stripTypeScriptTypes(text.replace('export function', 'function')) + '\nreturn zoomTargetTab;');
const oracle = compile(source);

const box = [10, 20, 30, 40];
const tab = (used, flags = {}) => ({
  used, closed: false, suspended: false, leased: false, destroyed: false,
  shown: true, focused: false, covered: false, box, ...flags,
});
const fixture = (name, changes = {}, expected) => ({
  name, tabs: [tab(1, { focused: true }), tab(2), tab(2, { focused: true })],
  active: false, host: true, dead: false, origin: [-100, 40], cursor: [-90, 60],
  ...changes, expected,
});

function observe(build, input, allowed) {
  const trace = [];
  function read(code, value) {
    if (allowed) assert.equal(code, allowed[trace.length], `unexpected observation in ${input.name}`);
    trace.push(code);
    return value;
  }
  const tabs = input.tabs.map((t, i) => ({
    closed: t.closed, suspended: t.suspended, remoteLease: t.leased ? {} : null,
    covered: t.covered, lastBounds: t.box && {
      x: t.box[0], y: t.box[1], width: t.box[2], height: t.box[3],
    },
    get shown() { return read(30 + i, t.shown); },
    info: { get lastUsed() { return read(40 + i, t.used); } },
    view: { webContents: {
      isDestroyed: () => read(20 + i, t.destroyed),
      isFocused: () => read(50 + i, t.focused),
    } },
  }));
  let iterated = false;
  const iterable = {
    *[Symbol.iterator]() {
      assert.equal(iterated, false, 'tabs consumed more than once');
      iterated = true;
      for (const [i, handle] of tabs.entries()) yield read(10 + i, handle);
    },
  };
  const host = input.host ? {
    isDestroyed: () => read(60, input.dead),
    getContentBounds: () => read(61, { x: input.origin[0], y: input.origin[1] }),
  } : null;
  const screen = { getCursorScreenPoint: () => read(62, { x: input.cursor[0], y: input.cursor[1] }) };
  const selected = build(screen)(iterable, input.active, host);
  const index = selected === undefined ? -1 : tabs.indexOf(selected);
  if (selected !== undefined) assert.ok(index >= 0, 'selected tab must keep its original identity');
  if (allowed) assert.deepEqual(trace, allowed, input.name);
  return [index, ...trace].join(' ');
}

const selection = [10, 20, 30, 11, 21, 31, 41, 40, 12, 22, 32, 42, 41];
const pointer = [...selection, 51, 60, 61, 62];
const single = [10, 20, 30];
const fixed = [
  fixture('near-edge', {}, [1, pointer]),
  fixture('far-x', { cursor: [-60, 60] }, [-1, pointer]),
  fixture('far-y', { cursor: [-90, 100] }, [-1, pointer]),
  fixture('covered', { tabs: [tab(1, { focused: true }), tab(2, { covered: true }), tab(2)] }, [-1, [...selection, 51]]),
  fixture('active-covered', { active: true, tabs: [tab(1), tab(2, { covered: true }), tab(2)] }, [1, selection]),
  fixture('no-tabs', { tabs: [] }, [-1, []]),
  ...[
    ['closed', { closed: true }, [10]],
    ['suspended', { suspended: true }, [10]],
    ['leased', { leased: true }, [10]],
    ['destroyed', { destroyed: true }, [10, 20]],
    ['hidden', { shown: false }, single],
  ].map(([name, flags, calls]) => fixture(name, { tabs: [tab(1, flags)] }, [-1, calls])),
  fixture('zero-area', { tabs: [tab(1, { box: [10, 20, 0, 40] })] }, [-1, [...single, 50, 60, 61, 62]]),
  fixture('detached', { tabs: [tab(1)], host: false }, [-1, [...single, 50]]),
  fixture('dead-host', { tabs: [tab(1)], dead: true }, [-1, [...single, 50, 60]]),
  fixture('focused-no-bounds', { tabs: [tab(1, { focused: true, box: null })] }, [0, [...single, 50]]),
  fixture('unfocused-no-bounds', { tabs: [tab(1, { box: null })] }, [-1, [...single, 50]]),
  fixture('fractional-dip', { tabs: [tab(1, { box: [10.25, 20.5, 30, 40] })], cursor: [-89.75, 60.5] },
    [0, [...single, 50, 60, 61, 62]]),
];

if (!skipMutants) {
  for (const [name, from, to, witness] of [
    ['last-tie-wins', 'tab.info.lastUsed > shown.info.lastUsed', 'tab.info.lastUsed >= shown.info.lastUsed', 'near-edge'],
    ['fallback-to-older-focused', '  let shown: T | undefined;', '  let shown: T | undefined, older: T | undefined;', 'covered'],
    ['screen-origin-omitted', 'point.x - content.x', 'point.x', 'near-edge'],
    ['inclusive-far-edge', 'x < box.x + box.width', 'x <= box.x + box.width', 'far-x'],
  ]) {
    const input = fixed.find(c => c.name === witness);
    assert.ok(source.includes(from), name);
    let mutant = source.replace(from, to);
    if (name === 'fallback-to-older-focused') {
      mutant = mutant.replace(') shown = tab;', ') { older = shown; shown = tab; }')
        .replace('host.isDestroyed()) return undefined;', 'host.isDestroyed()) return older?.view.webContents.isFocused() ? older : undefined;');
    }
    const expected = observe(oracle, input);
    assert.notEqual(observe(compile(mutant), input), expected, name);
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
const quarter = n => (rand(2 * n + 1) - n) / 4;
const random = Array.from({ length: Number(countText) }, (_, i) => {
  const origin = [quarter(1000), quarter(1000)];
  return fixture(`seeded-${i}`, {
    tabs: Array.from({ length: rand(9) }, () => tab(rand(5), {
      closed: coin(8), suspended: coin(8), leased: coin(8), destroyed: coin(8),
      shown: !coin(7), focused: coin(4), covered: coin(5),
      box: coin(6) ? null : [quarter(64), quarter(64), rand(129) / 4, rand(129) / 4],
    })),
    active: coin(4), host: !coin(5), dead: coin(7), origin,
    cursor: [origin[0] + quarter(96), origin[1] + quarter(96)],
  });
});

function row(input) {
  const expected = observe(oracle, input, input.expected?.[1]);
  if (input.expected) assert.equal(Number(expected.split(' ')[0]), input.expected[0], input.name);
  const wire = [
    +input.active, +input.host, +input.dead, ...input.origin, ...input.cursor, input.tabs.length,
    ...input.tabs.flatMap(t => [
      +t.closed, +t.suspended, +t.leased, +t.destroyed, +t.shown, +t.focused, +t.covered,
      +Boolean(t.box), t.used, ...(t.box ?? [0, 0, 0, 0]),
    ]),
  ].join(' ');
  return { name: input.name, expected, wire };
}

console.log(JSON.stringify([...fixed, ...random].map(row)));
console.error(`oracle: ${fixed.length} fixed, ${random.length} seeded`);

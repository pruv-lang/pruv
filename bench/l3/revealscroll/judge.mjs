import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';

const SEED = 0xbb185bf1;
const lines = readFileSync(process.argv[2], 'utf8').split(/\r?\n/);
const ease = lines[14];
const source = lines.slice(120, 162).join('\n').replace('now: number', 'now');
assert.match(ease, /SCROLL_EASE = 0\.18/);
assert.match(source, /^function tick\(now\)/);

function compile(tick) {
  return new Function('scrolls', 'pending', `
    ${ease}
    ${lines[12]}
    const document = { hidden: false };
    const performance = { now: () => 0 };
    const reveals = new Map();
    let frame = 0, lastTick = 0;
    function start() {}
    function sweep() {}
    ${tick}
    return tick;
  `);
}
const pinned = compile(source);

const bits = new DataView(new ArrayBuffer(8));
function word(value) {
  bits.setFloat64(0, value);
  return bits.getBigUint64(0).toString(16).padStart(16, '0');
}
function number(hex) {
  bits.setBigUint64(0, BigInt(`0x${hex}`));
  return bits.getFloat64(0);
}
function adjacent(positive, offset) {
  return number((BigInt(`0x${word(positive)}`) + BigInt(offset)).toString(16));
}

function play(scenario, tick, decide) {
  const trace = [];
  const inputs = [];
  const verdicts = [];
  let activeDecision;
  class ScrollMap extends Map {
    delete(scroller) {
      trace.push(['delete', scroller.id]);
      return super.delete(scroller);
    }
  }
  const scrolls = new ScrollMap();
  const scrollers = scenario.items.map((item, id) => {
    let top = item.top;
    const entry = { last: item.last };
    const scroller = {
      id, scrollHeight: item.height, clientHeight: item.client,
      get isConnected() {
        trace.push(['connected', id]);
        return item.connected;
      },
      get scrollTop() { return top; },
      set scrollTop(requested) {
        top = Math.max(0, Math.min(requested, Math.max(0, item.height - item.client)));
        trace.push(['write', id, word(requested), word(top)]);
        verdicts[activeDecision] = `ease ${word(requested)}`;
      },
      move(next) { top = next; },
      pending: item.pending,
    };
    entry.follow = {
      active() {
        trace.push(['active', id]);
        if (item.active) {
          activeDecision = inputs.length;
          inputs.push([top, entry.last, item.height, item.client].map(word).join(' '));
        }
        return item.active;
      },
      release() {
        trace.push(['release', id, word(entry.last)]);
        verdicts[activeDecision] = 'release';
      },
      setTop(observed) {
        trace.push(['setTop', id, word(observed), word(entry.last)]);
      },
    };
    scrolls.set(scroller, entry);
    return scroller;
  });
  const pending = scroller => {
    assert.match(verdicts[activeDecision], /^ease /);
    verdicts[activeDecision] = verdicts[activeDecision].replace('ease ', 'snap ');
    trace.push(['pending', scroller.id, scroller.pending, word(scrolls.get(scroller).last)]);
    return scroller.pending;
  };
  const step = decide ? () => {
    for (const [scroller, entry] of scrolls) {
      const { follow } = entry;
      if (!scroller.isConnected || !follow.active()) {
        scrolls.delete(scroller);
        continue;
      }
      const [verdict, target] = decide(inputs.at(-1)).split(' ');
      switch (verdict) {
        case 'release':
          follow.release();
          scrolls.delete(scroller);
          break;
        case 'snap':
          scroller.scrollTop = number(target);
          follow.setTop(scroller.scrollTop);
          entry.last = scroller.scrollTop;
          if (!pending(scroller)) scrolls.delete(scroller);
          break;
        case 'ease':
          scroller.scrollTop = number(target);
          entry.last = scroller.scrollTop;
          follow.setTop(entry.last);
          break;
        default: throw new Error(`unexpected verdict ${verdict}`);
      }
    }
  } : tick(scrolls, pending);

  function frame(index) {
    step(index * 16);
    trace.push(['membership', [...scrolls].map(([scroller, entry]) => [scroller.id, word(entry.last)])]);
  }
  frame(1);
  if (scenario.move) {
    scrollers[scenario.move.id].move(scenario.move.top);
    frame(2);
  }
  return { trace, inputs, verdicts };
}

const item = (overrides = {}) => ({
  top: 0, last: 0, height: 100, client: 0, connected: true, active: true, pending: false,
  ...overrides,
});
const scenario = (name, ...items) => ({ name, items });
const fixed = [
  scenario('disconnected-and-inactive', item({ connected: false }), item({ active: false })),
  scenario('release-and-snap-both-eligible', item({ top: 3, last: 5, client: 6, height: 9 })),
  scenario('release-below', item({ last: 5, top: adjacent(4, -1) })),
  scenario('release-at', item({ last: 5, top: 4 })),
  scenario('release-above', item({ last: 5, top: adjacent(4, 1) })),
  scenario('negative-gap-pending', item({ top: 2, height: 1, pending: true })),
  scenario('zero-gap', item({ top: 1, height: 1 })),
  scenario('gap-below-one', item({ height: adjacent(1, -1) })),
  scenario('gap-at-one', item({ height: 1 })),
  scenario('gap-above-one', item({ height: adjacent(1, 1) })),
  scenario('unit-step-below', item({ height: 1 / 0.18 - 1e-9 })),
  scenario('unit-step-above', item({ height: 1 / 0.18 + 1e-9 })),
  scenario('large-gap', item({ height: 2 ** 30, client: 500, top: 100.125 })),
  { ...scenario('second-frame', item({ top: 8, height: 100 }), item({ height: 0, pending: true })),
    move: { id: 0, top: 7 } },
];

function replace(from, to) {
  assert.ok(source.includes(from), `missing mutant anchor: ${from}`);
  return source.replace(from, to);
}
const release = source.split('\n').find(line => line.includes('follow.release()'));
const snap = source.split('\n').find(line => line.includes('if (gap < 1)'));
const mutants = {
  'release-inclusive': replace('scrollTop < entry.last - 1', 'scrollTop <= entry.last - 1'),
  'snap-inclusive': replace('if (gap < 1)', 'if (gap <= 1)'),
  'release-after-snap': replace(release, '').replace(snap, snap + '\n' + release),
  'no-unit-minimum': replace('Math.max(1, gap * SCROLL_EASE)', '(gap * SCROLL_EASE)'),
};
for (const [name, mutant] of Object.entries(mutants)) {
  const tick = compile(mutant);
  const witness = fixed.find(test => JSON.stringify(play(test, tick)) !== JSON.stringify(play(test, pinned)));
  assert.ok(witness, `surviving mutant: ${name}`);
  console.log(`mutant ${name}: ${witness.name}`);
}

let state = SEED;
function random(limit) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % limit;
}
const seeded = Array.from({ length: 20_000 }, (_, i) => {
  const client = random(4000);
  const height = client + random(100_000);
  const top = i % 2 ? random(height + 16) / 8 : height - client + (random(129) - 64) / 16;
  const last = top + (random(129) - 64) / 32;
  return scenario(`seed-${i}`, item({ top, last, height, client, pending: Boolean(random(2)) }));
});
const tests = [...fixed, ...seeded];
const expected = tests.map(test => play(test, pinned));
const input = expected.flatMap(test => test.inputs);
console.log(`seed 0x${SEED.toString(16)}: ${tests.length} pinned scenarios, ${input.length} active decisions`);

for (const lane of process.argv.slice(3)) {
  const run = spawnSync(lane, { input: input.join('\n') + '\n', encoding: 'utf8', maxBuffer: 4 << 20 });
  if (run.error || run.status !== 0) throw run.error ?? new Error(run.stderr);
  const actual = run.stdout.trimEnd().split('\n');
  assert.equal(actual.length, input.length, lane);
  let index = 0;
  for (const [i, test] of tests.entries()) {
    const result = play(test, null, values => {
      assert.equal(values, input[index], `${test.name}: active decision input`);
      return actual[index++];
    });
    assert.deepEqual(result, expected[i], `${lane}: ${test.name}`);
  }
  assert.equal(index, input.length, lane);
  console.log(`${lane}: ${tests.length} full traces, ${index} decisions agree`);
}

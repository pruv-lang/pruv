import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

const [inputDir, outputDir, laneFile] = process.argv.slice(2);
const read = (name) => readFileSync(join(inputDir, name), 'utf8');
const dateKey = read('util.ts').split('\n').slice(101, 105).join('\n').replace(/^export /, '');
const original = read('date-rollover.ts')
  .replace(/^import .*;\n/m, '')
  .replace(/^export /m, '');
const delayExpression = 'Math.max(ONE_SECOND, midnight - now.getTime() + ONE_SECOND)';
assert.ok(original.includes(delayExpression));
const NativeDate = Date;
const DateLimit = 8_640_000_000_000_000;
const display = (delay) => Number.isNaN(delay) ? 'NaN' : delay;

function host(source, select) {
  let now, nextId, trace, timers, visibility, listeners;
  class ClockDate extends NativeDate {
    constructor(...args) {
      if (args.length === 0) {
        super(now);
        trace.push(['sample', now]);
      } else {
        super(...args);
      }
    }
  }

  function target(label) {
    return {
      addEventListener(event, callback) {
        const key = `${label}:${event}`;
        assert.ok(!listeners.has(key));
        listeners.set(key, callback);
        trace.push(['add', key]);
      },
      removeEventListener(event, callback) {
        const key = `${label}:${event}`;
        assert.equal(listeners.get(key), callback);
        listeners.delete(key);
        trace.push(['remove', key]);
      },
    };
  }

  const window = {
    ...target('window'),
    setTimeout(callback, delay) {
      const id = nextId++;
      trace.push(['set', id, display(delay)]);
      timers.set(id, { callback, delay });
      return id;
    },
    clearTimeout(id) {
      trace.push(['clear', id, timers.delete(id)]);
    },
  };
  const document = { ...target('document'), get visibilityState() { return visibility; } };
  const wire = runInNewContext(stripTypeScriptTypes(`${dateKey}\n${source}\nwireDateRollover`), {
    Date: ClockDate, window, document, select,
  });

  function snapshot() {
    trace.push(['pending', ...[...timers].map(([id, { delay }]) => [id, display(delay)])]);
    trace.push(['listeners', ...listeners.keys()]);
  }

  return (fixture) => {
    process.env.TZ = fixture.zone;
    now = fixture.start;
    visibility = 'visible';
    nextId = 1;
    trace = [];
    timers = new Map();
    listeners = new Map();
    const dispose = wire(() => trace.push(['render']));
    snapshot();
    for (const [operation, at] of fixture.steps) {
      if (at !== undefined) now = at;
      trace.push(['step', operation, now]);
      if (operation === 'focus') {
        listeners.get('window:focus')?.();
      } else if (operation === 'visible' || operation === 'hidden') {
        visibility = operation;
        listeners.get('document:visibilitychange')?.();
      } else if (operation === 'deliver') {
        assert.equal(timers.size, 1);
        const [id, { callback }] = timers.entries().next().value;
        timers.delete(id);
        trace.push(['deliver', id]);
        callback();
      } else {
        assert.equal(operation, 'dispose');
        dispose();
      }
      snapshot();
    }
    assert.equal(timers.size, 0);
    assert.equal(listeners.size, 0);
    return trace;
  };
}

const observe = (expression) => original.replace(
  delayExpression, `select(now, midnight, () => ${expression})`);
const pair = (now, midnight) => [now.getTime(), midnight];
const validPair = ([now, midnight]) => Number.isFinite(now) && Number.isFinite(midnight);
const utc = 'UTC';
const ny = 'America/New_York';
const ms = (iso) => NativeDate.parse(iso);
const fixtures = [
  { label: 'one-ms-new-year', zone: utc, start: ms('2025-12-31T23:59:59.999Z'),
    steps: [['deliver', ms('2026-01-01T00:00:01Z')], ['dispose']], delay: 1_001, renders: 1 },
  { label: 'normal-day', zone: utc, start: ms('2026-01-31T00:00:00Z'),
    steps: [['deliver', ms('2026-02-01T00:00:01Z')], ['dispose']], delay: 86_401_000, renders: 1 },
  { label: 'spring-forward', zone: ny, start: ms('2026-03-08T05:00:00Z'),
    steps: [['deliver', ms('2026-03-09T04:00:01Z')], ['dispose']], delay: 82_801_000, renders: 1 },
  { label: 'fall-back', zone: ny, start: ms('2026-11-01T04:00:00Z'),
    steps: [['deliver', ms('2026-11-02T05:00:01Z')], ['dispose']], delay: 90_001_000, renders: 1 },
  { label: 'delayed-delivery', zone: utc, start: ms('2026-06-30T22:00:00Z'),
    steps: [['deliver', ms('2026-07-03T12:30:00Z')], ['focus'], ['focus'], ['dispose'], ['focus']],
    delay: 7_201_000, renders: 1 },
  { label: 'hidden-wake', zone: ny, start: ms('2026-06-30T22:00:00Z'),
    steps: [['hidden'], ['focus', ms('2026-07-02T12:00:00Z')], ['visible'], ['focus'],
      ['dispose'], ['hidden'], ['visible'], ['focus']], delay: 21_601_000, renders: 1 },
  { label: 'last-in-range-midnight', zone: utc, start: DateLimit - 1,
    steps: [['dispose']], delay: 1_001, renders: 0 },
  { label: 'invalid-next-midnight', zone: utc, start: DateLimit,
    steps: [['dispose']], delay: 'NaN', renders: 0 },
];
const fixed = fixtures.length;
const seed = 0x41a0_0a72;
let random = seed;
function next(limit) {
  random ^= random << 13;
  random ^= random >>> 17;
  random ^= random << 5;
  return (random >>> 0) % limit;
}
for (let index = 0; index < 20_000; index++) {
  const start = ms('2025-01-01T00:00:00Z') + next(1000) * 86_400_000 + next(86_400_000);
  const later = start + next(4 * 86_400_000);
  const steps = next(2) === 0
    ? [['deliver', later + 26 * 3_600_000], ['focus'], ['dispose']]
    : [['hidden'], ['focus', later], ['visible'], ['dispose'], ['focus']];
  fixtures.push({ label: `seeded-${index}`, zone: next(2) === 0 ? utc : ny, start, steps });
}

const rows = [];
const expected = [];
let fallbacks = 0;
const base = host(observe(delayExpression), (now, midnight, fallback) => {
  const inputs = pair(now, midnight);
  const delay = fallback();
  if (validPair(inputs)) {
    rows.push(inputs);
    expected.push(BigInt(delay));
  } else {
    fallbacks++;
  }
  return delay;
});
const references = fixtures.map((fixture) => {
  const trace = base(fixture);
  if (fixture.delay !== undefined) {
    assert.equal(trace.find(([event]) => event === 'set')[2], fixture.delay, fixture.label);
    assert.equal(trace.filter(([event]) => event === 'render').length, fixture.renders, fixture.label);
  }
  if (fixture.label === 'hidden-wake') {
    const resume = trace.findIndex(([event, action]) => event === 'step' && action === 'visible');
    assert.equal(trace.slice(0, resume).filter(([event]) => event === 'set').length, 1);
    assert.equal(trace.slice(0, resume).filter(([event]) => event === 'clear').length, 0);
  }
  return trace;
});
assert.equal(fallbacks, 1);
const hostPairs = rows.length;

if (laneFile) {
  let row = 0;
  let invalid = 0;
  const delays = readFileSync(laneFile, 'utf8').trimEnd().split('\n').map(BigInt);
  const lane = host(observe(delayExpression), (now, midnight, fallback) => {
    const inputs = pair(now, midnight);
    if (!validPair(inputs)) {
      invalid++;
      return fallback();
    }
    assert.deepEqual(inputs, rows[row], `schedule ${row + 1}`);
    const result = Number(delays[row++]);
    assert.ok(Number.isSafeInteger(result));
    return result;
  });
  for (const [index, fixture] of fixtures.entries()) {
    assert.deepEqual(lane(fixture), references[index], fixture.label);
  }
  assert.equal(row, hostPairs);
  assert.equal(invalid, fallbacks);
  console.log(`PASS lifecycle replay: ${fixtures.length} complete traces, ${hostPairs} native delays, ${fallbacks} fallback`);
} else {
  for (const [name, source] of [
    ['fixed-day', original.replace(delayExpression, '86_401_000')],
    ['missing-grace', original.replace(delayExpression, 'Math.max(ONE_SECOND, midnight - now.getTime())')],
    ['hidden-wake', original.replace("if (document.visibilityState === 'hidden') return;", '')],
  ]) {
    assert.notEqual(source, original);
    const mutant = host(source);
    let witness;
    for (const [index, fixture] of fixtures.slice(0, fixed).entries()) {
      if (JSON.stringify(mutant(fixture)) !== JSON.stringify(references[index])) {
        witness = fixture.label;
        break;
      }
    }
    assert.ok(witness, `mutant survived: ${name}`);
    console.log(`MUTANT ${name}: ${witness}`);
  }
  // Exact integer contract for scalar-only inputs outside any local-midnight span.
  const scalar = [[0, 0], [1, 0], [0, 1], [DateLimit, -DateLimit],
    [-DateLimit, DateLimit], [-DateLimit + 1, DateLimit],
    [DateLimit - 1, DateLimit], [-DateLimit, -DateLimit]];
  for (const [now, midnight] of scalar) {
    rows.push([now, midnight]);
    const difference = BigInt(midnight) - BigInt(now);
    expected.push((difference > 0n ? difference : 0n) + 1000n);
  }
  writeFileSync(join(outputDir, 'input.txt'), rows.map((values) => values.join(' ')).join('\n') + '\n');
  writeFileSync(join(outputDir, 'expected.txt'), expected.join('\n') + '\n');
  console.log(`FIXTURES fixed=${fixed} seeded=20000 seed=0x${seed.toString(16)} host_pairs=${hostPairs} scalar_only=${scalar.length} fallback=${fallbacks}`);
}

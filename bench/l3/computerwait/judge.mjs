import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const source = readFileSync(process.argv[2], 'utf8').split('\n').slice(8, 20).join('\n')
  .replace('limit: number, context: HandlerContext | undefined): number', 'limit, context)');

function compile(code) {
  return new Function('Date', code + '\nreturn {waitWithin, OPEN_WAIT_MS, SWITCH_WAIT_MS};');
}

const pinned = compile(source);
const mutants = new Map([
  ['omit-margin', compile(source.replace(' - ANSWER_MARGIN_MS', ''))],
  ['negative-budget', compile(source.replace('Math.max(0, Math.min(limit, context.deadline - Date.now() - ANSWER_MARGIN_MS))', 'Math.min(limit, context.deadline - Date.now() - ANSWER_MARGIN_MS)'))],
  ['omit-cap', compile(source.replace('Math.min(limit, context.deadline - Date.now() - ANSWER_MARGIN_MS)', 'context.deadline - Date.now() - ANSWER_MARGIN_MS'))],
]);
const bitsBuffer = new DataView(new ArrayBuffer(8));
function bits(number) {
  if (number === undefined) return '-';
  bitsBuffer.setFloat64(0, number);
  return bitsBuffer.getBigUint64(0).toString(16).padStart(16, '0');
}

const consumers = ['SWITCH_WAIT_MS', 'OPEN_WAIT_MS'];
const epoch = 1796980000000;
const cases = [];
for (const consumer of consumers) {
  cases.push(['absent-context', consumer, undefined, epoch, 7000]);
  cases.push(['absent-deadline', consumer, {}, epoch, 7000]);
  for (const [offset, expected] of [
    [-1, 0], [0, 0], [1499, 0], [1500, 0], [1501, 1],
    [8499, 6999], [8500, 7000], [8501, 7000],
    [1499.75, 0], [1500.25, 0.25], [8499.75, 6999.75], [8500.25, 7000],
  ]) {
    cases.push(['relative-' + offset, consumer, { deadline: epoch + offset }, epoch, expected]);
  }
  cases.push(['far-expired', consumer, { deadline: 0 }, 8640000000000000, 0]);
  cases.push(['far-future', consumer, { deadline: 8640000000010000 }, -8640000000000000, 7000]);
}

const fixed = cases.length;
let seed = 0x234fa291;
function random() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}

for (let index = 0; index < 20000; index++) {
  const now = epoch + random();
  const mode = random() % 16;
  const quarter = mode < 9 ? 0 : (random() % 4) / 4;
  const offset = (random() % 16000) - 3500 + quarter;
  const context = mode === 0 ? undefined : mode === 1 ? {} : { deadline: now + offset };
  cases.push(['seed-' + index, consumers[index % 2], context, now]);
}

function evaluate(make, consumer, context, now) {
  let reads = 0;
  const fn = make({ now() { reads++; return now; } });
  assert.equal(fn[consumer], 7000);
  const result = fn.waitWithin(fn[consumer], context);
  return [result, reads];
}

const out = [];
const killed = {};
for (const [name, consumer, context, now, expected] of cases) {
  const [result, reads] = evaluate(pinned, consumer, context, now);
  assert.equal(reads, context?.deadline === undefined ? 0 : 1, name);
  if (expected !== undefined) assert.equal(result, expected, name);
  for (const [label, mutant] of mutants) {
    if (label in killed) continue;
    const [changed, count] = evaluate(mutant, consumer, context, now);
    if (!Object.is(result, changed) || reads !== count) killed[label] = consumer + '/' + name;
  }
  out.push([consumer + '/' + name, bits(context?.deadline), bits(now), bits(result), reads].join(' '));
}
assert.equal(Object.keys(killed).length, mutants.size);
console.error(JSON.stringify({ seed: '0x234fa291', fixed, seeded: cases.length - fixed, killed }));
console.log(out.join('\n'));

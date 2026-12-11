import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, seed, count] = process.argv.slice(2);
function verified(path, expected) {
  const bytes = copy
    ? readFileSync(join(copy, path))
    : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'),
      'show', `fc7754176:${path}`]);
  if (createHash('sha256').update(bytes).digest('hex') !== expected) {
    throw new Error(`Whole-file hash mismatch: ${path}`);
  }
  return bytes.toString('utf8').split('\n');
}
const chip = verified('src/renderer/budget-size-chip.ts',
  'a2122b5d407943aaa38fdb047bc635cd3b0e2967fc84e026060a4ec806bab646');
const budget = verified('src/shared/request-budget.ts',
  '99c434d1dcaea10c3a639fdb901accb60222529b98a0e68feb85d593c90ceae2');
const schedule = verified('src/shared/schedule-lists.ts',
  '1f66cced9945e2129639db4b29095a2b66d5a55e70d94e77057f02e7c6a14874');
const cut = (lines, first, last = first) => lines.slice(first - 1, last).join('\n');
const orderedKeys = ['timeMinutes', 'delegations', 'commands', 'reviews', 'checks'];
function t(key, values) {
  if (key === 'budget.size.unchanged' && values === undefined) return [1];
  if (key === 'budget.size.detail' && Object.keys(values).join() === 'minutes,delegations,commands,reviews,checks') {
    const { minutes, delegations, commands, reviews, checks } = values;
    return [2, minutes, delegations, commands, reviews, checks];
  }
  throw new Error(`Unexpected translation call: ${key} ${JSON.stringify(values)}`);
}
const source = [
  cut(schedule, 35, 40).replaceAll('export const', 'const'),
  cut(budget, 23, 26).replaceAll('export const', 'const'),
  cut(chip, 19),
  cut(chip, 25, 27),
  cut(chip, 30, 34),
  cut(chip, 37, 49),
].join('\n');
const { BUDGET_SIZES: sizes, LIMIT_KEYS: keys, DEFAULT_BUDGET: defaults,
  BUDGET_UNIT_MIN: min, BUDGET_UNIT_MAX: max, openBudget, rowDetail } =
  new Function('t', stripTypeScriptTypes(source) +
    '\nreturn { BUDGET_SIZES, LIMIT_KEYS, DEFAULT_BUDGET, BUDGET_UNIT_MIN, BUDGET_UNIT_MAX, openBudget, rowDetail };')(t);
if (keys.join() !== orderedKeys.join() || sizes.join() !== '1,2,4,8,unlimited') {
  throw new Error('Wire ordering differs from the pinned source');
}

const values = limits => keys.map(key => limits[key]);
const limits = fields => Object.freeze(Object.fromEntries(keys.map((key, i) => [key, fields[i]])));
let state = Number(seed) >>> 0;
function rand(n) {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const cases = [];
function check(name, size, status, unitFields, openFields, want) {
  const unit = limits(unitFields);
  const existing = limits(openFields);
  const session = status === 'absent' ? null : Object.freeze({ budget: Object.freeze({
    state: status === 'halted' ? 'halted' : 'open',
    unlimited: status === 'unlimited' || status === 'halted',
    limits: existing,
  }) });
  const open = openBudget(session);
  if (Boolean(open) !== (status === 'limited' || status === 'unlimited')) throw new Error(name);
  const actual = rowDetail(size, unit, open);
  const expected = actual === '' ? [0] : actual;
  if (want && expected.join() !== want.join()) throw new Error(`${name}: expected ${want}, got ${expected}`);
  if (values(unit).join() !== unitFields.join() || values(existing).join() !== openFields.join()) {
    throw new Error(`${name}: input limits changed`);
  }
  // Preserve the unused raw unlimited flag for halted budgets to exercise the presence gate.
  cases.push({ name, wire: [size === 'unlimited' ? 0 : size, Number(Boolean(open)),
    Number(Boolean(session?.budget.unlimited)), ...unitFields, ...openFields].join(' '), expected: expected.join(' ') });
}

const base = values(defaults);
const scaled = size => base.map(value => value * size);
for (const status of ['absent', 'halted', 'limited', 'unlimited']) {
  for (const size of sizes) {
    const want = status === 'unlimited' || (status === 'limited' && size === 1)
      ? [1] : size === 'unlimited' ? [0] : [2, ...scaled(size)];
    check(`${status}-${size}`, size, status, base, values(min), want);
  }
}
for (const size of [2, 4, 8]) {
  const bounds = scaled(size);
  check(`all-equal-${size}`, size, 'limited', base, bounds, [1]);
  for (let raised = 0; raised < keys.length; raised++) {
    const open = bounds.map((value, i) => i === raised ? value - 1 : value);
    check(`raise-only-${keys[raised]}-${size}`, size, 'limited', base, open, [2, ...bounds]);
  }
  check(`mixed-${size}`, size, 'limited', base, bounds.map((value, i) => value + i - 2),
    [2, ...bounds.map((value, i) => value + Math.max(0, i - 2))]);
}
check('maximum-unit', 8, 'absent', values(max), values(min), [2, ...values(max).map(value => value * 8)]);
check('safe-integer-existing', 8, 'limited', base,
  [Number.MAX_SAFE_INTEGER, 1, 1, 1, 1], [2, Number.MAX_SAFE_INTEGER, ...scaled(8).slice(1)]);
const fixed = cases.length;
for (let i = 0; i < Number(count); i++) {
  const status = ['absent', 'halted', 'limited', 'unlimited'][i % 4];
  const size = sizes[Math.floor(i / 4) % sizes.length];
  const unit = keys.map(key => min[key] + rand(max[key] - min[key] + 1));
  const open = unit.map((value, at) => {
    const edge = value * (size === 'unlimited' ? 1 : size);
    return [Math.max(min[keys[at]], edge - 1), edge, edge + 1,
      min[keys[at]] + rand(max[keys[at]] * 16 - min[keys[at]] + 1), Number.MAX_SAFE_INTEGER][rand(5)];
  });
  check(`seeded-${i}`, size, status, unit, open);
}
console.error(`oracle: ${fixed} fixed + ${cases.length - fixed} seeded (seed ${seed}); hashes 3/3; limits unchanged`);
process.stdout.write(JSON.stringify(cases));

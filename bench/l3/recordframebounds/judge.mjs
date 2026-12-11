import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';

const SEED = 0xa81b4d39;
const lines = readFileSync(process.argv[2], 'utf8').split(/\r?\n/);
const duplicateSource = lines.slice(82, 84).join('\n')
  .replaceAll(': Rectangle | null', '').replace(': boolean', '');
const visibleSource = lines.slice(140, 144).join('\n');
const roundingSource = lines.slice(137, 140).join('\n');
assert.match(duplicateSource, /const sameRect =/);
assert.match(visibleSource, /screen\.getAllDisplays\(\)\.some/);
assert.match(roundingSource, /Math\.round\(rect\.width\)/);
const duplicates = src => new Function(`${src}\nreturn sameRect;`)();
const visibility = src => new Function('next', 'screen', `${src}\nreturn Boolean(visible);`);
const rounded = new Function('rect', `${roundingSource}\nreturn next;`);
const same = duplicates(duplicateSource);
const visible = visibility(visibleSource);
const screen = bounds => ({ getAllDisplays: () => bounds.map(b => ({ bounds: b })) });
const rect = (x, y, width, height) => ({ x, y, width, height });
const shelf = rect(-100, -30, 80, 60);
const edge = rect(-20, -10, 10, 20);
const inside = rect(-90, -15, 5, 9);
const min = -2147483648;
const max = 2147483647;
const fixed = [
  ['two absent', null, null, [], [false, false]],
  ['only previous', inside, null, [shelf], [false, false]],
  ['only target', null, inside, [shelf], [false, true, true]],
  ['identical with empty displays', inside, inside, [], [true, false]],
  ['different x', { ...inside, x: inside.x + 1 }, inside, [shelf], [false, true, true]],
  ['different y', { ...inside, y: inside.y + 1 }, inside, [shelf], [false, true, true]],
  ['different width', { ...inside, width: inside.width + 1 }, inside, [shelf], [false, true, true]],
  ['different height', { ...inside, height: inside.height + 1 }, inside, [shelf], [false, true, true]],
  ['touching right', edge, edge, [shelf], [true, false, false]],
  ['touching left', null, rect(-108, 0, 8, 1), [shelf], [false, false, false]],
  ['touching above', null, rect(-90, -31, 1, 1), [shelf], [false, false, false]],
  ['touching below', null, rect(-90, 30, 1, 1), [shelf], [false, false, false]],
  ['touching corner', null, rect(-20, 30, 3, 4), [shelf], [false, false, false]],
  ['one pixel overlap', null, rect(-21, 29, 4, 5), [shelf], [false, true, true]],
  ['second display intersects', null, inside, [edge, shelf], [false, true, false, true]],
  ['first display intersects', null, inside, [shelf, edge], [false, true, true, false]],
  ['contained display', null, shelf, [inside], [false, true, true]],
  ['rounded zero point inside', null, rounded(rect(-60.1, 1.1, 0.1, 0.2)), [shelf], [false, true, true]],
  ['rounded zero on edge', null, rounded(rect(-20.1, 1.1, 0.1, 0.2)), [shelf], [false, false, false]],
  ['wide positive edge', null, rect(max, 0, 1, 1), [rect(max - 1, 0, max, 1)], [false, true, true]],
  ['wide negative edge', null, rect(min, 0, min, 1), [rect(min + 1, 0, max, 1)], [false, false, false]],
  ['positive x, disjoint y', null, rect(-85, 80, 10, 10), [shelf], [false, false, false]],
];

function judge([, previous, target, displays], equal = same, intersects = visible) {
  return [
    equal(previous, target),
    intersects(target, screen(displays)),
    ...(target ? displays.map(bounds => intersects(target, screen([bounds]))) : []),
  ];
}

for (const test of fixed) assert.deepEqual(judge(test), test[4], test[0]);

const replace = (source, a, b) => {
  assert.ok(source.includes(a), `missing mutation anchor ${a}`);
  return source.replace(a, b);
};
function kill(name, mutant) {
  const witness = fixed.find(test => String(mutant(test)) !== String(test[4]));
  assert.ok(witness, `mutant survives: ${name}`);
  console.log(`MUTANT ${name} killed by ${witness[0]}`);
}
kill('null-equals-null', test => judge(test, duplicates(replace(duplicateSource, '!!a &&',
  '(!a && !b) || !!a &&'))));
for (const field of ['x', 'y', 'width', 'height']) {
  kill(`omitted-${field}`, test => judge(test, duplicates(replace(duplicateSource,
    ` && a.${field} === b.${field}`, ''))));
}
kill('swapped-axes', test => judge(test, same, visibility(replace(visibleSource,
  'next.x < b.x + b.width', 'next.x < b.y + b.height'))));
kill('inclusive-boundary', test => judge(test, same,
  visibility(visibleSource.replaceAll(' < ', ' <= ').replaceAll(' > ', ' >= '))));

let state = SEED;
function random(limit) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % limit;
}
const i32 = () => (random(2 ** 32) | 0);
const seeded = Array.from({ length: 20_000 }, (_, i) => {
  const wide = i % 17 === 0;
  const display = () => wide ? rect(i32(), i32(), i32(), i32())
    : rect(random(4001) - 2000, random(3001) - 1500, random(2550) + 1, random(1800) + 1);
  const displays = Array.from({ length: random(6) }, display);
  const first = displays[0];
  const target = i % 19 === 0 ? null
    : first && !wide && i % 3 === 0
      ? rect(first.x + first.width - random(3), first.y + random(first.height), random(18), random(18))
      : display();
  const previous = i % 5 === 0 ? target : i % 3 === 0 ? null : display();
  return [i, previous, target, displays];
});
const fixtures = [...fixed, ...seeded];
const expected = fixtures.map(test => judge(test).join(','));
const pack = r => r ? [r.x, r.y, r.width, r.height].join(',') : '';
const packets = fixtures.map(([, previous, target, displays]) =>
  [previous, target, ...displays].map(pack).join('|')).join('\n') + '\n';

for (const runner of process.argv.slice(3)) {
  const partial = runner.startsWith('intersection:');
  const executable = partial ? runner.slice('intersection:'.length) : runner;
  const result = spawnSync(executable, { input: packets, encoding: 'utf8', maxBuffer: 4 * 1024 * 1024 });
  assert.ifError(result.error);
  assert.equal(result.status, 0, result.stderr);
  const actual = result.stdout.trimEnd().split('\n');
  assert.equal(actual.length, expected.length, runner);
  for (let i = 0; i < expected.length; i++) {
    const output = partial ? expected[i].slice(expected[i].indexOf(',') + 1) : expected[i];
    assert.equal(actual[i], output, `${runner}: ${fixtures[i][0]}`);
  }
  console.log(`PASS ${runner}: ${fixed.length} fixed + ${seeded.length} seeded, seed 0x${SEED.toString(16)}`);
}

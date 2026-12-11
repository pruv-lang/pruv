import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const revision = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const path = 'src/renderer/pane-sets-overview.ts';
const digest = 'b938ba66f283751e420cd1f95ba8b961b978a23092bd5dcb1fbf403b8eb8cacb';
const [mode, root, countText, seedText, ...runners] = process.argv.slice(2);
assert.ok(mode === 'git' || mode === 'copy');
const blob = mode === 'git'
  ? execFileSync('git', ['-C', root, 'show', `${revision}:${path}`])
  : readFileSync(join(root, path));
assert.equal(createHash('sha256').update(blob).digest('hex'), digest);
const lines = blob.toString('utf8').split('\n');
const source = [...lines.slice(126, 145), ...lines.slice(240, 267)].join('\n');
function replace(source, target, change) {
  assert.ok(target && source.split(target).length === 2);
  return source.replace(target, change);
}
const bridged = replace(source, lines[137], '  const at = selectIndex(rows.length, index);');
const clamp = (rows, requested) => Math.max(0, Math.min(rows - 1, requested));

function factory(body) {
  const js = stripTypeScriptTypes(body);
  return new Function('env', `const { open, document, ITEM, isContextMenuOpen, selectIndex } = env;
    ${js}\nreturn { select, onKey };`);
}
const original = factory(source);
const translated = factory(bridged);
const withoutScroll = factory(replace(bridged, lines[143], `  if (focus) ${lines[143].trim()}`));

const direct = (index, focus) => ({ index, focus });
const key = (key, shiftKey = false) => ({ key, shiftKey });
const fixed = [
  { name: 'empty', n: 0, steps: [direct(0), key('ArrowDown'), key('End')] },
  { name: 'singleton', n: 1, steps: [direct(-1), direct(1), key('Home'), key('End')] },
  { name: 'adjacent', n: 4, selected: 1, steps: [key('ArrowDown'), key('ArrowUp')] },
  { name: 'below-start', n: 4, steps: [direct(-10), key('ArrowUp'), key('Tab', true)] },
  { name: 'above-end', n: 4, steps: [direct(10)] },
  { name: 'past-last', n: 4, selected: 3, steps: [key('ArrowDown'), key('Tab')] },
  { name: 'without-focus', n: 4, selected: 2, stale: [0, 2, 3], steps: [direct(1, false)] },
  { name: 'stale-selection', n: 4, selected: 1, stale: [0, 1, 3], steps: [direct(2)] },
  { name: 'key-sequence', n: 4, steps: [
    key('End'), key('ArrowDown'), key('Tab'), key('Tab', true), key('ArrowUp'),
    key('Home'), key('ArrowUp'), key('Tab'), key('ArrowDown'), key('End'),
  ] },
];
const maxRows = 2 ** 32 - 1;
const maxRequest = Number.MAX_SAFE_INTEGER;
const boundary = [
  [1, -maxRequest], [1, maxRequest],
  [maxRows, -maxRequest], [maxRows, -1], [maxRows, 0],
  [maxRows, maxRows - 2], [maxRows, maxRows - 1], [maxRows, maxRows],
  [maxRows, maxRequest],
];

const seed = Number(seedText);
let state = seed;
function random() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
const keys = [key('ArrowDown'), key('ArrowUp'), key('Tab'), key('Tab', true), key('Home'), key('End')];
const generated = Array.from({ length: Number(countText) }, (_, i) => {
  const n = i % 97 === 0 ? 0 : 1 + random() % 9;
  const steps = [direct(random() % (n + 5) - 2, Boolean(random() % 2)),
    keys[random() % keys.length], keys[random() % keys.length]];
  return { name: `seed-${i}`, n, selected: random() % (n + 1),
    stale: [random() % (n + 1), random() % (n + 1)], steps };
});
const cases = [...fixed, ...generated];

function drive(make, test, selectIndex = clamp) {
  const trace = [];
  const pictures = [];
  const stale = new Set(test.stale ?? []);
  let writes = 0;
  const rows = Array.from({ length: test.n }, (_, row) => {
    let tabIndex = row === test.selected ? 0 : -1;
    let selected = stale.has(row);
    return {
      get tabIndex() { return tabIndex; },
      set tabIndex(value) {
        writes++;
        tabIndex = value;
        trace.push(['tabIndex', row, value]);
      },
      get selected() { return selected; },
      classList: {
        toggle(name, value) {
          assert.equal(name, 'is-selected');
          selected = value;
          trace.push(['class', row, name, value]);
          return value;
        },
      },
      focus: options => trace.push(['focus', row, options]),
      scrollIntoView: options => trace.push(['scroll', row, options]),
    };
  });
  const ITEM = '.pane-sets-item';
  const activeElement = {};
  const subject = make({
    ITEM, document: { activeElement }, isContextMenuOpen: () => false, selectIndex,
    open: { root: {
      contains: element => element === activeElement,
      querySelectorAll: selector => { assert.equal(selector, ITEM); return rows; },
    } },
  });
  for (const step of test.steps) {
    if ('key' in step) {
      subject.onKey({ ...step, code: '',
        preventDefault: () => trace.push(['preventDefault']),
        stopPropagation: () => trace.push(['stopPropagation']),
      });
    } else {
      subject.select(step.index, step.focus);
    }
    pictures.push(rows.map(row => [row.tabIndex, row.selected]));
  }
  return { trace, pictures, writes };
}

const expected = cases.map(test => drive(original, test));
const byName = new Map(fixed.map((test, i) => [test.name, expected[i]]));
assert.deepEqual(byName.get('empty').pictures, [[], [], []]);
assert.deepEqual(byName.get('past-last').pictures, [
  [[-1, false], [-1, false], [-1, false], [0, true]],
  [[-1, false], [-1, false], [-1, false], [0, true]],
]);
assert.deepEqual(byName.get('key-sequence').pictures.map(rows => rows.findIndex(([tab]) => tab === 0)),
  [3, 3, 3, 2, 1, 0, 0, 1, 2, 3]);
assert.deepEqual(byName.get('without-focus').trace.slice(-1), [['scroll', 1, { block: 'nearest' }]]);
assert.ok(!byName.get('without-focus').trace.some(([kind]) => kind === 'focus'));
assert.deepEqual(byName.get('adjacent').trace.slice(-2),
  [['focus', 1, { preventScroll: true }], ['scroll', 1, { block: 'nearest' }]]);
let visits = 0;
const pairs = [...boundary];
for (const [i, test] of cases.entries()) {
  assert.deepEqual(drive(translated, test, (rows, index) => {
    pairs.push([rows, index]);
    return clamp(rows, index);
  }), expected[i], test.name);
  const expectedVisits = test.n * test.steps.length;
  assert.equal(expected[i].writes, expectedVisits, test.name);
  visits += expectedVisits;
}

const input = pairs.map(([rows, index]) => `${rows} ${index}\n`).join('');
for (const runner of runners) {
  const output = execFileSync(runner, { input, encoding: 'utf8', maxBuffer: 8 << 20 })
    .trimEnd().split('\n');
  assert.equal(output.length, pairs.length);
  const results = output.map((line, i) => {
    const selected = line.split(' ').map(Number);
    const want = clamp(...pairs[i]);
    assert.deepEqual(selected, [want, want], `scalar ${pairs[i]}`);
    return selected;
  });
  for (const [column, lane] of ['hand', 'port'].entries()) {
    let cursor = boundary.length;
    for (const [i, test] of cases.entries()) {
      const actual = drive(translated, test, (rows, index) => {
        assert.deepEqual([rows, index], pairs[cursor], `scalar inputs for ${test.name}`);
        return results[cursor++][column];
      });
      assert.deepEqual(actual, expected[i], `${lane} ${test.name}`);
    }
    assert.equal(cursor, pairs.length);
  }
}

for (const [mutant, name, make, selector] of [
  ['wrap-end', 'past-last', translated, (rows, index) => index >= rows ? 0 : clamp(rows, index)],
  ['penultimate-on-overshoot', 'above-end', translated,
    (rows, index) => index >= rows ? clamp(rows, rows - 2) : clamp(rows, index)],
  ['skip-scroll-without-focus', 'without-focus', withoutScroll, clamp],
]) {
  const test = fixed.find(entry => entry.name === name);
  assert.notDeepEqual(drive(make, test, selector), byName.get(name), mutant);
  console.log(`killed ${mutant} at ${name}`);
}

console.log(`${mode} ${revision}:${path} SHA-256 ${digest}; seed 0x${seed.toString(16)}; ` +
  `${fixed.length} fixed + ${generated.length} generated DOM scenarios; ` +
  `${pairs.length} scalar calls including ${boundary.length} scalar-only boundaries; ` +
  `${visits} host row visits; ${runners.length} compiled lanes`);

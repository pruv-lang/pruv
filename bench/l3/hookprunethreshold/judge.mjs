import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [sourcePath, countText] = process.argv.slice(2);
const pinned = readFileSync(sourcePath, 'utf8');
const expression = pinned.split('\n')[17].match(/^\s*pruneAt = (.*);$/)[1];
const threshold = vm.runInNewContext(`(refs) => ${expression}`);

function observe(source, survivors) {
  let derefs = 0;
  class ControlledWeakRef {
    constructor(element) { this.element = element; }
    deref() {
      derefs++;
      return this.element.alive ? this.element : undefined;
    }
  }

  const makeHooks = vm.runInNewContext(stripTypeScriptTypes(
    source.replace('export function elementHooks', 'function elementHooks') + '\nelementHooks;',
  ), { WeakRef: ControlledWeakRef });
  const hooks = makeHooks();
  const elements = Array.from({ length: 65 }, (_, i) => ({
    alive: i < survivors,
    isConnected: i !== 1,
  }));
  const hookCalls = [];
  const count = (operation) => {
    const before = derefs;
    operation();
    return derefs - before;
  };

  const first = elements.map((element, i) =>
    count(() => hooks.add(element, () => hookCalls.push(i))));
  const run = count(() => hooks.run());
  const connectedCalls = hookCalls.splice(0);
  const duplicate = count(() => hooks.add(elements[0], () => hookCalls.push('duplicate')));
  elements[1].isConnected = true;
  const reconnectedRun = count(() => hooks.run());
  const reconnectedCalls = hookCalls.splice(0);

  let next = null;
  for (let size = survivors + 1; size <= 132; size++) {
    const reads = count(() => hooks.add({ alive: true, isConnected: true }, () => {}));
    if (reads !== 0) {
      next = { size, reads };
      break;
    }
  }
  return { first, run, connectedCalls, duplicate, reconnectedRun, reconnectedCalls, next };
}

for (const [survivors, nextSize] of [[31, 65], [32, 65], [33, 67]]) {
  const actual = observe(pinned, survivors);
  const live = Array.from({ length: survivors }, (_, i) => i);
  assert.deepEqual(actual.first, [...Array(64).fill(0), 65]);
  assert.equal(actual.run, survivors);
  assert.deepEqual(actual.connectedCalls, live.filter((i) => i !== 1));
  assert.equal(actual.duplicate, 0);
  assert.equal(actual.reconnectedRun, survivors);
  assert.deepEqual(actual.reconnectedCalls, [0, 'duplicate', ...live.slice(1)]);
  assert.deepEqual(actual.next, { size: nextSize, reads: nextSize });
  console.error(`ADAPTER survivors=${survivors} first=65 next=${nextSize} duplicate=0 run=${actual.run}`);
}

function mutate(before, after) {
  assert(pinned.includes(before));
  return pinned.replace(before, after);
}

const inclusive = mutate('refs.size > pruneAt', 'refs.size >= pruneAt');
assert.equal(observe(inclusive, 31).first[63], 64);
console.error('KILLED inclusive scan: insertion 64');

const premature = mutate(
  'for (const ref of Array.from(refs)) if (!ref.deref()) refs.delete(ref);\n        pruneAt = ' + expression + ';',
  'pruneAt = ' + expression + ';\n        for (const ref of Array.from(refs)) if (!ref.deref()) refs.delete(ref);',
);
assert.deepEqual(observe(premature, 31).next, { size: 131, reads: 131 });
console.error('KILLED pre-prune count: next scan at 131 instead of 65');

const floorless = mutate(expression, 'refs.size * 2');
assert.deepEqual(observe(floorless, 31).next, { size: 63, reads: 63 });
console.error('KILLED dropped floor: next scan at 63 instead of 65');

const cap = Math.floor(Number.MAX_SAFE_INTEGER / 2);
const fixed = [
  [0, 64], [1, 64], [30, 64], [31, 64], [32, 64], [33, 66], [34, 68], [65, 130],
  [2 ** 31, 2 ** 32], [2 ** 32, 2 ** 33], [cap - 1, 9007199254740988], [cap, 9007199254740990],
];
for (const [live, expected] of fixed) assert.equal(threshold({ size: live }), expected);

let state = 0x0ad4e529;
function random() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
function emit(live) {
  const result = threshold({ size: live });
  assert(Number.isSafeInteger(result));
  process.stdout.write(`${live}\t${result}\n`);
}
for (const [live] of fixed) emit(live);
for (let i = 0; i < Number(countText); i++) {
  if (i % 3 === 0) emit(random() % 70);
  else if (i % 3 === 1) emit(cap - (random() % 65536));
  else emit((random() & 0xfffff) * 2 ** 32 + random());
}
console.error(`CASES fixed=${fixed.length} random=${countText} seed=0x0ad4e529`);

import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const source = readFileSync(process.argv[2], 'utf8');
const declaration = source.match(/^function remainText\(tabId: string\): string \| undefined \{[\s\S]*?^\}/m)?.[0];
if (!declaration) throw new Error('Pinned declaration is missing');
const js = declaration.replace('(tabId: string): string | undefined', '(tabId)');

const key = 'browser.giveBack.';
const TAB = 'synthetic-tab';
function simulate(program) {
  let deadline, now, trace;
  const t = (name, args) => {
    trace.push(args === undefined ? [name] : [name, args]);
    return args === undefined ? name : `${name}:${JSON.stringify(args)}`;
  };
  const implementation = vm.runInNewContext(`(${program})`, {
    lookup(id) {
      if (id !== TAB) throw new Error(`Unexpected lookup: ${id}`);
      return deadline === null ? undefined : { giveBackAt: deadline };
    },
    Date: { now: () => now },
    t,
  });
  return (at, clock) => {
    deadline = at;
    now = clock;
    trace = [];
    const text = implementation(TAB);
    return [text ?? null, trace];
  };
}

function mutant(before, after) {
  if (!js.includes(before)) throw new Error(`Mutant anchor is missing: ${before}`);
  return simulate(js.replace(before, after));
}

const oracle = simulate(js);
const mutants = new Map([
  ['floor-rounding', mutant('Math.ceil(ms / 1000)', 'Math.floor(ms / 1000)')],
  ['strict-expiration', mutant('ms <= 0', 'ms < 0')],
  ['unrounded-minute', mutant('m > 0 ?', 'ms >= 60000 ?')],
]);

const maxDate = 8640000000000000;
const epoch = 1796990400000;
const fixed = [
  ['missing', null, epoch, []],
  ['stale', epoch - 1, epoch, [[key + 'soon']]],
  ['due', epoch, epoch, [[key + 'soon']]],
  ...[1, 999, 1000, 1001, 59000, 59001, 60000, 60001, 120000].map(ms => [`delta-${ms}`, epoch + ms, epoch]),
  ['origin-zero', maxDate, 0],
  ['origin-max', 0, maxDate],
  ['near-max-edge', maxDate, maxDate - 59001],
  ['far-just-under', maxDate - 1, 0],
  ['far-just-over', maxDate, 999],
];
const cases = [...fixed];
let state = 0xa4839f31;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}

function origin() {
  return ((next() % (1 << 22)) * (2 ** 31) + (next() >>> 1)) % (maxDate + 1);
}

for (let i = 0; i < 20000; i++) {
  const now = origin();
  let at;
  switch (i % 5) {
    case 0: at = null; break;
    case 1: at = Math.max(0, now - (next() % 120001)); break;
    case 2: at = now; break;
    case 3: at = Math.min(maxDate, now + 1 + (next() % 180000)); break;
    case 4: at = origin(); break;
  }
  cases.push([`seed-${i}`, at, now]);
}

const witnesses = new Map();
for (const [name, at, now, expectedTrace] of cases) {
  const output = oracle(at, now);
  const serialized = JSON.stringify(output);
  if (expectedTrace !== undefined && JSON.stringify(output[1]) !== JSON.stringify(expectedTrace)) {
    throw new Error(`${name}: unexpected fixed translation trace ${serialized}`);
  }
  if (name === 'delta-59001') {
    const inner = [key + 'minSec', { m: 1, s: 0 }];
    const outer = [key + 'in', { time: `${key}minSec:{"m":1,"s":0}` }];
    if (JSON.stringify(output[1]) !== JSON.stringify([inner, outer])) {
      throw new Error(`Rounding at the minute boundary: ${serialized}`);
    }
  }
  for (const [kind, mutated] of mutants) {
    if (!witnesses.has(kind) && JSON.stringify(mutated(at, now)) !== serialized) {
      witnesses.set(kind, name);
    }
  }
  console.log(JSON.stringify([name, at, now, output]));
}
for (const kind of mutants.keys()) {
  if (!witnesses.has(kind)) throw new Error(`Surviving mutant: ${kind}`);
  console.error(`MUTANT ${kind}: ${witnesses.get(kind)}`);
}

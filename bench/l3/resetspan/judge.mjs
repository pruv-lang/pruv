import { readFileSync } from 'node:fs';

const source = readFileSync(process.argv[2], 'utf8');
const first = source.indexOf('    reset(text, next, id) {');
const last = source.indexOf('    setPeers(peers) {', first);
if (first < 0 || last < 0) throw new Error('Pinned reset declaration is missing');
const declaration = source.slice(first, last);

function oracle(method) {
  const reset = new Function('view', `
    let clientId, version, recent, unconfirmed = [];
    const remote = { of: x => x };
    const Transaction = { addToHistory: { of: x => x } };
    return ({${method}}).reset;
  `);
  return (old, next) => {
    const before = String.fromCharCode(...old);
    const text = String.fromCharCode(...next);
    let dispatches = 0;
    let change = null;
    reset({
      state: { doc: { toString: () => before } },
      dispatch({changes: {from, to, insert}, annotations}) {
        if (++dispatches !== 1 || annotations[0] !== true || annotations[1] !== false) {
          throw new Error('Unexpected dispatch or annotations');
        }
        change = [from, to, from + insert.length, units(insert),
          units(before.slice(0, from) + insert + before.slice(to))];
      },
    })(text, 1);
    return change;
  };
}

function units(text) {
  return Array.from({length: text.length}, (_, index) => text.charCodeAt(index));
}

function assertSpan(old, next, result) {
  if (result === null) {
    if (String.fromCharCode(...old) !== String.fromCharCode(...next)) throw new Error('Missing change');
    return;
  }
  const [start, oldEnd, newEnd, insert, reconstructed] = result;
  const equal = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  const suffix = old.length - oldEnd;
  const limit = Math.min(old.length, next.length);
  if (start < 0 || start > limit || suffix < 0 || suffix > limit - start ||
      suffix !== next.length - newEnd ||
      !equal(old.slice(0, start), next.slice(0, start)) ||
      (start < limit && old[start] === next[start]) ||
      !equal(old.slice(oldEnd), next.slice(newEnd)) ||
      (start + suffix < limit && old[oldEnd - 1] === next[newEnd - 1]) ||
      !equal(insert, next.slice(start, newEnd)) || !equal(reconstructed, next)) {
    throw new Error('Invalid reset span');
  }
}

const cases = [
  [[], []], [[], [0]], [[0], []], [[0], [0]], [[1, 1, 1], [1, 1]],
  [[1, 1], [1, 1, 1]], [[1, 2], [3, 4]], [[1, 9], [2, 3, 9]],
  [[0xd800, 0xdc00], [0xd800, 0xdc01]], [[0xd800, 0xdc00], [0xd801, 0xdc00]],
  [[0xd800, 0, 0xdfff], [0xd800, 1, 0xdfff]], [[0xdc00], [0xd800]],
  [[...Array(2048).fill(7), 1, ...Array(2048).fill(7)],
   [...Array(2048).fill(7), 2, 3, ...Array(2048).fill(7)]],
];

const seed = 0x8b701253;
let state = seed;
function random() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
const arbitrary = () => random() & 0xffff;
const repeated = () => [0, 1, 2, 0xd800, 0xdfff][random() % 5];
const sample = (length, unit) => Array.from({length}, unit);
for (let index = 0; index < 20_000; index++) {
  const unit = index % 2 === 0 ? arbitrary : repeated;
  const head = sample(random() % 33, unit);
  const tail = sample(random() % 33, unit);
  const left = sample(random() % 33, unit);
  const right = index % 11 === 0 ? left : sample(random() % 33, unit);
  cases.push([[...head, ...left, ...tail], [...head, ...right, ...tail]]);
}

const reset = oracle(declaration);
const results = cases.map(([old, next]) => {
  const result = reset(old, next);
  assertSpan(old, next, result);
  return result;
});
const mutations = [
  ['overlap', 'end < max - start', 'end < max'],
  ['old-end-side', 'to: before.length - end', 'to: text.length - end'],
  ['new-end-side', 'insert: text.slice(start, text.length - end)', 'insert: text.slice(start, before.length - end)'],
  ['code-points', 'before.charCodeAt(start) === text.charCodeAt(start)',
    'before.codePointAt(start) === text.codePointAt(start)'],
];
const killed = mutations.map(([name, from, to]) => {
  if (declaration.split(from).length !== 2) throw new Error(`Mutation anchor changed: ${name}`);
  const mutant = oracle(declaration.replace(from, to));
  const witness = cases.findIndex(([old, next], index) =>
    JSON.stringify(mutant(old, next)) !== JSON.stringify(results[index]));
  if (witness < 0) throw new Error(`Surviving mutant: ${name}`);
  return [name, witness];
});
const hex = input => input.map(unit => unit.toString(16).padStart(4, '0')).join('');
console.log(JSON.stringify({
  seed, killed, cases: cases.map(([old, next]) => `${hex(old)}:${hex(next)}`), results,
}));

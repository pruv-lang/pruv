import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const source = readFileSync(process.argv[2], 'utf8');
const declaration = source.match(/^function luhn\(digits: string\): boolean \{[\s\S]*?^\}/m)?.[0];
if (!declaration) throw new Error('Pinned declaration is missing');
const js = declaration.replace('(digits: string): boolean', '(digits)');
const oracle = vm.runInNewContext(`(${js})`);

function mutant(before, after) {
  if (!js.includes(before)) throw new Error(`Mutant anchor is missing: ${before}`);
  return vm.runInNewContext(`(${js.replace(before, after)})`);
}

const mutants = new Map([
  ['left-aligned', mutant('if (double)', 'if (at % 2 === 0)')],
  ['double-check-digit', mutant('if (double)', 'if (double || at === digits.length - 1)')],
  ['omit-subtract-nine', mutant('if (value > 9) value -= 9;', '')],
  ['accept-nonzero', mutant('sum % 10 === 0', 'sum % 10 !== 0')],
]);

// The check-digit generator works left to right over a payload with no final digit.
function withCheckDigit(prefix) {
  const foldedDouble = [0, 2, 4, 6, 8, 1, 3, 5, 7, 9];
  let sum = 0;
  for (let i = 0; i < prefix.length; i++) {
    const digit = Number(prefix[i]);
    sum += (prefix.length - i) % 2 === 1 ? foldedDouble[digit] : digit;
  }
  return prefix + ((10 - (sum % 10)) % 10);
}

const cases = [];
function add(name, digits, expected) {
  cases.push({ name, digits, expected });
}
for (let length = 13; length <= 19; length++) {
  add(`zeros-${length}`, '0'.repeat(length), true);
  add(`last-one-${length}`, '0'.repeat(length - 1) + '1', false);
  add(`double-four-${length}`, '0'.repeat(length - 2) + '42', true);
  add(`double-five-${length}`, '0'.repeat(length - 2) + '59', true);
  for (let digit = 1; digit <= 9; digit++) {
    add(`repeated-${length}-${digit}`, String(digit).repeat(length));
  }
  const valid = withCheckDigit('1' + '0'.repeat(length - 2));
  add(`first-weight-${length}`, valid, true);
}

let state = 0xa4d9118c;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
for (let i = 0; i < 10000; i++) {
  const length = 13 + (next() % 7);
  const prefix = Array.from({ length: length - 1 }, () => next() % 10).join('');
  const valid = withCheckDigit(prefix);
  const changed = next() % length;
  const replacement = (Number(valid[changed]) + 1 + (next() % 9)) % 10;
  const corrupt = valid.slice(0, changed) + replacement + valid.slice(changed + 1);
  add(`check-${i}`, valid, true);
  add(`corrupt-${i}`, corrupt, false);
}

const witnesses = new Map();
for (const { name, digits, expected } of cases) {
  const result = oracle(digits);
  if (expected !== undefined && result !== expected) {
    throw new Error(`${name}: synthetic witness expected ${expected}, oracle returned ${result}`);
  }
  for (const [kind, mutated] of mutants) {
    if (!witnesses.has(kind) && mutated(digits) !== result) witnesses.set(kind, name);
  }
  console.log(JSON.stringify([name, digits, result]));
}
for (const kind of mutants.keys()) {
  if (!witnesses.has(kind)) throw new Error(`Surviving mutant: ${kind}`);
  console.error(`MUTANT ${kind}: ${witnesses.get(kind)}`);
}

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [mode, directory] = process.argv.slice(2);
const commit = 'fc77541762ba81e87b48a98e6652b2d1523e753c';
if (mode !== 'git' && mode !== 'copy') throw new Error(`Unknown source mode: ${mode}`);

function source(path, sha256) {
  const blob = mode === 'copy'
    ? readFileSync(join(directory, path))
    : execFileSync('git', ['-C', directory, 'show', `${commit}:${path}`]);
  if (createHash('sha256').update(blob).digest('hex') !== sha256) {
    throw new Error(`Whole-blob SHA-256 mismatch: ${path}`);
  }
  console.error(`Oracle ${commit}:${path} SHA-256 ${sha256}`);
  return blob.toString('utf8').split('\n');
}

const password = source('src/remote/access-password.ts',
  'ee5eda866a9cf1ea60888e89409563c3bbb13eb8da02e44b99f0c01d6cdf1953');
const shared = source('src/remote/shared.ts',
  '38828edb789f30db3c43d8a27c29c9b478de7e6542a461f3f3010d55cb814447');
const constant = line => line.replace(/^export /, '');
const original = password.slice(14, 20).join('\n').replace(/^export /, '');

function compile(alphabet, declaration) {
  const load = new Function('randomBytes', stripTypeScriptTypes(
    [constant(password[8]), alphabet, declaration].join('\n')) + '\nreturn newAccessPassword;');
  return input => {
    let calls = 0;
    const transform = load(size => {
      if (++calls !== 1 || size !== 16) throw new Error(`Invalid randomBytes call: ${calls}, ${size}`);
      return input;
    });
    const output = transform();
    if (calls !== 1) throw new Error('Missing randomBytes call');
    return output;
  };
}

const alphabet = constant(shared[1128]);
const oracle = compile(alphabet, original);
const mutations = [
  ['modulus', alphabet, original.replace('byte % CODE_ALPHABET.length', 'byte % 31')],
  ['alphabet-order', alphabet.replace('ABC', 'BAC'), original],
  ['drop-final-position', alphabet, original.replace('byte of bytes', 'byte of bytes.subarray(0, -1)')],
  ['reverse-traversal', alphabet, original.replace('byte of bytes', 'byte of bytes.slice().reverse()')],
].map(([name, chars, declaration]) => ({ name, transform: compile(chars, declaration), kills: 0, first: null }));

const cases = [];
function check(name, values, fixedOutput) {
  const input = Uint8Array.from(values);
  if (input.length !== 16) throw new Error(`Invalid input length: ${name}`);
  const expected = oracle(input);
  if (!/^[A-HJ-NP-Z2-9]{16}$/.test(expected)) throw new Error(`Invalid oracle result: ${name}`);
  if (fixedOutput !== undefined && fixedOutput !== expected) {
    throw new Error(`Fixed witness failed: ${name}, expected ${fixedOutput}, got ${expected}`);
  }
  for (const mutant of mutations) {
    if (mutant.transform(input) !== expected) {
      mutant.kills++;
      mutant.first ??= name;
    }
  }
  cases.push({ name, wire: Buffer.from(input).toString('hex'), expected });
}

const ascending = Array.from({ length: 16 }, (_, i) => i);
check('ascending', ascending, 'ABCDEFGHJKLMNPQR');
check('descending', ascending.slice().reverse(), 'RQPNMLKJHGFEDCBA');
check('equal-zero', Array(16).fill(0), 'A'.repeat(16));
check('equal-255', Array(16).fill(255), '9'.repeat(16));
check('modulus-wraps', Array.from({ length: 16 }, (_, i) => [31, 32, 223, 224][i % 4]), '9A9A'.repeat(4));
for (let position = 0; position < 16; position++) {
  for (let byte = 0; byte < 256; byte++) {
    const input = ascending.slice();
    input[position] = byte;
    check(`position-${position}-byte-${byte}`, input);
  }
}
const fixed = cases.length;
const seed = 0xa81933f4;
let state = seed;
function randomByte() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 24;
}
for (let i = 0; i < 20_000; i++) {
  check(`seeded-${i}`, Array.from({ length: 16 }, randomByte));
}
for (const { name, kills, first } of mutations) {
  if (!kills) throw new Error(`Surviving mutant: ${name}`);
  console.error(`mutant ${name}: ${kills} kills; first ${first}`);
}
console.error(`xorshift32 seed 0x${seed.toString(16)}: ${fixed} fixed + ${cases.length - fixed} seeded; JS ${cases.length} outputs`);
process.stdout.write(JSON.stringify(cases));

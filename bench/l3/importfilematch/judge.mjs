import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const commit = '9a79dbfbcfb9570de932c12e48ba00f3c54ee009';
const source = 'src/desktop/browser/import/file-identity.ts';
const pin = 'b0763f65f56222185606c61ed810322742424b8d589508b45402f7568ea15af5';
const args = process.argv.slice(2);
const copyAt = args.indexOf('--lair-copy');
const blob = copyAt === -1
  ? execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(process.env.HOME, 'Projects/lair'),
    'show', `${commit}:${source}`])
  : readFileSync(join(args[copyAt + 1], source));
assert.equal(createHash('sha256').update(blob).digest('hex'), pin);
console.log(`source ${commit} ${pin} (${copyAt < 0 ? 'Git' : 'copy'})`);
if (args.includes('--pin-only')) process.exit(0);

const lines = blob.toString('utf8').split('\n');
const target = lines.slice(14, 18).join('\n').replace(
  'export function matchesFile(expected: FileIdentity, info: Stats): boolean',
  'function matchesFile(expected, info)',
);
const entry = lines.slice(22, 25).join('\n').replace('(info: Stats): boolean =>', '(info) =>');
const assess = new Function(`${target}\nreturn (file, info) => {
  ${entry}
  return [matchesFile(file, info), sameEntry(info)];
};`)();

const keys = ['dev', 'ino', 'size', 'mtimeMs'];
const facts = (dev, ino, size, mtimeMs) => ({dev, ino, size, mtimeMs});
function expected(target, entryFacts, symbolicLink = false) {
  return {...target, entry: entryFacts, symbolicLink};
}
function observed(metadata, regular, link) {
  return {...metadata, isFile: () => regular, isSymbolicLink: () => link};
}
const bits = Buffer.alloc(8);
function nextUp(value) {
  bits.writeDoubleLE(value);
  bits.writeBigUInt64LE(bits.readBigUInt64LE() + 1n);
  return bits.readDoubleLE();
}

const a = facts(1, 2, 300, 1710000000000.125);
const b = facts(10, 20, 300, 1710000000000.375);
const original = expected(a, b);
const cases = [
  [original, observed(a, true, false)],
  [original, observed(a, true, true)],
  [original, observed(a, false, false)],
  [original, observed(b, true, false)],
  [original, observed(b, false, false)],
  [original, observed(b, false, true)],
  [expected(a, b, true), observed(b, false, true)],
  [expected(b, a), observed(b, true, false)],
  [expected(a, a), observed(a, true, false)],
];
for (const field of keys) {
  for (const [identity, matchesTarget] of [[a, true], [b, false]]) {
    const wrong = {...identity, [field]: field === 'mtimeMs' ? nextUp(identity[field]) : identity[field] + 1};
    cases.push([original, observed(wrong, matchesTarget, false)]);
  }
}
for (const [x, y] of [[0, -0], [NaN, NaN], [Infinity, Infinity], [Infinity, -Infinity],
  [2 ** 53, (2 ** 53) + 2], [0.25, nextUp(0.25)]]) {
  const id = facts(1, 2, 3, x);
  cases.push([expected(id, id), observed({...id, mtimeMs: y}, true, false)]);
}

const seed = 0xb79f19bd;
let state = seed;
function random() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
function randomFacts() {
  return facts(random(), 0x20000000000000 + random() * 2, random(), random() * 2048 + (random() % 8) / 8);
}
for (let i = 0; i < 20000; i++) {
  const targetFacts = randomFacts();
  const entryFacts = i % 11 === 0 ? targetFacts : randomFacts();
  const link = (random() & 1) !== 0;
  const metadata = {...(i & 1 ? targetFacts : entryFacts)};
  const variant = random() % 5;
  if (variant < 4) {
    const key = keys[variant];
    metadata[key] = key === 'mtimeMs' ? metadata[key] + 0.125 : metadata[key] + 2;
  }
  cases.push([expected(targetFacts, entryFacts, link), observed(metadata,
    random() % 4 !== 0, random() % 4 === 0 ? !link : link)]);
}

const input = Buffer.alloc(4 + cases.length * (12 * 8 + 3));
const output = Buffer.alloc(cases.length * 2);
input.writeUInt32LE(cases.length);
let at = 4;
let outAt = 0;
function writeFacts(metadata) {
  for (const key of keys) at = input.writeDoubleLE(metadata[key], at);
}
for (const [file, info] of cases) {
  writeFacts(file);
  writeFacts(file.entry);
  input[at++] = Number(file.symbolicLink);
  writeFacts(info);
  input[at++] = Number(info.isFile());
  input[at++] = Number(info.isSymbolicLink());
  for (const result of assess(file, info)) output[outAt++] = Number(result);
}

const runnerAt = args.indexOf('--runners');
assert(runnerAt !== -1, 'pass --runners followed by label=runner arguments');
let judged = 0;
let killed = 0;
for (const spec of args.slice(runnerAt + 1)) {
  const divider = spec.indexOf('=');
  const label = spec.slice(0, divider);
  const actual = execFileSync(spec.slice(divider + 1), {input});
  assert.equal(actual.length, output.length, `incomplete results: ${label}`);
  const difference = actual.findIndex((byte, index) => byte !== output[index]);
  if (label.startsWith('mutant:')) {
    assert(difference >= 0, `surviving mutant ${label}`);
    console.log(`killed ${label}: case ${Math.floor(difference / 2)}, decision ${difference % 2}`);
    killed++;
  } else {
    assert.equal(difference, -1, `${label}: case ${Math.floor(difference / 2)}, decision ${difference % 2}`);
    console.log(`JS/${label}: ${cases.length} complete decision pairs, seed 0x${seed.toString(16)}`);
    judged++;
  }
}
assert(judged > 0);
console.log(`killed ${killed} mutants`);

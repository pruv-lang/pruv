import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const SHA256 = '2601324e208a15b02313d6b8fcb0ff50ee90fb5b1d34311b6753fce30c19ebaf';
const blob = readFileSync(0);
assert.equal(createHash('sha256').update(blob).digest('hex'), SHA256);
// Extract only the verified two-line leaf from the complete blob, at its pinned lines.
const source = blob.toString('utf8').split('\n').slice(55, 57);
assert.match(source[0], /^  let replacedChars = 0;$/);
assert.ok(source[1].startsWith('  for (let at = decoded.indexOf('));
const replacementCount = vm.runInNewContext(
  `(decoded) => {\n${source.join('\n')}\nreturn replacedChars;\n}`,
);

const hit = '\uFFFD';
const literal = Buffer.from([0xef, 0xbf, 0xbd]);
const malformed = Buffer.from([0xff]);
const truncated = Buffer.from([0xf0, 0x9f]);
assert.equal(literal.toString('utf8'), hit);
assert.equal(malformed.toString('utf8'), hit);
assert.equal(truncated.toString('utf8'), hit);
const mixed = Buffer.concat([literal, Buffer.from('e\u0301'), malformed]).toString('utf8');
assert.equal(mixed, `${hit}e\u0301${hit}`);
assert.notEqual(mixed, mixed.normalize('NFC'));

const fixed = [
  ['empty', '', 0],
  ['ascii', 'plain Markdown', 0],
  ['single', hit, 1],
  ['adjacent', hit + hit, 2],
  ['both-ends', `${hit}a${hit}`, 2],
  ['decomposed', `e\u0301${hit}A\u030A`, 1],
  ['astral', `🦀${hit}😀𐐷`, 1],
  ['escape-notation', String.raw`\uFFFD \u{fffd}`, 0],
  ['embedded-controls', `\n\0${hit}\t\r`, 1],
  ['literal-utf8', literal.toString('utf8'), 1],
  ['malformed-byte', malformed.toString('utf8'), 1],
  ['truncated-sequence', truncated.toString('utf8'), 1],
  ['mixed-decode', mixed, 2],
  ['long-sparse', `${'a'.repeat(65536)}${hit}${'🦀'.repeat(16384)}${hit}`, 2],
  ['dense', hit.repeat(65536), 65536],
];
for (const [name, decoded, want] of fixed) {
  assert.equal(replacementCount(decoded), want, name);
}

const mutants = {
  firstHitOnly: decoded => Number(decoded.includes(hit)),
  replacementRunCount: decoded => (decoded.match(/\uFFFD+/gu) ?? []).length,
  replacementUtf8ByteCount: decoded => {
    const hits = decoded.match(/\uFFFD/gu) ?? [];
    return Buffer.byteLength(hits.join(''));
  },
};
for (const [name, mutant] of Object.entries(mutants)) {
  const witness = fixed.find(([, decoded, want]) => mutant(decoded) !== want);
  assert.ok(witness, `surviving mutant: ${name}`);
  const [label, decoded, want] = witness;
  console.error(`KILL ${name} ${label}: ${mutant(decoded)} != ${want}`);
}

const INITIAL_SEED = 0x41494701;
const SEEDED_CASES = 20000;
let seed = INITIAL_SEED;
function next() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}

const alphabet = ['a', ' ', '\n', '\0', 'é', 'e\u0301', '中', '𐐷', '😀',
  '\uFEFF', '\uFFFC', '\uFFFE', String.raw`\uFFFD`, hit, hit + hit];
function randomScalar() {
  const value = next() % 0x108000;
  return String.fromCodePoint(value < 0xd800 ? value : value + 0x800);
}

const rows = [];
function emit(label, decoded) {
  const bytes = Buffer.from(decoded);
  const count = replacementCount(decoded);
  assert.equal(bytes.toString('utf8'), decoded, label);
  assert.ok(Number.isSafeInteger(count) && count >= 0 && count * 3 <= bytes.length, label);
  rows.push(`${label}\t${bytes.toString('hex')}\t${count}\n`);
}
for (const [label, decoded] of fixed) emit(label, decoded);
for (let i = 0; i < SEEDED_CASES; i++) {
  const length = next() % 97;
  let decoded = '';
  for (let j = 0; j < length; j++) {
    const choice = next() % (alphabet.length + 1);
    decoded += choice === alphabet.length ? randomScalar() : alphabet[choice];
  }
  emit(`seeded-${i}`, decoded);
}
console.error(`seed=0x${INITIAL_SEED.toString(16)} fixed=${fixed.length} seeded=${SEEDED_CASES} mutants=3`);
process.stdout.write(rows.join(''));

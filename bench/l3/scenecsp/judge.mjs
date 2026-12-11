import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const sceneCsp = runInNewContext(`${readFileSync(process.argv[2], 'utf8')}\nsceneCsp`);
const seed = 0x4c41494b;
let state = seed;

function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}

const fixed = [
  ['empty', ''],
  ['none-token', "'none'"],
  ['scheme-host', 'lair-scene://fixture.invalid'],
  ['quoted-text', "'single' " + '"double"'],
  ['spaces', '  two words  '],
  ['punctuation', 'x:y; +,\\/?*#=@%[]'],
  ['multibyte', '한글 é e\u0301 🦊 \u{10ffff}'],
  ['controls', '\0\r\n\t\x7f'],
  ['long-repeated', 'x한🦊'.repeat(4096)],
];

function emit(name, source) {
  const input = Buffer.from(source, 'utf8');
  const output = Buffer.from(sceneCsp(source), 'utf8');
  if (input.length > 32768 || output.length !== 220 + 6 * input.length) {
    throw new Error(`${name}: invalid fixture or oracle size`);
  }
  process.stdout.write(`${name}\t${input.toString('hex')}\t${output.toString('hex')}\n`);
}

for (const [name, source] of fixed) emit(name, source);

const generated = 20_000;
const alphabet = " 'a/;:\\*\r\n\0Z";
for (let index = 0; index < generated; index++) {
  const size = next() % 65;
  let source = '';
  for (let at = 0; at < size; at++) {
    if (next() % 2 === 0) {
      source += alphabet[next() % alphabet.length];
    } else {
      // Map into the ordered set of Unicode scalar values, skipping surrogates.
      const cp = next() % (0x110000 - 0x800);
      source += String.fromCodePoint(cp < 0xd800 ? cp : cp + 0x800);
    }
  }
  emit(`seeded-${index}`, source);
}

const lone = '\ud800';
const loneResult = sceneCsp(lone);
const count = loneResult.split(lone).length - 1;
if (count !== 6 || Buffer.from(lone, 'utf8').toString('hex') !== 'efbfbd') {
  throw new Error('unexpected JS lone-surrogate behavior');
}
console.error(`seed 0x${seed.toString(16)}, ${fixed.length} fixed + ${generated} seeded; ` +
              'lone surrogate retained six times by JS, replaced by UTF-8 encoding (boundary only)');

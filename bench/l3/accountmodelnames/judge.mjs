import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, seed, randomCount] = process.argv.slice(2);
const file = 'src/renderer/accounts-view.ts';
const pin = 'fc77541762ba81e87b48a98e6652b2d1523e753c';
const sha = '0c5402dc999092014507d34bc6d853d00c112c2696b7434ef66196d051b4dc7c';
const bytes = copy
  ? readFileSync(join(copy, file))
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'),
    'show', `${pin}:${file}`]);
if (createHash('sha256').update(bytes).digest('hex') !== sha) {
  throw new Error(`Whole-file hash mismatch: ${file}`);
}
console.error(`${copy ? 'copy' : 'Git'} source ${pin} ${file} ${sha}`);

const source = bytes.toString('utf8').split('\n').slice(501, 506).join('\n');
const compile = text => new Function(stripTypeScriptTypes(text) + '\nreturn parseModels;')();
const oracle = compile(source);
const mutations = [
  ['ascii-only-trim', 'line.trim()', String.raw`line.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+$/g, '')`],
  ['case-folding', 'line.trim()', 'line.trim().toLowerCase()'],
  ['split-every-cr', String.raw`text.split(/\r?\n/)`, String.raw`text.split(/\r\n|[\r\n]/)`],
  ['sort-output', 'return out;', 'return out.sort();'],
  ['adjacent-only', '!out.includes(name)', 'out.at(-1) !== name'],
  ['cap-32', 'return out;', 'return out.slice(0, 32);'],
];
const mutants = mutations.map(([name, site, edit]) => {
  if (source.split(site).length !== 2) throw new Error(`Non-unique mutation site: ${name}`);
  return { name, lane: compile(source.replace(site, edit)), kills: 0, first: null };
});

const hex = value => Buffer.from(value, 'utf8').toString('hex');
const format = names => [names.length, ...names.map(hex)].join('\t');
const cases = [];
function check(name, text, want) {
  if (!text.isWellFormed()) throw new Error(`Invalid input: ${name}`);
  const expected = format(oracle(text));
  if (want !== undefined && expected !== format(want)) throw new Error(`Witness mismatch: ${name}`);
  for (const mutant of mutants) {
    if (format(mutant.lane(text)) !== expected) {
      mutant.kills++;
      mutant.first ??= name;
    }
  }
  cases.push({ name, wire: hex(text), expected });
}

check('empty', '', []);
check('whitespace-only', '\t\r\n \n\ufeff\u3000\n', []);
check('mixed-newlines-and-final-lf', ' z\r\na\n\r\n z \r\nB\n', ['z', 'a', 'B']);
check('bare-cr-interior', '\r\na\rb\rc\r\n\rsolo\r', ['a\rb\rc', 'solo']);
check('feff-vs-nel', '\ufeffone\ufeff\n\u0085one\u0085\n\u0085', ['one', '\u0085one\u0085', '\u0085']);
check('case-and-order', 'z\nA\na\nz\nA', ['z', 'A', 'a']);
check('canonical-forms', 'é\ne\u0301\né', ['é', 'e\u0301']);
check('supplementary-and-nul', ' \0 \r\n😀\0𐐷\n\0\n😀', ['\0', '😀\0𐐷', '😀']);
check('non-js-whitespace', '\u180e\n\u200b\n\u0085\n\0', ['\u180e', '\u200b', '\u0085', '\0']);
const whitespace = '\t\v\f\r \u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff';
check('ecmascript-edge-whitespace', [...whitespace].map(c => c + 'text' + c).join('\n'), ['text']);
check('interior-unicode-whitespace', 'A\u2028B\u2029C\ufeffD', ['A\u2028B\u2029C\ufeffD']);
const distinct = Array.from({ length: 33 }, (_, i) => `model-${i}`);
check('33-distinct', distinct.join('\r\n'), distinct);
const long = '模型😀\0'.repeat(4096);
check('long-duplicate-heavy', Array(24).fill(long).join('\n'), [long]);
const similar = Array.from({ length: 40 }, (_, i) => "模型😀\0".repeat(512) + i);
check('long-common-prefix-mostly-distinct', similar.concat(similar[1], similar[25]).join('\n'), similar);

let state = Number(seed) >>> 0;
if (!state) throw new Error('xorshift32 requires a nonzero seed');
function random(limit) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % limit;
}

const atoms = ['\0', 'é', 'e\u0301', '😀', 'a', 'A', '\r', '\ufeff', '\u0085', '\u2028', ' '];
const padding = ['', ...whitespace, '\u0085', '\u180e'];
function scalar() {
  const offset = random(0x110000 - 0x800);
  return String.fromCodePoint(offset < 0xd800 ? offset : offset + 0x800);
}
function token() {
  const size = random(15);
  let name = '';
  for (let j = 0; j < size; j++) {
    const atom = random(4) ? atoms[random(atoms.length)] : scalar();
    if (atom !== '\n') name += atom;
  }
  return name;
}
const fixed = cases.length;
for (let i = 0; i < Number(randomCount); i++) {
  const pool = Array.from({ length: 1 + random(8) }, token);
  const lines = random(36);
  let text = '';
  for (let j = 0; j < lines; j++) {
    if (j > 0) text += random(2) ? '\n' : '\r\n';
    const name = random(3) ? pool[random(pool.length)] : token();
    text += padding[random(padding.length)] + name + padding[random(padding.length)];
  }
  if (random(3) === 0) text += '\n';
  check(`seed-${i}`, text);
}
console.error(`Node ${process.version}; xorshift32 seed ${seed}; JS ${fixed} fixed + ${randomCount} generated`);
for (const { name, kills, first } of mutants) {
  if (kills === 0) throw new Error(`Surviving mutant: ${name}`);
  console.error(`mutant ${name}: ${kills} (first ${first})`);
}
console.log(JSON.stringify(cases));

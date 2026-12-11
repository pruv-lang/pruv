import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, seed, randomCount] = process.argv.slice(2);
const file = 'src/renderer/file-library-tabs.ts';
const pin = 'fc77541762ba81e87b48a98e6652b2d1523e753c';
const sha = '96b58490afcfb6013cb97b628fc3d8f667ebe468fc047b2a45d5977d0757fb20';
const bytes = copy
  ? readFileSync(join(copy, file))
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'),
    'show', `${pin}:${file}`]);
if (createHash('sha256').update(bytes).digest('hex') !== sha) {
  throw new Error(`Whole-file hash mismatch: ${file}`);
}
console.error(`${copy ? 'copy' : 'Git'} source ${pin} ${file} ${sha}`);

const source = bytes.toString('utf8').split('\n').slice(112, 132).join('\n').replaceAll('export ', '');
function compile(text) {
  const [split, joinPrefix, folder] = new Function(
    stripTypeScriptTypes(text) + '\nreturn [splitPath, joinPrefix, folderOfPath];',
  )();
  return (path, count) => {
    const { sep, parts, absolute } = split(path);
    return [sep, absolute, parts, joinPrefix({ sep, parts, absolute }, count), folder(path)];
  };
}
const oracle = compile(source);
const mutations = [
  ['keep-empty-parts', '.filter(Boolean)', ''],
  ['drive-is-absolute', "absolute: path.startsWith('/')",
    "absolute: path.startsWith('/') || /^[A-Za-z]:/.test(path)"],
  ['unc-is-absolute', "absolute: path.startsWith('/')",
    "absolute: path.startsWith('/') || path.startsWith('\\\\\\\\')"],
  ['ignore-negative-count', 'slice(0, count)', 'slice(0, Math.max(0, count))'],
  ['first-delimiter-decides', String.raw`path.includes('\\') && !path.startsWith('/') ? '\\' : '/'`,
    String.raw`path.match(/[\\/]/)?.[0] ?? '/'`],
];
const mutants = mutations.map(([name, site, edit]) => {
  if (source.split(site).length !== 2) throw new Error(`Non-unique mutation site: ${name}`);
  return { name, lane: compile(source.replace(site, edit)), kills: 0, first: null };
});

const hex = value => Buffer.from(value, 'utf8').toString('hex');
function format([sep, absolute, parts, prefix, folder]) {
  return [sep, Number(absolute), parts.length, ...parts.map(hex), hex(prefix), hex(folder)].join('\t');
}

const cases = [];
function check(name, path, count, want) {
  if (!path.isWellFormed() || !Number.isSafeInteger(count)) throw new Error(`Invalid input: ${name}`);
  const expected = format(oracle(path, count));
  if (want !== undefined && format(want) !== expected) throw new Error(`Witness mismatch: ${name}`);
  for (const mutant of mutants) {
    if (format(mutant.lane(path, count)) !== expected) {
      mutant.kills++;
      mutant.first ??= name;
    }
  }
  cases.push({ name, wire: `${hex(path)}\t${count}`, expected });
}

check('empty', '', 0, ['/', false, [], '', '']);
check('root', '/', -1, ['/', true, [], '/', '/']);
check('single-relative', 'file', 1, ['/', false, ['file'], 'file', '']);
check('mixed-relative', 'a/b\\c//d/', -1, ['\\', false, ['a', 'b', 'c', 'd'], 'a\\b\\c', 'a\\b\\c']);
check('mixed-absolute', '/a\\b//c', 0, ['/', true, ['a', 'b', 'c'], '/', '/a/b']);
check('unc-relative', '\\\\srv\\share\\dir', 2, ['\\', false, ['srv', 'share', 'dir'], 'srv\\share', 'srv\\share']);
check('drive-relative', 'C:/dir/file', 5, ['/', false, ['C:', 'dir', 'file'], 'C:/dir/file', 'C:/dir']);
check('dot-unicode-nul', './é//😀\\..\\x\0y', -2,
  ['\\', false, ['.', 'é', '😀', '..', 'x\0y'], '.\\é\\😀', '.\\é\\😀\\..']);
check('only-backslashes', '\\\\', 3, ['\\', false, [], '', '']);
check('deep-negative-clamped', '/a/b', -3, ['/', true, ['a', 'b'], '/', '/a']);
check('safe-integer-min', 'a/b', Number.MIN_SAFE_INTEGER, ['/', false, ['a', 'b'], '', 'a']);
check('safe-integer-max', 'a/b', Number.MAX_SAFE_INTEGER, ['/', false, ['a', 'b'], 'a/b', 'a']);
const longPart = '界😀\0'.repeat(8192);
check('long-component', longPart, 1, ['/', false, [longPart], longPart, '']);
const deep = Array.from({length: 128}, (_, i) => `項😀${i}`);
const deepPath = deep.join('/\\');
check('long-path-shallow-prefix', deepPath, 1, ['\\', false, deep, deep[0], deep.slice(0, -1).join('\\')]);
check('long-path-deep-prefix', deepPath, -1, ['\\', false, deep, deep.slice(0, -1).join('\\'), deep.slice(0, -1).join('\\')]);

let state = Number(seed) >>> 0;
if (!state) throw new Error('xorshift32 requires a nonzero seed');
function random(limit) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % limit;
}

const atoms = ['/', '\\', '/', '\\', '', '.', '..', ':', 'A', 'é', 'e\u0301', '😀', '\0', '\n', ' '];
function scalar() {
  const offset = random(0x110000 - 0x800);
  return String.fromCodePoint(offset < 0xd800 ? offset : offset + 0x800);
}
const fixed = cases.length;
for (let i = 0; i < Number(randomCount); i++) {
  let path = '';
  const size = random(81);
  for (let j = 0; j < size; j++) {
    path += random(5) === 0 ? scalar() : atoms[random(atoms.length)];
  }
  const n = path.split(/[\\/]/).filter(Boolean).length;
  check(`seed-${i}`, path, random(2 * n + 7) - n - 3);
}
console.error(`Node ${process.version}; xorshift32 seed ${seed}; JS ${fixed} fixed + ${randomCount} generated`);
for (const { name, kills, first } of mutants) {
  if (kills === 0) throw new Error(`Surviving mutant: ${name}`);
  console.error(`mutant ${name}: ${kills} (first ${first})`);
}
console.log(JSON.stringify(cases));

import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const pin = '1f721b8cbb1aa173a92073f4153a8ff3426b502e';
const source = 'src/renderer/files-panel.ts';
const sha = '9b809b109375c5a007dd52a3aec5588dddd889f1dcffa0e63458e40a1dbb6dcb';
const [copy, lair, seedText, countText] = process.argv.slice(2);
const blob = copy ? readFileSync(join(copy, source))
  : execFileSync('git', ['-C', lair, 'show', `${pin}:${source}`]);
const actual = createHash('sha256').update(blob).digest('hex');
if (actual !== sha) throw new Error(`Full oracle blob hash: expected ${sha}, got ${actual}`);
const declaration = blob.toString('utf8').split(/\r?\n/)[589];
if (!declaration.startsWith('const dirname = (path: string) => ')) {
  throw new Error('Unexpected declaration at line 590');
}
// Remove the parameter annotation so Node runs the pinned declaration.
const dirname = runInNewContext(declaration.replace('path: string', 'path') + '\ndirname');
console.error(`Oracle ${copy ? 'copy' : 'Git'} ${pin} ${source}:590 SHA-256 ${actual}`);

const fixed = [
  ['empty', '', ''],
  ['plain', 'name', ''],
  ['root', '/', ''],
  ['root child', '/x', ''],
  ['double root', '//x', '/'],
  ['repeated separator', 'a//b', 'a/'],
  ['trailing slash', 'a/', 'a'],
  ['two trailing slashes', 'a//', 'a/'],
  ['dot segments', './a/../b', './a/..'],
  ['literal backslash', 'a\\b', ''],
  ['backslash around slash', 'a\\b/c\\d', 'a\\b'],
  ['emoji on both sides', '😀/🚀', '😀'],
  ['combining marks on both sides', 'e\u0301/o\u0308', 'e\u0301'],
  ['UTF-8 widths', 'é中/😀©', 'é中'],
  ['NUL and line delimiters', 'a\0\n/\r\t', 'a\0\n'],
  ['short final component', '😀'.repeat(4096) + '/x', '😀'.repeat(4096)],
  ['long final component', 'base/' + '中'.repeat(4096), 'base'],
  ['long no match', '\\😀'.repeat(4096), ''],
  ['long trailing slash', 'é'.repeat(4096) + '/', 'é'.repeat(4096)],
];
for (const [name, path, expected] of fixed) {
  if (dirname(path) !== expected) throw new Error(`Unexpected fixed result: ${name}`);
}

const mutants = [
  ['first slash', path => path.slice(0, Math.max(0, path.indexOf('/')))],
  ['unmatched input', path => {
    const at = path.lastIndexOf('/');
    return at < 0 ? path : path.slice(0, at);
  }],
  ['backslash separator', path => path.slice(0, Math.max(0, path.lastIndexOf('/'), path.lastIndexOf('\\')))],
  ['strip trailing separators', path => dirname(path.replace(/\/+$/, ''))],
];
for (const [name, mutant] of mutants) {
  const witness = fixed.find(([, path, expected]) => mutant(path) !== expected);
  if (!witness) throw new Error(`Surviving mutant: ${name}`);
  console.error(`Killed ${name}: ${witness[0]}`);
}

let rng = Number(seedText);
function next(max) {
  rng ^= rng << 13;
  rng ^= rng >>> 17;
  rng ^= rng << 5;
  return (rng >>> 0) % max;
}
const atoms = ['a', 'z', '.', '/', '/', '\\', '\0', ' ', '\t', '\n', '\r', 'é', '中', '\u0301', '😀', '🚀', '／', '\u{10FFFF}'];
function caseLine(path, expected) {
  return Buffer.from(path).toString('hex') + '\t' + Buffer.from(expected).toString('hex') + '\n';
}
const rows = fixed.map(([, path, expected]) => caseLine(path, expected));
const count = Number(countText);
for (let index = 0; index < count; index++) {
  let path = '';
  const size = next(96);
  for (let k = 0; k < size; k++) {
    const atom = atoms[next(atoms.length)];
    path += index % 4 === 0 && atom === '/' ? '\\' : atom;
  }
  if (index % 4 === 1) path += '/';
  if (index % 4 === 2) path = '/' + path;
  rows.push(caseLine(path, dirname(path)));
}
console.error(`JS: ${fixed.length} fixed + ${count} random, seed ${seedText}`);
process.stdout.write(rows.join(''));

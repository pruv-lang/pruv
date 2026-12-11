import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [mode, directory] = process.argv.slice(2);
const commit = 'fc7754176';
const path = 'src/backend/data-retention.ts';
const sha256 = '91b2c41bdc025ea5267e5a59ee10dbfff25fc3b169ce34028ccc67d9ac9c27ca';
if (mode !== 'git' && mode !== 'copy') throw new Error(`Unknown oracle mode: ${mode}`);
const blob = mode === 'copy'
  ? readFileSync(join(directory, path))
  : execFileSync('git', ['-C', directory, 'show', `${commit}:${path}`]);
if (createHash('sha256').update(blob).digest('hex') !== sha256) {
  throw new Error(`Whole-file SHA-256 mismatch: ${path}`);
}
console.error(`Oracle ${commit}:${path} SHA-256 ${sha256}`);
const source = blob.toString('utf8').split('\n')[40];
function compile(declaration) {
  return new Function(stripTypeScriptTypes(declaration.replace(/^export /, '')) + '\nreturn claudeSlug;')();
}
const oracle = compile(source);
const mutations = [
  ['scalar-count', "path.replace(/[^a-zA-Z0-9]/gu, '-')"],
  ['unicode-alphanumeric', "path.replace(/[^\\p{L}\\p{N}]/gu, '-')"],
  ['underscore-preserving', "path.replace(/[^a-zA-Z0-9_]/g, '-')"],
  ['run-collapse', "path.replace(/[^a-zA-Z0-9]+/g, '-')"],
  ['truncation', "path.replace(/[^a-zA-Z0-9]/g, '-').slice(0, 200)"],
].map(([name, replacement]) => ({
  name, transform: compile(source.replace("path.replace(/[^a-zA-Z0-9]/g, '-')", replacement)),
  kills: 0, first: null,
}));

const cases = [];
const hex = text => Buffer.from(text, 'utf8').toString('hex');
function check(name, input, expected) {
  if (!input.isWellFormed()) throw new Error(`Isolated UTF-16 surrogate: ${name}`);
  const output = oracle(input);
  if (expected !== undefined && output !== expected) throw new Error(`Fixed witness failed: ${name}`);
  for (const mutant of mutations) {
    if (mutant.transform(input) !== output) {
      mutant.kills++;
      mutant.first ??= name;
    }
  }
  cases.push({ name, wire: hex(input), expected: hex(output) });
}

check('empty', '', '');
check('digit-boundaries', '/09:', '-09-');
check('upper-boundaries', '@AZ[', '-AZ-');
check('lower-boundaries', '`az{', '-az-');
check('underscore', '_', '-');
check('nul', '\0', '-');
check('slashes', 'C:\\x//y', 'C--x--y');
check('punctuation-run', 'a-_.: b', 'a-----b');
check('bmp-letters', 'éλあ漢', '----');
check('combining', 'e\u0301a\u0327', 'e-a-');
check('supplementary', '🤖𝄞', '----');
check('mixed', 'Aa9_🤖é', 'Aa9----');
check('controls', '\r\n\t', '---');
check('scalar-extremes', '\uD7FF\uE000\uFFFF\u{10000}\u{10FFFF}', '-------');
check('over-200-ascii', 'x'.repeat(201) + '/Y', 'x'.repeat(201) + '-Y');
check('over-200-non-bmp', '🤖'.repeat(110) + 'Z', '-'.repeat(220) + 'Z');
check('multi-kib', 'A/한🤖'.repeat(1024), 'A----'.repeat(1024));

let state = 294241;
function pick(limit) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % limit;
}
const ascii = ['A', 'Z', 'a', 'z', '0', '9', '/', '\\', ':', '@', '[', '`', '{', '_', '\0'];
const bmp = ['é', '한', '\u0301', '\u2028', '\uFF10', '\uFFFF'];
const supplementary = ['🤖', '𐐀', '𝄞', '\u{10000}', '\u{10FFFF}'];
const fixed = cases.length;
for (let i = 0; i < 20_000; i++) {
  const size = i % 127 === 0 ? 240 + pick(4096) : pick(104);
  const density = [0, 5, 25, 65, 100][i % 5];
  let input = '';
  for (let j = 0; j < size; j++) {
    const pool = pick(100) < density ? supplementary : pick(5) === 0 ? bmp : ascii;
    input += pool[pick(pool.length)];
  }
  check(`seeded-${i}`, input);
}
for (const { name, kills, first } of mutations) {
  if (!kills) throw new Error(`Surviving mutant: ${name}`);
  console.error(`mutant ${name}: ${kills} kills, first ${first}`);
}
console.error(`seed 294241: ${fixed} fixed + ${cases.length - fixed} seeded`);
process.stdout.write(JSON.stringify(cases));

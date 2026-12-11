import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [mode, directory] = process.argv.slice(2);
const commit = 'fc7754176';
const path = 'src/desktop/host-keeper.ts';
const sha256 = 'b3e084355c5b236dec46501803656ef3a3215fa8d1a02e38492730c11ebc91bb';
if (mode !== 'git' && mode !== 'copy') throw new Error(`Unknown oracle mode: ${mode}`);
const blob = mode === 'copy'
  ? readFileSync(join(directory, path))
  : execFileSync('git', ['-C', directory, 'show', `${commit}:${path}`]);
if (createHash('sha256').update(blob).digest('hex') !== sha256) {
  throw new Error(`Whole-file SHA-256 mismatch: ${path}`);
}
console.error(`Oracle ${commit}:${path} SHA-256 ${sha256}`);
const source = blob.toString('utf8').split('\n')[28];
function compile(declaration) {
  return new Function(stripTypeScriptTypes(declaration) + '\nreturn xml;')();
}
const oracle = compile(source);
const amp = ".replace(/&/g, '&amp;')";
const gt = ".replace(/>/g, '&gt;')";
const mutations = [
  ['reversed-order', source.replace(amp, '').replace(gt, gt + amp)],
  ['missing-greater-than', source.replace(gt, '')],
  ['escapes-double-quotes', source.replace(gt, gt + `.replace(/"/g, '&quot;')`)],
  ['first-match-only', source.replaceAll('/g,', '/,')],
].map(([name, declaration]) => ({ name, transform: compile(declaration), kills: 0, first: null }));

const cases = [];
const hex = text => Buffer.from(text, 'utf8').toString('hex');
function check(name, input, expected, cell) {
  if (!input.isWellFormed()) throw new Error(`Isolated UTF-16 surrogate: ${name}`);
  const output = oracle(input);
  if (expected !== undefined && output !== expected) throw new Error(`Fixed witness failed: ${name}`);
  for (const mutant of mutations) {
    if (mutant.transform(input) !== output) {
      mutant.kills++;
      mutant.first ??= name;
    }
  }
  cases.push({ name, wire: hex(input), expected: hex(output), cell });
}

check('empty', '', '');
check('executable', '/opt/Lair/bin/lair', '/opt/Lair/bin/lair', 'clean');
check('adjacent-delimiters', '&&<<>>', '&amp;&amp;&lt;&lt;&gt;&gt;', 'expansion');
check('existing-entity', '&lt;<>', '&amp;lt;&lt;&gt;', 'expansion');
check('amp-at-end', '<>&', '&lt;&gt;&amp;');
check('preserve-quotes', `"'\u0000\r\n\t`, `"'\u0000\r\n\t`, 'clean');
check('multibyte-adjacent', 'é<🤖>λ&漢', 'é&lt;🤖&gt;λ&amp;漢', 'expansion');
check('entities-and-character-reference', '&amp;&#x7F;&quot;', '&amp;amp;&amp;#x7F;&amp;quot;');
check('noncharacters', '\uFFFF\u{10FFFF}', '\uFFFF\u{10FFFF}', 'clean');
check('crlf-around-delimiters', '\r\n<&\t>', '\r\n&lt;&amp;\t&gt;');
check('long-clean-ascii', '/opt/Lair/Helpers/host '.repeat(256), '/opt/Lair/Helpers/host '.repeat(256), 'clean');
check('long-clean-mixed', '/Lair/한🤖é '.repeat(512), '/Lair/한🤖é '.repeat(512), 'clean');
check('long-sparse', 'λ'.repeat(3000) + '>' + 'a'.repeat(120), 'λ'.repeat(3000) + '&gt;' + 'a'.repeat(120));
check('long-dense', '&<>λ'.repeat(1024), '&amp;&lt;&gt;λ'.repeat(1024), 'expansion');
check('long-ampersands', '&'.repeat(4096), '&amp;'.repeat(4096), 'expansion');

let state = 294242;
function pick(limit) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % limit;
}
const ordinary = ['a', '"', "'", ' ', '/', '\r', '\n', '\t', '\0', 'é', '한', '🤖', '\u0301'];
const delimiters = ['&', '<', '>', '&lt;'];
const fixed = cases.length;
for (let i = 0; i < 20_000; i++) {
  const size = i % 127 === 0 ? 1024 + pick(3072) : pick(104);
  const density = [0, 3, 30, 80][i % 4];
  let input = '';
  for (let j = 0; j < size; j++) {
    if (density && (j === 0 || j === (size >> 1) || j === size - 1)) {
      input += delimiters[pick(delimiters.length)].repeat(2 + pick(7));
    }
    const pool = pick(100) < density ? delimiters : ordinary;
    input += pool[pick(pool.length)];
  }
  check(`seeded-${i}`, input);
}
for (const { name, kills, first } of mutations) {
  if (!kills) throw new Error(`Surviving mutant: ${name}`);
  console.error(`mutant ${name}: ${kills} kills, first ${first}`);
}
console.error(`seed 294242: ${fixed} fixed + ${cases.length - fixed} seeded`);
process.stdout.write(JSON.stringify(cases));

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [mode, directory, seed, count] = process.argv.slice(2);
const commit = 'fc7754176';
const path = 'src/renderer/context-menu-surfaces.ts';
const sha256 = '2250158084b2a1180782a1d4fdb17378921a4dcb56cc0569a7b8c1b6051286c8';
if (mode !== 'git' && mode !== 'copy') throw new Error(`Unknown oracle mode: ${mode}`);
const bytes = mode === 'copy'
  ? readFileSync(join(directory, path))
  : execFileSync('git', ['-C', directory, 'show', `${commit}:${path}`]);
if (createHash('sha256').update(bytes).digest('hex') !== sha256) {
  throw new Error(`Whole-file SHA-256 mismatch: ${path}`);
}
const source = bytes.toString('utf8').split('\n').slice(94, 99).join('\n');
function compile(text) {
  return new Function(stripTypeScriptTypes(text) + '\nreturn fenced;')();
}
const oracle = compile(source);

const mutations = [
  ['lower-minimum-width', 'Math.max(3, longest + 1)', 'Math.max(2, longest + 1)'],
  ['drop-width-increment', 'Math.max(3, longest + 1)', 'Math.max(3, longest)'],
  ['count-all-backticks', 'Math.max(0, ...(text.match(/`+/g) ?? []).map(run => run.length))',
    '(text.match(/`/g) ?? []).length'],
  ['strip-trailing-lf', '${text}', "${text.endsWith('\\n') ? text.slice(0, -1) : text}"],
];
const mutants = mutations.map(([name, site, replacement]) => {
  if (source.split(site).length !== 2) throw new Error(`Non-unique mutation site: ${name}`);
  return { name, fenced: compile(source.replace(site, () => replacement)), kills: 0, first: null };
});

const cases = [];
const hex = text => Buffer.from(text, 'utf8').toString('hex');
function check(name, body, language, width) {
  // Pass a single argument for the actual default-language caller.
  const args = language === undefined ? [body] : [body, language];
  const output = oracle(...args);
  if (width !== undefined) {
    const fence = '`'.repeat(width);
    const witness = [fence + (language ?? ''), body, fence].join('\n');
    if (output !== witness) throw new Error(`Failed width or output witness: ${name}`);
  }
  for (const mutant of mutants) {
    if (mutant.fenced(...args) !== output) {
      mutant.kills++;
      mutant.first ??= name;
    }
  }
  cases.push({
    name,
    bodyBytes: Buffer.byteLength(body, 'utf8'),
    wire: hex(body) + '\t' + hex(language ?? ''),
    expected: hex(output),
  });
}

check('empty-omitted-language', '', undefined, 3);
check('empty-explicit-language', '', '', 3);
check('plain-code', 'let a = 1;', 'rust', 3);
check('single-tick', 'a`b', 'ts', 3);
check('double-tick', '``b', '', 3);
check('triple-tick', 'a```', '', 4);
check('four-ticks', '````', 'md', 5);
check('largest-run-first', '````` a` ``', '', 6);
check('largest-run-last', '` a`` `````', '', 6);
check('separated-single-ticks', 'a`b`c`d`e', 'cs', 3);
check('trailing-lf', 'let a = 1;\n', '', 3);
check('crlf', 'line1\r\nline2\r\n', 'text', 3);
check('non-bmp', 'a😀```𝄞한글', '日本語', 4);
check('backticks-in-language', 'plain', '`````', 3);
check('opaque-language', 'a', ' x\r\n`\u0000 ', 3);
check('edge-whitespace', '\t  hello  \t\n\n', undefined, 3);
check('lf-only', '\n', '', 3);
check('nul-and-separators', '\u0000\u2028\u2029', 'txt', 3);
check('multi-kib-plain', 'abc한😀\n'.repeat(512), 'text', 3);
check('multi-kib-runs', 'αβ````\r\n'.repeat(1024), 'md', 5);
check('multi-kib-single-run', '`'.repeat(4096), undefined, 4097);

function rng(initial) {
  let state = initial >>> 0;
  return limit => {
    state = (state + 0x6d2b79f5) >>> 0;
    let mixed = Math.imul(state ^ (state >>> 15), state | 1);
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
    return ((mixed ^ (mixed >>> 14)) >>> 0) % limit;
  };
}
const lengths = rng(Number(seed));
const positions = rng(Number(seed) ^ 0x9e3779b9);
const widths = rng(Number(seed) ^ 0x85ebca6b);
const content = rng(Number(seed) ^ 0xc2b2ae35);
const alphabet = ['x', 'a', ' ', '\t', '\n', '\r', '한', 'ü', '👩🏽', 'λ', '\u0000'];
const languages = [undefined, '', 'python', 'c++', 'a`b', 'rust\n', 'λ😀'];

const fixed = cases.length;
for (let index = 0; index < Number(count); index++) {
  const long = index % 128 === 0;
  const size = long ? 4096 + lengths(4096) : lengths(113);
  const scalars = Array.from({ length: size }, () => alphabet[content(alphabet.length)]);
  const runs = Array.from({ length: widths(7) }, () => ({
    offset: positions(size + 1),
    width: 1 + widths(long ? 384 : 12),
  }));
  // Descending offsets preserve the independently chosen insertion positions.
  runs.sort((a, b) => b.offset - a.offset);
  for (const { offset, width } of runs) scalars.splice(offset, 0, '`'.repeat(width));
  check(`seeded-${index}`, scalars.join(''), languages[content(languages.length)]);
}

console.error(`oracle: ${fixed} fixed + ${cases.length - fixed} seeded (seed ${seed}); ${mode} whole SHA-256 1/1`);
for (const { name, kills, first } of mutants) {
  if (kills === 0) throw new Error(`Surviving mutant: ${name}`);
  console.error(`oracle/${name}: killed (${kills} cases; first ${first})`);
}
process.stdout.write(JSON.stringify(cases));

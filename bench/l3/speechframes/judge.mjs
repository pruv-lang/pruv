import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const pin = 'fc7754176';
const sourcePath = 'src/renderer/dictation.ts';
const sha256 = '57b4427442f7b20bf65e5891983a312c16aa3935550cc76796f83b9c6a0b03ea';
const [mode, sourceRoot, seedText, sizeText] = process.argv.slice(2);
if (mode !== 'git' && mode !== 'copy') throw new Error('Expected git or copy source mode');
const raw = mode === 'git'
  ? execFileSync('git', ['-C', sourceRoot, 'show', `${pin}:${sourcePath}`])
  : readFileSync(join(sourceRoot, sourcePath));
const actualHash = createHash('sha256').update(raw).digest('hex');
if (actualHash !== sha256) {
  throw new Error(`${mode} ${sourcePath}: SHA-256 ${actualHash}; expected ${sha256}`);
}
console.error(`oracle ${mode} ${pin}:${sourcePath}: SHA-256 ${actualHash}`);

function replaceOnce(source, from, to) {
  const at = source.indexOf(from);
  if (at === -1 || source.indexOf(from, at + from.length) !== -1) {
    throw new Error(`Expected exactly one cut fragment: ${from}`);
  }
  return source.slice(0, at) + to + source.slice(at + from.length);
}

const lines = raw.toString('utf8').split('\n');
const frameLine = lines[30];
if (frameLine !== 'const FRAME = 480; // 30ms') throw new Error('Unexpected FRAME declaration');
const cut = replaceOnce(
  lines.slice(237, 242).join('\n'),
  'function speechIn(recording: Recording, start: number, end: number): number {',
  'function speechIn(recording, start, end) {',
);
function bind(source) {
  return new Function('flags', 'start', 'end',
    `${frameLine}\n${source}\nreturn speechIn({ speech: flags }, start, end);`);
}
const oracle = bind(cut);
const mutants = [
  ['floor-start', 'Math.ceil(start / FRAME)', 'Math.floor(start / FRAME)'],
  ['partial-end', '(frame + 1) * FRAME <= end', 'frame * FRAME < end'],
  ['exclude-exact-end', '(frame + 1) * FRAME <= end', '(frame + 1) * FRAME < end'],
  ['count-quiet', 'if (recording.speech[frame]) count++', 'count++'],
].map(([name, from, to]) => ({ name, run: bind(replaceOnce(cut, from, to)), kills: 0 }));

const frame = 480;
const cap = 1_920_000;
const flagLimit = 4000;
const fixedFlags = [true, false, true, true];
const allSpeech = Array(flagLimit).fill(true);
const allQuiet = Array(flagLimit).fill(false);
const alternate = Array.from({ length: flagLimit }, (_, i) => i % 2 === 0);
const sparse = Array.from({ length: flagLimit }, (_, i) => i % 37 === 0);
const witnesses = [
  ['first-exact', fixedFlags, 0, 480, 1, 'short'],
  ['first-partial-start', fixedFlags, 1, 480, 0, 'short'],
  ['half-frame-start', fixedFlags, 240, 1440, 1, 'short'],
  ['aligned-two-speech', fixedFlags, 960, 1920, 2, 'short'],
  ['reversed', fixedFlags, 1440, 960, 0, 'short'],
  ['empty-store', [], 0, cap, 0],
  ['empty-window', fixedFlags, 0, 0, 0, 'short'],
  ['one-short-of-exact-end', fixedFlags, 0, 479, 0, 'short'],
  ['half-frame-end', fixedFlags, 0, 1680, 2, 'short'],
  ['end-past-store', fixedFlags, 0, cap, 3],
  ['start-past-store', fixedFlags, 1920, 2400, 0],
  ['alternate', alternate, 0, 10 * frame, 5, 'short'],
  ['all-quiet', allQuiet, 0, 10 * frame, 0, 'short'],
  ['speech-below-threshold', allSpeech, 0, 9 * frame, 9, 'short'],
  ['speech-at-threshold', allSpeech, 0, 10 * frame, 10, 'short'],
  ['speech-above-threshold', allSpeech, 0, 11 * frame, 11, 'short'],
  ['last-frame-exact', alternate, cap - 2 * frame, cap, 1, 'short'],
  ['last-frame-one-short', allSpeech, cap - frame, cap - 1, 0, 'short'],
  ['start-at-cap', allSpeech, cap, cap, 0, 'short'],
  ['long-all-speech', allSpeech, 0, cap, flagLimit, 'long'],
  ['long-all-quiet', allQuiet, 0, cap, 0, 'long'],
  ['long-alternate-remainder', alternate, 1201 * frame + 1, cap - 1, 1399, 'long'],
  ['long-sparse', sparse, 1, 3000 * frame + frame / 2, 81, 'long'],
  ['long-store-bound', alternate.slice(0, 2049), 240, cap, 1024, 'long'],
];

let state = Number(seedText);
const size = Number(sizeText);
if (!Number.isInteger(state) || state < 1 || state > 0xffffffff) {
  throw new Error('Seed must be a nonzero unsigned 32-bit integer');
}
if (!Number.isSafeInteger(size) || size < 0) throw new Error('Invalid seeded case count');
function pick(n) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % n;
}

const cases = [];
function add(name, flags, start, end, known, timing) {
  const expected = oracle(flags, start, end);
  if (known !== undefined && expected !== known) {
    throw new Error(`${name}: fixed witness expects ${known}; oracle returned ${expected}`);
  }
  for (const mutant of mutants) {
    if (mutant.run(flags, start, end) !== expected) {
      mutant.kills++;
      mutant.first ??= name;
    }
  }
  cases.push({
    name,
    expected: String(expected),
    wire: `${start}\t${end}\t${flags.map(Number).join('')}`,
    timing,
  });
}
for (const fixture of witnesses) add(...fixture);

function sampleAt(index) {
  const delta = [-1, 0, 0, 1, frame / 2][pick(5)];
  return Math.max(0, Math.min(cap, index * frame + delta));
}

for (let i = 0; i < size; i++) {
  const length = i % 8 === 0 ? 512 + pick(flagLimit - 511) : pick(129);
  const kind = pick(8);
  const flags = Array.from({ length }, (_, j) => {
    if (kind === 0) return false;
    if (kind === 1) return true;
    if (kind === 2) return j % 2 === 0;
    return pick(8) < kind;
  });
  const anchor = pick(length + 1);
  let start;
  let end;
  switch (i % 7) {
    case 0:
      start = pick(cap + 1);
      end = pick(cap + 1);
      break;
    case 1:
      start = sampleAt(anchor);
      end = sampleAt(anchor + pick(14));
      break;
    case 2:
      start = sampleAt(pick(anchor + 1));
      end = sampleAt(anchor);
      break;
    case 3:
      start = sampleAt(anchor);
      end = sampleAt(pick(anchor + 1));
      break;
    case 4:
      start = sampleAt(anchor);
      end = sampleAt(length + pick(31));
      break;
    case 5:
      start = sampleAt(0);
      end = sampleAt(length);
      break;
    default:
      start = sampleAt(flagLimit - pick(16));
      end = sampleAt(flagLimit - pick(16));
      break;
  }
  add(`seeded-${i}`, flags, start, end);
}
for (const { name, kills, first } of mutants) {
  if (!kills) throw new Error(`Surviving mutant: ${name}`);
  console.error(`mutant ${name}: ${kills} kills, first ${first}`);
}
console.error(`oracle: ${witnesses.length} fixed, ${size} seeded (seed ${seedText}), 0 excluded`);
process.stdout.write(JSON.stringify(cases));

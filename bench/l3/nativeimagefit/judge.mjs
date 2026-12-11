import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const commit = 'fc7754176';
const path = 'src/desktop/browser/fit-image.ts';
const sha256 = '6eb77391396830805c04c8b22a34441a2496d0de4839377463c8d2e5c2c58b97';
const [copy, seed, count] = process.argv.slice(2);
const source = copy ? readFileSync(join(copy, path))
  : execFileSync('git', ['-C', process.env.LAIR_REPO || join(process.env.HOME, 'Projects/lair'),
    'show', `${commit}:${path}`]);
const actual = createHash('sha256').update(source).digest('hex');
if (actual !== sha256) throw Error(`Whole-file SHA-256 mismatch for ${path}: ${actual}`);
const extracted = source.toString('utf8').split('\n').slice(1, 8).join('\n').replace(/^export /, '');

function oracle(code) {
  const fitImage = new Function(stripTypeScriptTypes(code) + '\nreturn fitImage;')();
  return ([width, height, side]) => {
    let sizes = 0;
    const calls = [];
    const resized = {};
    const original = {
      getSize() {
        if (calls.length) throw Error('getSize called after resize');
        sizes++;
        return { width, height };
      },
      resize(options) {
        if (sizes !== 1) throw Error('resize before a single getSize');
        if (Object.keys(options).sort().join(',') !== 'height,quality,width') throw Error('Unexpected resize options');
        calls.push(options);
        return resized;
      },
    };
    const result = fitImage(original, side);
    const arg = calls[0];
    return [sizes, calls.length, Number(result === original), Number(result === resized),
      arg?.width ?? 0, arg?.height ?? 0, arg ? arg.quality : '-'].join(' ');
  };
}

const fixed = [
  ['inclusive-cap', [4, 3, 4], '1 0 1 0 0 0 -'],
  ['half-tie-height', [4, 3, 2], '1 1 0 1 2 2 best'],
  ['half-tie-width', [3, 4, 2], '1 1 0 1 2 2 best'],
  ['height-first-floor', [1, 100, 2], '1 1 0 1 1 2 best'],
  ['width-first-floor', [100, 1, 2], '1 1 0 1 2 1 best'],
  ['square-keep', [80, 80, 80], '1 0 1 0 0 0 -'],
  ['square-resize', [80, 80, 79], '1 1 0 1 79 79 best'],
  ['empty', [0, 0, 1], '1 0 1 0 0 0 -'],
  ['empty-width', [0, 100, 2], '1 1 0 1 1 2 best'],
  ['empty-height', [100, 0, 2], '1 1 0 1 2 1 best'],
  ['below-cap', [7, 8, 20], '1 0 1 0 0 0 -'],
  ['just-over-cap', [11, 10, 10], '1 1 0 1 10 9 best'],
  ['cap-one', [10, 10, 1], '1 1 0 1 1 1 best'],
  ['long-edge-round-down', [44, 11, 15], '1 1 0 1 15 4 best'],
];
const evaluate = oracle(extracted);
for (const [label, row, expected] of fixed) {
  if (evaluate(row) !== expected) throw Error(`Pinned witness changed: ${label}`);
}

const mutantSpecs = [
  ['strict-less-than-keep', /long <= side/, 'long < side', 'inclusive-cap'],
  ['floor-instead-of-round', /Math\.round\(size\.height \* scale\)/, 'Math.floor(size.height * scale)', 'half-tie-height'],
  ['uses-short-edge', /Math\.max\(size\.width, size\.height\)/, 'Math.min(size.width, size.height)', 'height-first-floor'],
  ['drop-one-pixel-floor', /Math\.max\(1, Math\.round\(size\.height \* scale\)\)/, 'Math.round(size.height * scale)', 'width-first-floor'],
  ['quality-good', /quality: 'best'/, "quality: 'good'", 'half-tie-height'],
];
const mutants = mutantSpecs.map(([name, from, to, witness]) => {
  const matches = [...extracted.matchAll(new RegExp(from.source, 'g'))];
  if (matches.length !== 1) throw Error(`${name}: expected one source match, got ${matches.length}`);
  const row = fixed.find(([label]) => label === witness)[1];
  if (oracle(extracted.replace(from, to))(row) === evaluate(row)) throw Error(`${name} survived ${witness}`);
  return [name, witness];
});

let state = Number(seed) >>> 0;
function random(limit) {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return Math.floor(state / 0x100000000 * limit);
}

const generated = Array.from({ length: Number(count) }, (_, index) => {
  const long = 1 + random(65_536);
  const short = random(long);
  const sideChoices = [1, long, long + 1, Math.max(1, long - 1), 1 + random(long)];
  const side = sideChoices[index % sideChoices.length];
  const row = index % 2 === 0 ? [long, short, side] : [short, long, side];
  return [`seed-${index}`, row];
});
const cases = [...fixed, ...generated].map(([label, row]) => ({
  label, input: row.join(' '), expected: evaluate(row),
}));
process.stdout.write(JSON.stringify({ cases, fixed: fixed.length, mutants }));

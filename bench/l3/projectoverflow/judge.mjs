import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, seed, count] = process.argv.slice(2);
const commit = 'fc77541762ba81e87b48a98e6652b2d1523e753c';
const path = 'src/renderer/project-panel.ts';
const sha = '1216468d6127c9d445269592c746c3a98c845af7553d5b46a3559fc07033d7b5';
const blob = copy
  ? readFileSync(join(copy, path))
  : execFileSync('git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'), 'show', `${commit}:${path}`]);
const actualSha = createHash('sha256').update(blob).digest('hex');
if (actualSha !== sha) throw new Error(`${path} SHA-256 mismatch: ${actualSha}`);

const [gap, total, activeWidth, folded, available, hidden] = [144, 146, 147, 148, 150, 153]
  .map(line => blob.toString('utf8').split('\n')[line - 1].trim());
const source = [gap, total, activeWidth, folded, available, hidden].join('\n');
function makeJudge(body) {
  const place = new Function('measure', 'width', 'buttons', 'active',
    `let tailFolded; ${body}\nreturn [tailFolded, moreHidden].map(Number).join(' ');`);
  return ({widths, buttons, active, width, gap, more, tail}) =>
    place({widths, gap, more, tail}, width, buttons, active);
}
const judge = makeJudge(source);

function fixture(label, widths, activeIndex, width, gap, more, tail) {
  const buttons = widths.map((_, i) => ({tab: `tab-${i}`}));
  const active = buttons[activeIndex]?.tab ?? 'missing';
  return {label, widths, buttons, active, width, gap, more, tail};
}
const fixed = [
  fixture('empty-zero-fit', [], -1, 32, 2, 16, 32),
  fixture('empty-spare', [], -1, 32.125, 2, 16, 32),
  fixture('empty-negative-room', [], -1, 31.875, 2, 16, 32),
  fixture('zero-width-single', [0], 0, 4, 4.25, 0, 4),
  fixture('zero-width-multiple', [0, 0, 0], 2, 2.25, 1.125, 3, 0),
  fixture('single-first-no-leading-gap', [16], 0, 16, 1, 12, 0),
  fixture('strict-total-below', [16, 32], 1, 49.375, 1.25, 32, 0),
  fixture('strict-total-equal', [16, 32], 1, 49.25, 1.25, 32, 0),
  fixture('strict-total-above', [16, 32], 1, 49.125, 1.25, 32, 0),
  fixture('strict-active-below', [30, 48], 0, 52.375, 1.25, 17, 4),
  fixture('strict-active-equal', [30, 48], 0, 52.25, 1.25, 17, 4),
  fixture('strict-active-above', [30, 48], 0, 52.125, 1.25, 17, 4),
  fixture('missing-active', [30, 48], -1, 52.125, 1.25, 17, 4),
  fixture('tail-folded-even-when-total-fits-unreserved', [30, 48], 1, 100.125, 1.25, 17, 40),
  fixture('non-dyadic-gap', [1, 1, 2], 2, 4.199999999999999, 0.1, 5, 0),
];

const fixedExpected = [
  '0 1', '0 1', '1 0', '0 1', '0 1', '0 1', '0 1', '0 1', '1 0',
  '0 0', '0 0', '1 0', '0 0', '1 0', '0 1',
];
for (const [i, cs] of fixed.entries()) {
  if (judge(cs) !== fixedExpected[i]) throw new Error(`fixed oracle mismatch: ${cs.label}`);
}

const mutants = [
  ['leading-gap', '(index ? gap : 0)', 'gap'],
  ['inclusive-total', 'total > width - measure.tail', 'total >= width - measure.tail'],
  ['inclusive-active', 'measure.more > width - measure.tail', 'measure.more >= width - measure.tail'],
  ['drop-active-width', 'activeWidth + gap', 'gap'],
  ['strict-more-hidden', 'total <= avail', 'total < avail'],
  ['regroup-width-gap-addition', 'sum + w + (index ? gap : 0)', 'sum + (w + (index ? gap : 0))'],
];
const killed = mutants.map(([name, from, to]) => {
  if (source.split(from).length !== 2) throw new Error(`ambiguous or missing mutant anchor: ${name}`);
  const mutant = makeJudge(source.replace(from, to));
  const witness = fixed.find(cs => judge(cs) !== mutant(cs));
  if (!witness) throw new Error(`survived: ${name}`);
  return [name, witness.label];
});

let state = Number(seed) >>> 0;
function random(max) {
  // Mulberry32. Math.imul makes multiplication explicitly modulo 2^32.
  state = (state + 0x6d2b79f5) | 0;
  let bits = Math.imul(state ^ (state >>> 15), state | 1);
  bits ^= bits + Math.imul(bits ^ (bits >>> 7), bits | 61);
  return ((bits ^ (bits >>> 14)) >>> 0) % max;
}

function generated(i) {
  const length = i % 4 === 0 ? 16 + random(113) : random(16);
  const widths = Array.from({length}, () => random(220));
  const activeIndex = random(length + 1) - 1;
  const gap = random(210) / (i % 3 === 0 ? 10 : 8);
  const more = random(120);
  const tail = random(200) / 4;
  let width = random(40_000) / 8;
  if (i % 4 === 1 || i % 4 === 2) {
    // Bias many samples to both sides of each branch boundary. The oracle
    // still receives raw observations and computes all decisions itself.
    const boundary = i % 4 === 1
      ? widths.reduce((sum, w, index) => sum + w + (index ? gap : 0), 0)
      : (widths[activeIndex] ?? 0) + gap + more;
    width = Math.max(0, boundary + tail + (random(7) - 3) / 8);
  }
  return fixture(`seeded-${i}`, widths, activeIndex, width, gap, more, tail);
}

function row(cs) {
  const {label, widths, buttons, active, width, gap, more, tail} = cs;
  const activeIndex = buttons.findIndex(button => button.tab === active);
  return {label, input: [activeIndex, width, gap, more, tail, ...widths].join(' '), expected: judge(cs)};
}
const cases = fixed.concat(Array.from({length: Number(count)}, (_, i) => generated(i))).map(row);
console.log(JSON.stringify({commit, path, sha, fixed: fixed.length, killed, cases}));

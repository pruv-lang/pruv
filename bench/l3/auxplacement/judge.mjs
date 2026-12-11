import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, seed, count] = process.argv.slice(2);
const path = 'src/desktop/browser/aux-place.ts';
const source = copy ? readFileSync(join(copy, path)) : execFileSync(
  'git', ['-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'),
    'show', 'fc7754176:' + path]);
const sha = createHash('sha256').update(source).digest('hex');
if (sha !== '4c9e3b34cf91b25b67acb9d28c9c38cdfda81ea40582ce05864f5a18beb35d09') {
  throw new Error(`Wrong oracle file hash for ${path}: ${sha}`);
}
const cut = source.toString('utf8').split('\n').slice(4, 29).join('\n');

let displays, primary, allCalls, primaryCalls;
const screen = {
  getAllDisplays() {
    allCalls++;
    return displays.map(workArea => ({workArea}));
  },
  getPrimaryDisplay() {
    primaryCalls++;
    return {workArea: primary};
  },
};
function load(text) {
  const js = stripTypeScriptTypes(text.replace(/^export /gm, ''));
  return new Function('screen', js + '\nreturn {bandFits, primaryFit, keepOnScreen};')(screen);
}
const oracle = load(cut);

const rect = (x, y, width, height) => Object.freeze({x, y, width, height});
const packet = ({x, y, width, height}) => [x, y, width, height].join(',');
function observe(port, input) {
  const {bounds, areas, main, forced} = input;
  displays = areas;
  primary = main;
  if (forced) {
    allCalls = primaryCalls = 0;
    const output = port.primaryFit(bounds);
    if (allCalls !== 0 || primaryCalls !== 1 || output === bounds) {
      throw new Error('Unexpected forced-placement observation');
    }
    return {expected: 'P:' + packet(output)};
  }

  allCalls = primaryCalls = 0;
  const fit = port.bandFits(bounds);
  if (allCalls !== 1 || primaryCalls !== 0) {
    throw new Error('Unexpected bandFits screen calls');
  }

  allCalls = primaryCalls = 0;
  const output = port.keepOnScreen(bounds);
  const same = output === bounds;
  if (allCalls !== 1) throw new Error('Wrapper did not read displays exactly once');
  return {expected: `W:${Number(fit)}:${Number(same)}:${primaryCalls}:${packet(output)}`, fit, same};
}

const inputs = new Map();
const cases = [];
function add(label, bounds, areas, main, forced = false, expectedFit) {
  const input = {bounds, areas, main, forced};
  inputs.set(label, input);
  const {expected, fit, same} = observe(oracle, input);
  if (!forced && (fit !== same || (expectedFit !== undefined && fit !== expectedFit))) {
    throw new Error(`Unexpected classification: ${label}`);
  }
  cases.push({label, input: [forced ? 'P' : 'W', packet(bounds), packet(main),
    ...areas.map(packet)].join(' '), expected});
}

const main = rect(-400, -250, 301, 301);
const miss = rect(500, 700, 300, 200);
const overlap = rect(-375, -230, 300, 400);
const bottom = main.y + main.height - 32;
add('overlap-99', rect(main.x, main.y, 179, 100), [main], main, false, false);
add('overlap-100-top', rect(main.x, main.y, 180, 100), [main], main, false, true);
add('overlap-101', rect(main.x, main.y, 181, 100), [main], main, false, true);
add('one-above', rect(main.x, main.y - 1, 180, 100), [main], main, false, false);
add('exact-bottom', rect(main.x, bottom, 180, 100), [main], main, false, true);
add('one-below', rect(main.x, bottom + 1, 180, 100), [main], main, false, false);
add('later-display', rect(main.x, main.y, 180, 100), [miss, main], main, false, true);
add('overlapping-displays', rect(-390, -229, 240, 500), [main, overlap], main, false, true);
add('no-displays', rect(main.x, main.y, 240, 100), [], main, false, false);
add('oversized', rect(200, 200, 600, 700), [main], main, false, false);
add('forced-odd-rounding', rect(200, 200, 150, 100), [], main, true);
add('fresh-but-equal', rect(-339, -149, 179, 100), [main], main, false, false);
if (cases.at(-1).expected !== 'W:0:0:1:-339,-149,179,100') throw new Error('Bad identity witness');
const high = 2147483647, low = -2147483648;
add('wide-sum-fit', rect(high, high, 1000, 1000), [rect(high, high, 2000, 2000)], main, false, true);
add('wide-sum-miss', rect(low, low, 1000, 1000), [rect(high, high, 2000, 2000)], main, false, false);
add('wide-forced', rect(low, low, 2, 1), [], rect(high, high, high, high), true);
add('empty-primary', rect(0, 0, 100, 100), [], rect(0, 0, 0, 0), true);

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const signed = () => pick(8001) - 4000;
for (let i = 0; i < Number(count); i++) {
  const area = rect(signed(), signed(), 301 + pick(1800), 150 + pick(1600));
  const away = rect(area.x + area.width + 100, area.y + area.height + 100, 200, 100);
  if (i % 5 < 2) {
    const bounds = rect(area.x + pick(area.width - 179), area.y + pick(area.height - 31),
      180 + pick(2500), 32 + pick(1100));
    add(`seed-fit-${i}`, bounds, i % 2 ? [away, area] : [area, away], area, false, true);
  } else if (i % 5 < 4) {
    const width = 1 + pick(1700);
    const left = area.x + pick(area.width - 178);
    const bounds = [
      rect(left, area.y + area.height - 31, width, 41),
      rect(left, area.y - 1, width, 99),
      rect(left, area.y, 1 + pick(179), 1 + pick(1600)),
      rect(area.x + area.width + 1000, area.y, width, 110),
    ][pick(4)];
    add(`seed-miss-${i}`, bounds, i % 2 ? [away, area] : [area], area, false, false);
  } else {
    add(`seed-forced-${i}`, rect(signed(), signed(), pick(2400), pick(2300)), [], area, true);
  }
}

const mutants = [];
if (process.env.AEWX_MUTANTS === '1') {
  for (const [name, from, to, witness] of [
    ['strict-overlap', '>= TITLE_MIN_WIDTH', '> TITLE_MIN_WIDTH', 'overlap-100-top'],
    ['missing-title-band', 'bounds.y + TITLE_BAND', 'bounds.y', 'one-below'],
    ['first-display-only', 'getAllDisplays().some', 'getAllDisplays().slice(0, 1).some', 'later-display'],
    ['missing-clamp', 'Math.min(bounds.width, area.width)', 'bounds.width', 'oversized'],
    ['floor-centering', 'Math.round', 'Math.floor', 'forced-odd-rounding'],
  ]) {
    if (!cut.includes(from)) throw new Error(`Missing mutant site: ${name}`);
    const altered = name === 'floor-centering' ? cut.replaceAll(from, to) : cut.replace(from, to);
    const expected = cases.find(c => c.label === witness).expected;
    if (observe(load(altered), inputs.get(witness)).expected === expected) {
      throw new Error(`Surviving mutant: ${name}`);
    }
    mutants.push([name, witness]);
  }
}
console.log(JSON.stringify({cases, excluded: [], mutants}));

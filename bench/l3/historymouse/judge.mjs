import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, seed, count] = process.argv.slice(2);
function verified(path, expected) {
  const bytes = copy
    ? readFileSync(join(copy, path))
    : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'),
      'show', `fc7754176:${path}`]);
  if (createHash('sha256').update(bytes).digest('hex') !== expected) {
    throw new Error(`Whole-file hash mismatch: ${path}`);
  }
  return bytes.toString('utf8');
}
const lines = verified('src/renderer/session-history-input.ts',
  '91fe22a83fa47c42dbd5b9edf1ac58946873275fc4b36cbc540366f75ae967d8').split('\n');
const source = [lines[7], ...lines.slice(9, 18)].join('\n');
const selector = 'input, textarea, select, [contenteditable]:not([contenteditable="false"]), .xterm, [class*="browser-relay"]';

function compile(text) {
  return new Function('Element', 'remoteScreenOpen', 'requestNav',
    stripTypeScriptTypes(text) + '\nreturn onMouseUp;');
}

const oracle = compile(source);
const mutations = [
  ['swapped-directions', ["'back' : 'forward'", "'forward' : 'back'"]],
  ['veto-non-elements', ['if (target?.closest(SKIP_TARGET))', 'if (!target || target.closest(SKIP_TARGET))']],
  ['no-remote-veto', ['if (remoteScreenOpen()) return;', '']],
  ['no-selector-veto', ['if (target?.closest(SKIP_TARGET)) return;', '']],
  ['accept-button-2', ['event.button !== 3 && event.button !== 4', 'event.button !== 2 && event.button !== 3 && event.button !== 4']],
  ['omit-prevent-default', ['event.preventDefault();', '']],
];
const mutants = mutations.map(([name, [before, after]]) => {
  if (source.split(before).length !== 2) throw new Error(`Non-unique mutation site: ${name}`);
  return { name, run: compile(source.replace(before, after)), kills: 0, first: null };
});

function effects(run, button, remote, observation) {
  const log = [];
  class Element {
    closest(value) {
      if (value !== selector) throw new Error(`Unpinned selector: ${value}`);
      return observation === 1 ? this : null;
    }
  }
  const target = observation === 0 ? null : new Element();
  const listener = run(Element, () => remote, (...args) => log.push(['requestNav', ...args]));
  listener({ button, target, preventDefault: () => log.push(['preventDefault']) });
  return JSON.stringify(log);
}

const verdicts = new Map([
  ['[]', '0'],
  ['[["preventDefault"],["requestNav","back","dom"]]', '1'],
  ['[["preventDefault"],["requestNav","forward","dom"]]', '2'],
]);
const cases = [];
function check(name, button, remote, observation, want) {
  const trace = effects(oracle, button, remote, observation);
  const expected = verdicts.get(trace);
  if (expected === undefined) throw new Error(`${name}: invalid effect sequence ${trace}`);
  if (want !== undefined && expected !== String(want)) {
    throw new Error(`${name}: expected ${want}, got ${trace}`);
  }
  for (const mutant of mutants) {
    if (effects(mutant.run, button, remote, observation) !== trace) {
      mutant.kills++;
      mutant.first ??= name;
    }
  }
  cases.push({ name, wire: [button, Number(remote), observation].join(' '), expected });
}

for (let button = 0; button <= 5; button++) {
  for (const remote of [false, true]) {
    for (const observation of [0, 1, 2]) {
      const want = remote || observation === 1 ? 0 : button === 3 ? 1 : button === 4 ? 2 : 0;
      check(`grid-${button}-${Number(remote)}-${observation}`, button, remote, observation, want);
    }
  }
}

let state = Number(seed) >>> 0;
function word() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return state;
}
const controls = [-32768, -4, -3, -1, 0, 1, 2, 3, 3, 4, 4, 5, 6, 256, 32767, 65539, 2 ** 32 + 4];
const fixed = cases.length;
for (let i = 0; i < Number(count); i++) {
  const button = i % 5 === 0 ? (word() | 0) : controls[(word() >>> 8) % controls.length];
  check(`seeded-${i}`, button, Boolean(word() & 0x10000), (word() >>> 8) % 3);
}

console.error(`oracle: ${fixed} fixed + ${cases.length - fixed} seeded (seed ${seed}); hashes 1/1`);
for (const { name, kills, first } of mutants) {
  if (!kills) throw new Error(`Surviving mutant: ${name}`);
  console.error(`oracle/${name}: killed (${kills} cases; first ${first})`);
}
process.stdout.write(JSON.stringify(cases));

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, seed, count] = process.argv.slice(2);
const path = 'src/renderer/browser-address-lock.ts';
const bytes = copy
  ? readFileSync(join(copy, path))
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'),
    'show', `fc7754176:${path}`]);
const hash = createHash('sha256').update(bytes).digest('hex');
if (hash !== '2e226d4197a6682ea3ffa30a0709b7c3bf7e186cce462f2adab8e2bc6a45c8d0') {
  throw new Error(`Whole-file hash mismatch: ${path}`);
}
const source = bytes.toString('utf8').split('\n').slice(16, 21).join('\n').replace('export ', '');
const compile = text => new Function(stripTypeScriptTypes(text) + '\nreturn addressSubmitMode;')();
const oracle = compile(source);
const mutations = [
  ['trim-lock', 'if (lock)', 'if (lock.trim())'],
  ['trim-owner', '!tab.ownerSessionId', '!tab.ownerSessionId?.trim()'],
  ['missing-tab-moves', 'tab && (!tab.ownerSessionId', '!tab || (!tab.ownerSessionId'],
  ['starting-is-held', "tab.takeover?.state === 'held'", 'tab.takeover !== undefined'],
  ['held-overrides-lock', 'if (lock)', "if (lock && tab?.takeover?.state !== 'held')"],
];
const mutants = mutations.map(([name, site, replacement]) => {
  if (source.split(site).length !== 2) throw new Error(`Non-unique mutation site: ${name}`);
  return { name, call: compile(source.replace(site, replacement)), kills: 0, first: null };
});

const states = [undefined, 'starting', 'held'];
const owners = [undefined, '', 'session'];
const locks = ['', ' \t\n', 'Agent is using this tab'];
const route = new Map([[null, 'null'], ['move', 'move'], ['open', 'open']]);
const hex = text => Buffer.from(text).toString('hex');
const cases = [];

function check(name, hasTab, lock, owner, state, want) {
  const tab = hasTab ? {} : undefined;
  if (hasTab && owner !== undefined) tab.ownerSessionId = owner;
  if (hasTab && state !== undefined) tab.takeover = { state };
  const result = oracle(tab, lock);
  const expected = route.get(result);
  if (expected === undefined || (want !== undefined && expected !== want)) {
    throw new Error(`${name}: got ${expected}; expected ${want}`);
  }
  for (const mutant of mutants) {
    if (mutant.call(tab, lock) !== result) {
      mutant.kills++;
      mutant.first ??= name;
    }
  }
  const wire = [Number(hasTab), hex(lock), Number(owner !== undefined),
    hex(owner ?? ''), states.indexOf(state)].join('\t');
  cases.push({ name, wire, expected });
}

for (const [l, lock] of locks.entries()) {
  check(`no-tab-lock-${l}`, false, lock, undefined, undefined, l === 0 ? 'open' : 'null');
  for (const [o, owner] of owners.entries()) {
    for (const [t, state] of states.entries()) {
      check(`tab-lock-${l}-owner-${o}-takeover-${t}`, true, lock, owner, state,
        l !== 0 ? 'null' : o === 2 && t !== 2 ? 'open' : 'move');
    }
  }
}
check('whitespace-owner', true, '', ' \t\u3000', undefined, 'open');
check('nul-lock', true, '\0', undefined, 'held', 'null');
check('unicode-lock', false, '🧑‍💻', undefined, undefined, 'null');

let rng = Number(seed) >>> 0;
function word() {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return rng >>> 8;
}
const pick = list => list[word() % list.length];
function raw() {
  const length = word() % 32;
  let text = '';
  for (let i = 0; i < length; i++) {
    const scalar = word() % (0x110000 - 0x800);
    text += String.fromCodePoint(scalar >= 0xd800 ? scalar + 0x800 : scalar);
  }
  return text;
}
const fixed = cases.length;
for (let i = 0; i < Number(count); i++) {
  const hasTab = word() % 4 !== 0;
  const lock = pick(['', '', ' ', '\0', '한글', raw()]);
  const owner = hasTab ? pick([undefined, '', ' ', 'session', '\u00a0', 'e\u0301', raw()]) : undefined;
  const state = hasTab ? pick(states) : undefined;
  check(`seeded-${i}`, hasTab, lock, owner, state);
}

console.error(`oracle ${copy ? 'copy' : 'Git'}: ${fixed} fixed + ${cases.length - fixed} seeded (seed ${seed}); hash ${hash}`);
for (const { name, kills, first } of mutants) {
  if (!kills) throw new Error(`Surviving mutant: ${name}`);
  console.error(`oracle/${name}: killed (${kills} cases; first ${first})`);
}
process.stdout.write(JSON.stringify(cases));

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, seed, count] = process.argv.slice(2);
const path = 'src/renderer/browser-manage-sync.ts';
const bytes = copy
  ? readFileSync(join(copy, path))
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'),
    'show', `fc7754176:${path}`]);
const hash = createHash('sha256').update(bytes).digest('hex');
if (hash !== '6d223a63cb823fcf913b73acef02738a396323982a8269c1c471363c39ffec70') {
  throw new Error(`Whole-file hash mismatch: ${path}`);
}
const source = bytes.toString('utf8').split('\n').slice(13, 18).join('\n').replace('export ', '');
const compile = text => new Function(stripTypeScriptTypes(text) + '\nreturn sameStore;')();
const oracle = compile(source);
const mutations = [
  ['shared-before-origins', "  if (change.kind === 'origins')", "  if (mode === 'shared') return true;\n  if (change.kind === 'origins')"],
  ['storage-checks-key', "if (change.kind === 'storage') return true;", "if (change.kind === 'storage') return change.key === key;"],
  ['null-is-shared', "|| mode === 'shared'", "|| mode === 'shared' || mode === null"],
  ['normalize-key', 'change.key === key', 'change.key.normalize() === key.normalize()'],
];
const mutants = mutations.map(([name, site, replacement]) => {
  if (!source.includes(site)) throw new Error(`Missing mutation site: ${name}`);
  return { name, call: compile(source.replaceAll(site, replacement)), kills: 0, first: null };
});

const kinds = ['origins', 'site', 'vault', 'clear', 'storage'];
const modes = [null, 'project', 'shared'];
const hex = text => Buffer.from(text).toString('hex');
const cases = [];

function check(name, kind, changedKey, key, mode, want) {
  const change = { kind, key: changedKey };
  const expected = oracle(change, key, mode);
  if (want !== undefined && expected !== want) {
    throw new Error(`${name}: got ${expected}; expected ${want}`);
  }
  for (const mutant of mutants) {
    if (mutant.call(change, key, mode) !== expected) {
      mutant.kills++;
      mutant.first ??= name;
    }
  }
  const wire = [kinds.indexOf(kind), hex(changedKey), hex(key), modes.indexOf(mode)].join('\t');
  cases.push({ name, wire, expected: String(expected) });
}

const keyPairs = [
  ['project-a', 'project-a'], ['project-a', 'project-b'],
  ['', ''], ['', 'project-a'], ['Project', 'project'], ['é', 'e\u0301'],
  ['🧑‍💻\0folder', '🧑‍💻\0folder'], [' long\tkey ', 'long\tkey'],
];
for (const kind of kinds) {
  for (const [m, mode] of modes.entries()) {
    for (const [p, [changed, key]] of keyPairs.entries()) {
      check(`${kind}-mode-${m}-keys-${p}`, kind, changed, key, mode,
        kind === 'storage' || changed === key || (kind !== 'origins' && mode === 'shared'));
    }
  }
}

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
  const kind = pick(kinds);
  const mode = pick(modes);
  const value = raw();
  const [changed, key] = pick([...keyPairs, [value, value], [value, value + 'x'], [value, raw()]]);
  check(`seeded-${i}`, kind, changed, key, mode);
}

console.error(`oracle ${copy ? 'copy' : 'Git'}: ${fixed} fixed + ${cases.length - fixed} seeded (seed ${seed}); hash ${hash}`);
for (const { name, kills, first } of mutants) {
  if (!kills) throw new Error(`Surviving mutant: ${name}`);
  console.error(`oracle/${name}: killed (${kills} cases; first ${first})`);
}
process.stdout.write(JSON.stringify(cases));

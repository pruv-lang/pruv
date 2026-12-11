import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';
import assert from 'node:assert/strict';

const revision = 'fc77541762ba81e87b48a98e6652b2d1523e753c';
const sourcePath = 'src/renderer/browser-evidence.ts';
const pinnedHash = '5811eff936cfc3f0fbee8c55f13f7e5ecca8772b7aa2e56c3521ea4bb10461c1';
const [mode, path, seedText, countText] = process.argv.slice(2);
const source = mode === 'copy'
  ? readFileSync(join(path, sourcePath))
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'),
    'show', `${revision}:${sourcePath}`]);
const hash = createHash('sha256').update(source).digest('hex');
assert.equal(hash, pinnedHash, `${mode} Lair full source SHA-256`);

const declaration = source.toString('utf8').split('\n').slice(302, 310).join('\n');
const signature = 'function usedTabs(turn: Turn): { tabId: string; url: string }[] {';
assert.ok(declaration.startsWith(signature + '\n') && declaration.endsWith('\n}'));
const usedTabs = new Function(stripTypeScriptTypes(declaration) + '\nreturn usedTabs;')();

const step = (tabId, url, op = 'navigate') => ({
  ...(tabId === undefined ? {} : { tabId }),
  ...(url === undefined ? {} : { url }),
  op,
});
const absent = undefined;
const turnOf = steps => ({ browser: { steps } });
const fixed = [
  ['absent-browser', {}, []],
  ['absent-steps', { browser: {} }, []],
  ['empty-steps', turnOf([]), []],
  ['empty-ids', turnOf([step(absent, 'u'), step('', 'v', 'handoff-end')]), []],
  ['first-appearance-without-url', turnOf([step('plain', absent), step('empty', '')]),
    [['plain', ''], ['empty', '']]],
  ['numeric-first-seen-order', turnOf([step('10', 'u'), step('2', 'u'), step('1', 'u'), step('01', 'u')]),
    [['10', 'u'], ['2', 'u'], ['1', 'u'], ['01', 'u']]],
  ['empty-url-retains', turnOf([step('a', 'u'), step('a', ''), step('a', absent), step('a', '')]),
    [['a', 'u']]],
  ['interleaved-refresh-in-place', turnOf([step('z', 'z1'), step('a', 'a1'), step('z', 'z2'), step('a', '')]),
    [['z', 'z2'], ['a', 'a1']]],
  ['only-human-shows-up', turnOf([step('human', 'h', 'takeover-start')]), [['human', 'h']]],
  ['late-human-refresh', turnOf([step('a', 'v1'), step('b', 'v1'), step('a', 'v2', 'takeover-end')]),
    [['a', 'v2'], ['b', 'v1']]],
  ['whitespace-nul-unicode', turnOf([step(' ', '\0'), step('\0', ' '), step('é', '💡'), step('e\u0301', '💡'),
    step(' ', ' \t'), step('\0', ''), step('__proto__', '\n'), step('constructor', '🦀')]),
    [[' ', ' \t'], ['\0', ' '], ['é', '💡'], ['e\u0301', '💡'], ['__proto__', '\n'], ['constructor', '🦀']]],
  ['all-unique-64', turnOf(Array.from({ length: 64 }, (_, i) => step(`id-${i}`, 'shared'))),
    Array.from({ length: 64 }, (_, i) => [`id-${i}`, 'shared'])],
  ['all-same-64', turnOf(Array.from({ length: 64 }, (_, i) => step('id', i % 2 ? '' : `value-${i}`))),
    [['id', 'value-62']]],
];

const humanOps = ['handoff-start', 'handoff-end', 'takeover-start', 'takeover-end'];
const ids = ['a', 'b', 'z', '2', '10', '0', '01', '4294967294', '4294967295', '__proto__', 'constructor',
  ' ', ' \t', '\0', '\0x', '💡', 'é', 'e\u0301', 'a'.repeat(80), '-', 'same;id,with\nseparators'];
const urls = [absent, '', '', 'https://ex.test/path', 'https://ex.test/path#new', ' ', '\n', '\0',
  '🦀', 'é', 'e\u0301', 'v'.repeat(130), 'same;url,with\nseparators'];
const seed = Number(seedText);
const count = Number(countText);
assert.ok(Number.isInteger(seed) && seed > 0 && seed <= 0xffffffff);
assert.ok(Number.isInteger(count) && count >= 20_000);
let state = seed;
function draw(limit) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % limit;
}

function generated(which) {
  const profile = which % 8;
  if (profile === 0 && draw(10) === 0) return {};
  if (profile === 1 && draw(10) === 0) return { browser: {} };
  const n = profile === 2 ? draw(65) : draw(25);
  const steps = [];
  const oneId = ids[draw(ids.length)];
  for (let i = 0; i < n; i++) {
    let id = ids[draw(profile === 3 ? 3 : ids.length)];
    if (profile === 4) id = `id-${i}-${id}`;
    if (profile === 5) id = oneId;
    if (draw(12) === 0) id = absent;
    else if (draw(12) === 0) id = '';
    const url = urls[draw(profile === 6 ? 4 : urls.length)];
    const op = draw(profile === 7 ? 2 : 5) === 0 ? humanOps[draw(humanOps.length)] : 'navigate';
    steps.push(step(id, url, op));
  }
  return turnOf(steps);
}

const hex = value => value === undefined ? '-' : Buffer.from(value, 'utf8').toString('hex');
function wireInput(turn) {
  if (!turn.browser) return '!';
  if (!turn.browser.steps) return '?';
  return turn.browser.steps.map(step => `${hex(step.tabId)},${hex(step.url)},${+humanOps.includes(step.op)}`).join(';');
}
function judged(name, turn, expected) {
  const rows = usedTabs(turn).map(({ tabId, url }) => [tabId, url]);
  if (expected) assert.deepEqual(rows, expected, name);
  assert.ok(rows.length <= (turn.browser?.steps?.length ?? 0), name);
  return JSON.stringify({ name, input: wireInput(turn),
    output: rows.map(([id, url]) => `${hex(id)},${hex(url)}`).join(';'), rows: rows.length });
}

const corpus = fixed.map(([name, turn, expected]) => judged(name, turn, expected));
for (let i = 0; i < count; i++) {
  corpus.push(judged(`seed-${seed}-${i}`, generated(i)));
}
process.stdout.write(corpus.join('\n') + '\n');
console.error(`JS ${process.version}; Lair ${revision}; pin ${hash} (${mode}); seed ${seed}; ${fixed.length} fixed + ${count} generated`);

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, seed, count] = process.argv.slice(2);
const path = 'src/desktop/browser/chrome/tab-id.ts';
const source = copy ? readFileSync(join(copy, path)) : execFileSync(
  'git', ['-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'),
    'show', 'fc7754176:' + path]);
const sha = createHash('sha256').update(source).digest('hex');
if (sha !== 'e423e129246598be8367ab205a877a6290808b538ca2945e3da04fbaefa806dc') {
  throw new Error(`Wrong oracle file hash for ${path}: ${sha}`);
}
const lines = source.toString('utf8').split('\n');
const cut = [lines[1], lines[3], ...lines.slice(7, 15)].join('\n');
const load = text => import('data:text/javascript;base64,' +
  Buffer.from(stripTypeScriptTypes(text)).toString('base64'));
const oracle = await load(cut);

const hex = value => Buffer.from(value, 'utf8').toString('hex');
const cases = [];
function add(label, id) {
  const isString = typeof id === 'string';
  const pred = isString ? Number(oracle.isChromeTabId(id)) : '-';
  const target = oracle.parseChromeTabId(id);
  const expected = target ? `${pred}:${hex(target.browserId)}:${target.tabId}` : `${pred}:-`;
  cases.push({label, input: `${Number(isString)}x${isString ? hex(id) : ''}`, expected});
}

for (const [label, id] of [
  ['null', null], ['undefined', undefined], ['numeric', 4], ['boolean', false],
  ['array', ['chrome:a:1']], ['object', {id: 'chrome:a:1'}],
  ['boxed-string', new String('chrome:a:1')], ['empty', ''],
  ['bad-prefix', 'Chrome:a:1'], ['prefix-only', 'chrome:'], ['no-separator', 'chrome:a'],
  ['empty-browser', 'chrome::1'], ['empty-number', 'chrome:a:'],
  ['last-colon', 'chrome:a::b:15'], ['colon-browser', 'chrome:::0'],
  ['retained-space', 'chrome: \u00a0😀\uFEFF :1'], ['astral', 'chrome:😀:27'],
  ['only-js-trim', 'chrome:\uFEFF\u0020\u0009\u000A\u000B\u000C\u000D\u00A0\u1680' +
    '\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200A' +
    '\u2028\u2029\u202F\u205F\u3000:1'],
  ['non-js-nel', 'chrome:\u0085:1'], ['non-js-mvs', 'chrome:\u180e:1'],
  ['zero', 'chrome:a:0'], ['leading-zero', 'chrome:a:01'], ['multiple-zeroes', 'chrome:a:00'],
  ['plus', 'chrome:a:+1'], ['negative-zero', 'chrome:a:-0'], ['negative', 'chrome:a:-1'],
  ['exponent', 'chrome:a:1e2'], ['newline', 'chrome:a:1\n'], ['number-space', 'chrome:a:1 '],
  ['unicode-digit', 'chrome:a:٢'], ['mixed-digit', 'chrome:a:1２'],
  ['safe-minus-one', 'chrome:a:9007199254740990'], ['safe-max', 'chrome:a:9007199254740991'],
  ['unsafe', 'chrome:a:9007199254740992'], ['unsafe-neighbor', 'chrome:a:9007199254740993'],
  ['i64-overflow', 'chrome:a:9223372036854775808'], ['huge', 'chrome:a:' + '9'.repeat(400)],
]) add(label, id);

const excluded = [];
for (const [label, id, accepted] of [
  ['lone-high', 'chrome:\uD800:1', true],
  ['lone-low', 'chrome:\uDC00:2', true],
  ['lone-in-number', 'chrome:b:1\uD800', false],
]) {
  const target = oracle.parseChromeTabId(id);
  const browserId = id.slice(7, id.lastIndexOf(':'));
  if (!oracle.isChromeTabId(id) || Boolean(target) !== accepted ||
      (target && (target.browserId !== browserId || target.tabId !== Number(id.at(-1))))) {
    throw new Error(`Unexpected surrogate witness: ${label}`);
  }
  excluded.push(label);
}

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}

for (let i = 0; i < Number(count); i++) {
  const browser = ['node', ' host ', 'α::β', '😀', ':', ' B\uFEFF'][pick(6)] + pick(1000);
  const tab = String(pick(9007199) * 1000000000 + pick(1000000000));
  const good = `chrome:${browser}:${tab}`;
  if (i % 2 === 0) {
    add(`seed-valid-${i}`, good);
  } else {
    const bad = [good.slice(7), `chrome:${browser}`, `chrome:\uFEFF:${tab}`, `chrome:${browser}:0${tab}`,
      good + '\n', good + '٢', `chrome:${browser}:9${tab.padStart(16, '0')}`, null];
    add(`seed-near-${i}`, bad[pick(bad.length)]);
  }
}
const mutants = [];
if (process.env.AEWX_MUTANTS === '1') {
  for (const [name, from, to, witness] of [
    ['first-colon', "lastIndexOf(':')", "indexOf(':')", 'last-colon'],
    ['trimmed-output', 'browserId: rest.slice(0, at)', 'browserId: rest.slice(0, at).trim()', 'retained-space'],
    ['allow-leading-zero', String.raw`(0|[1-9]\d*)`, String.raw`\d+`, 'leading-zero'],
    ['unchecked-safe-integer', 'Number.isSafeInteger(tabId)', 'Number.isInteger(tabId)', 'unsafe'],
  ]) {
    if (cut.split(from).length !== 2) throw new Error(`Mutant site is not unique: ${name}`);
    const changed = await load(cut.replace(from, to));
    const fixture = cases.find(c => c.label === witness);
    const id = Buffer.from(fixture.input.slice(2), 'hex').toString('utf8');
    const target = changed.parseChromeTabId(id);
    const output = target ? `1:${hex(target.browserId)}:${target.tabId}` : '1:-';
    if (fixture.expected === output) throw new Error(`Surviving mutant: ${name}`);
    mutants.push([name, witness]);
  }
}
console.log(JSON.stringify({cases, excluded, mutants}));

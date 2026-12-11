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
const logic = verified('src/renderer/session-working.ts',
  'dbb98db394897c03ed979a028295a7769eda18e5fec3bf84847b68392d178e2b');
const contracts = verified('src/shared/contracts.ts',
  'b67d829ddb756ae1d0b05cae1476e3d5e69544ff4968b2a161d836a138f2388d');
const source = logic.split('\n').slice(3, 10).join('\n').replaceAll('export ', '');
const statuses = [...contracts.match(/^export type TurnStatus = (.*);$/m)[1].matchAll(/'([^']+)'/g)]
  .map(match => match[1]);
statuses.push('idle', 'new-status', 'Running', 'stopping ', 'waiting_approval', 'running\0', '', '대기');

const compile = text => new Function(stripTypeScriptTypes(text)
  + '\nreturn [isBusy, isWorking, isRowWorking];')();
const oracle = compile(source);
const mutations = [
  ['omit-stopping', ", 'stopping'", ''],
  ['lose-compaction', ' || summary.compacting === true', ''],
  ['zero-is-active', 'Boolean(summary.delegating)', 'summary.delegating !== undefined'],
  ['animate-approval-row', " && summary.status !== 'waiting-approval'", ''],
];
const mutants = mutations.map(([name, site, replacement]) => {
  if (source.split(site).length !== 2) throw new Error(`Non-unique mutation site: ${name}`);
  return { name, lane: compile(source.replace(site, replacement)), kills: 0, first: null };
});

const binary = Buffer.alloc(8);
function bits(value) {
  binary.writeDoubleBE(value);
  return binary.toString('hex');
}

function verdict(lane, summary) {
  return lane.map(fn => Number(fn(summary))).join(' ');
}

const cases = [];
function check(name, status, compacting, delegating, want) {
  const summary = { status };
  if (compacting !== undefined) summary.compacting = compacting;
  if (delegating !== undefined) summary.delegating = delegating;
  const expected = verdict(oracle, summary);
  if (want !== undefined && expected !== want) throw new Error(`${name}: got ${expected}; expected ${want}`);
  for (const mutant of mutants) {
    if (verdict(mutant.lane, summary) !== expected) {
      mutant.kills++;
      mutant.first ??= name;
    }
  }
  const wire = [Buffer.from(status).toString('hex'), Number(compacting !== undefined), Number(compacting === true),
    Number(delegating !== undefined), bits(delegating ?? 0)].join('\t');
  cases.push({ name, wire, expected });
}

check('running', 'running', undefined, undefined, '1 1 1');
check('stopping', 'stopping', undefined, undefined, '1 1 1');
check('approval-with-delegation', 'waiting-approval', false, 2, '1 1 0');
check('idle-with-delegation', 'idle', undefined, 2, '0 1 1');
check('idle-with-compaction', 'idle', true, undefined, '1 1 1');
check('idle-with-absent-delegation', 'idle', undefined, undefined, '0 0 0');
check('idle-with-zero-delegation', 'idle', false, 0, '0 0 0');
check('idle-with-nan-delegation', 'idle', false, NaN, '0 0 0');
check('near-miss-approval', 'waiting_approval', undefined, 2, '0 1 1');
const compactions = [undefined, false, true];
const delegations = [undefined, 0, -0, 1, 2, -1, 0.5, Number.MIN_VALUE, NaN, Infinity, -Infinity];
for (const [s, status] of statuses.entries()) {
  for (const [c, compacting] of compactions.entries()) {
    for (const [d, delegating] of delegations.entries()) {
      check(`cross-${s}-${c}-${d}`, status, compacting, delegating);
    }
  }
}

let state = Number(seed) >>> 0;
function word() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return state;
}
const pick = list => list[(word() >>> 8) % list.length];
function randomDouble() {
  binary.writeUInt32BE(word(), 0);
  binary.writeUInt32BE(word(), 4);
  return binary.readDoubleBE();
}
const fixed = cases.length;
for (let i = 0; i < Number(count); i++) {
  const status = i % 4 === 0 ? `running-${word().toString(16)}` : pick(statuses);
  check(`seeded-${i}`, status, pick(compactions), i % 3 === 0 ? randomDouble() : pick(delegations));
}

console.error(`oracle: ${fixed} fixed + ${cases.length - fixed} seeded (seed ${seed}); hashes 2/2`);
for (const { name, kills, first } of mutants) {
  if (!kills) throw new Error(`Surviving mutant: ${name}`);
  console.error(`oracle/${name}: killed (${kills} cases; first ${first})`);
}
process.stdout.write(JSON.stringify(cases));

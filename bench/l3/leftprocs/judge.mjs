import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [file, seed, random, runner, lane] = process.argv.slice(2);
const source = file === '-' ? execFileSync('git', [
  '-C', '/Users/spica4345/Projects/lair', 'show',
  '85998d42:src/backend/system-resources/leftovers.ts',
]) : readFileSync(file);
const prefix = Buffer.from('blob ' + source.length + '\0');
assert.equal(createHash('sha1').update(prefix).update(source).digest('hex'),
  'b7ac2617a38104a48e97338391196bd35a77f21b', 'Lair source differs from the pinned blob');
const ts = source.toString('utf8');
assert.equal(ts.trimEnd().split('\n').length, 47);
const js = stripTypeScriptTypes(ts.replace(/^import type .*;\r?\n/gm, ''));
const { selectLeftovers, summarizeLeftovers } =
  await import('data:text/javascript;base64,' + Buffer.from(js).toString('base64'));

const self = process.pid;
const row = (pid = -1, pgid = -10, start = 10_000, memory = 5) =>
  ({ pid, pgid, start, memory, startText: String(start) });
const root = (fields = {}) =>
  ({ pid: -10, groupLeader: true, startedAtMs: 10_000, endedAtMs: 11_000, ...fields });
const running = owner => owner === 'running';

const fixtures = [
  [[], []],
  [[], [root()]],
  [[row()], []],
  [[row(-1, -10, null), row(-2, -10, 7999), row(-3, -10, 8000)], [root()]],
  [[row(-1, -10, 13_000), row(-2, -10, 13_001)], [root()]],
  [[row(-1, -10, 13_001)], [root()]],
  [[row(), row(-10, -20)], [root()]],
  [[row()], [root({ owner: 'running' })]],
  [[row()], [root({ owner: 'stopped' })]],
  [[row(self), row(-2)], [root()]],
  [[row(), row(-2)], [root()], [root({ pid: -1 })]],
  [[row(self), row(-1, -10, 13_001)], [root()]],
  [[row(), row(-2, -10, 13_001)], [root()], [root({ pid: -1 })]],
  [[row()], [root({ groupLeader: false })]],
  [[row()], [root({ endedAtMs: undefined })]],
  [[row(-1, -10, 10_000, 0), row(-1, -10, 10_100, 99), row(-2, -10, 10_200, 2 ** 40)], [root()]],
  [[row(-1, -10), row(-1, -20), row(-2, -10), row(-3, -20)],
    [root({ pid: -20 }), root(), root({ pid: -20 })]],
];
const boundary = fixtures.length;

let state = Number(seed) >>> 0;
const rand = n => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
};
const pid = () => rand(12) ? -1 - rand(14) : self;
const group = () => -8 - rand(12);
const timestamp = () => 6000 + rand(11_000);
for (let i = 0; i < Number(random); i++) {
  const table = Array.from({ length: rand(30) }, () =>
    row(pid(), group(), rand(5) ? timestamp() : null, rand(100_000)));
  const ended = Array.from({ length: rand(12) }, () => root({
    pid: group(), groupLeader: rand(5) !== 0, startedAtMs: timestamp(),
    endedAtMs: rand(5) ? timestamp() : undefined,
    owner: [undefined, 'running', 'stopped'][rand(3)],
  }));
  const live = Array.from({ length: rand(5) }, () => root({ pid: pid() }));
  fixtures.push([table, ended, live]);
}

const col = values => [values.length, ...values.map(Number)].join(' ');
const requests = [];
for (const [table, ended, live = []] of fixtures) {
  const selected = selectLeftovers(table, ended, live, running);
  // Memory and startText can coincide across rows, so tag each row through the
  // oracle's unchanged startText field to recover the exact source index.
  const tagged = table.map((r, i) => ({ ...r, startText: String(i) }));
  const pairs = selectLeftovers(tagged, ended, live, running)
    .flatMap(item => [Number(item.startText), ended.indexOf(item.root)]);
  const columns = [
    table.map(r => r.pid), table.map(r => r.pgid), table.map(r => r.start !== null),
    table.map(r => r.start ?? 0), ended.map(r => r.groupLeader), ended.map(r => r.pid),
    ended.map(r => r.endedAtMs !== undefined), ended.map(r => r.endedAtMs ?? 0),
    ended.map(r => r.startedAtMs), ended.map(r => r.owner !== undefined && running(r.owner)),
    live.map(r => r.pid),
  ];
  requests.push([['select', ...columns.map(col), self].join(' '), pairs]);
  const { count, memory } = summarizeLeftovers(selected);
  requests.push([['summary', col(pairs.filter((_, i) => i % 2 === 0)), col(table.map(r => r.memory))]
    .join(' '), [count, memory]]);
}

const repeated = [1, 0, 1];
const memory = [0, 2 ** 40];
const repeatedSummary = summarizeLeftovers(repeated.map(i => ({ memory: memory[i] })));
requests.push([['summary', col(repeated), col(memory)].join(' '),
  [repeatedSummary.count, repeatedSummary.memory]]);

const result = spawnSync(runner, ['cases', lane], {
  input: requests.map(([input]) => input).join('\n') + '\n',
  encoding: 'utf8', maxBuffer: 32 * 1024 * 1024, timeout: 120_000,
});
if (result.error) throw result.error;
assert.equal(result.status, 0, result.stderr || result.signal);
const outputs = result.stdout.trimEnd().split('\n').map(JSON.parse);
assert.equal(outputs.length, requests.length);
let differences = 0;
outputs.forEach((actual, i) => {
  const [input, expected] = requests[i];
  if (JSON.stringify(actual) !== JSON.stringify(expected)) {
    if (differences < 5) console.error({ i, input, expected, actual });
    differences++;
  }
});
console.log(JSON.stringify({ boundary, random: fixtures.length - boundary,
  requests: requests.length, differences }));

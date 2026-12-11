import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { compileFunction } from 'node:vm';

const source = readFileSync(0);
assert.equal(createHash('sha256').update(source).digest('hex'),
  '1f38a43acdec877713c835f30cad864ff444092e8667629ab2b0ebbf88b2bcf5');
const lines = source.toString('utf8').split('\n');
const block = lines.slice(29, 37).join('\n');
assert.equal(lines[29].trim(), 'let at = await linuxParentOf(pid);');
assert.equal(lines[36].trim(), "if (!mine) return t('desktop.update.otherRunning');");
const classify = compileFunction(`
  return (async () => {
    for (const pid of [candidate]) {
      ${block}
    }
    return null;
  })();
`, ['candidate', 'linuxParentOf', 'access', 'process', 't']);

const parent = (pid, value) => ['P', pid, value];
const exists = (pid, value) => ['E', pid, value];
const candidate = 20;
const app = 900;
const skip = 'Skip';
const other = 'OtherRunning';

function chain(first, depth, end, candidatePid = candidate) {
  const steps = [parent(candidatePid, first)];
  for (let n = 1; n <= depth; n++) {
    const pid = first + n - 1;
    steps.push(parent(pid, n === depth ? end : pid + 1));
  }
  return steps;
}

// Each fixed witness states the verdict and the full script actually consumed.
const cases = [];
function witness(name, verdict, script, candidatePid = candidate, appPid = app) {
  cases.push({ name, verdict, script, candidatePid, appPid });
}

witness('first_missing_vanished', skip, [parent(candidate, null), exists(candidate, false)]);
witness('first_missing_live', other, [parent(candidate, null), exists(candidate, true)]);
witness('later_missing', other, [parent(candidate, 21), parent(21, null)]);
witness('parent_zero', other, [parent(candidate, 0)]);
witness('parent_one', other, [parent(candidate, 1)], candidate, 1);
witness('immediate_match', skip, [parent(candidate, app)]);
witness('second_match', skip, chain(21, 1, app));
witness('match_check_64', skip, chain(21, 63, app));
witness('self_value_read_at_64', other, chain(21, 64, app));
witness('missing_value_read_at_64', other, chain(21, 64, null));
witness('terminator_value_read_at_64', other, chain(21, 64, 1));
witness('nonmatching_value_read_at_64', other, chain(21, 64, 85));
witness('nonmatching_ends_at_one', other, chain(21, 3, 1));
witness('stable_cycle', other, [
  parent(candidate, 21),
  ...Array.from({ length: 64 }, (_, n) => n % 2 ? parent(22, 21) : parent(21, 22)),
]);
witness('cycle_then_match', skip, [
  parent(candidate, 21), parent(21, 22), parent(22, 21), parent(21, app),
]);
witness('candidate_read_again_then_missing', other, [
  parent(candidate, candidate), parent(candidate, null),
]);
witness('wide_adjacent_pid', skip,
  [parent(Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER - 1)],
  Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER - 1);
const fixedCount = cases.length;

const seededCount = Number(process.argv[2]);
let state = Number(process.argv[3]);
assert(Number.isInteger(state) && state > 0 && state <= 0xffffffff);
assert(Number.isSafeInteger(seededCount) && seededCount >= 20000);

function random(bound) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % bound;
}

for (let i = 0; i < seededCount; i++) {
  const first = 10 + random(60_000);
  const candidatePid = first + 100;
  const appPid = first + 101;
  const depth = random(64);
  const name = `seeded_${i}`;
  let verdict = other;
  let script;
  switch (random(6)) {
    case 0:
      verdict = skip;
      script = depth === 0 ? [parent(candidatePid, appPid)]
        : chain(first, depth, appPid, candidatePid);
      break;
    case 1: {
      const live = random(2) === 1;
      verdict = live ? other : skip;
      script = [parent(candidatePid, null), exists(candidatePid, live)];
      break;
    }
    case 2: {
      const terminal = [null, 0, 1][random(3)];
      script = chain(first, 1 + depth, terminal, candidatePid);
      break;
    }
    case 3:
      script = chain(first, 64, appPid, candidatePid);
      break;
    case 4:
      // The same PID can yield different answers on successive calls.
      verdict = skip;
      script = [
        parent(candidatePid, first),
        ...Array.from({ length: depth }, () => parent(first, first)),
        parent(first, appPid),
      ];
      if (depth === 63) verdict = other;
      break;
    case 5:
      script = [
        parent(candidatePid, first),
        ...Array.from({ length: 64 }, (_, n) =>
          n % 2 ? parent(first + 1, first) : parent(first, first + 1)),
      ];
      break;
  }
  witness(name, verdict, script, candidatePid, appPid);
}

function traceText(requests) {
  return requests.map(([kind, pid]) => ` ${kind} ${pid}`).join('');
}

function encode({ candidatePid, appPid, script }) {
  const steps = script.flatMap(([kind, pid, value]) =>
    [kind, pid, value === null ? '-' : typeof value === 'boolean' ? Number(value) : value]);
  return [candidatePid, appPid, script.length, ...steps].join(' ');
}

const output = [];
for (const fixture of cases) {
  const { name, verdict, script, candidatePid, appPid } = fixture;
  const requests = [];
  function observe(kind, pid) {
    const next = script[requests.length];
    requests.push([kind, pid]);
    assert(next && next[0] === kind && next[1] === pid, `${name}: unexpected ${kind} ${pid}`);
    return next[2];
  }
  const observed = await classify(candidatePid, async pid => observe('P', pid), async path => {
    assert.equal(path, `/proc/${candidatePid}`);
    if (!observe('E', candidatePid)) throw new Error('missing');
  }, { pid: appPid }, key => {
    assert.equal(key, 'desktop.update.otherRunning');
    return other;
  });
  assert.equal(observed === null ? skip : observed, verdict, name);
  const expected = verdict + traceText(requests);
  assert.equal(expected, verdict + traceText(script), `${name}: incomplete trace`);
  output.push({ name, input: encode(fixture), expected });
}
process.stdout.write(JSON.stringify({ fixedCount, cases: output }));

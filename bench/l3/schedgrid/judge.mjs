import assert from 'node:assert/strict';
import fs from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import path from 'node:path';
import vm from 'node:vm';

const [copy, casesPath] = process.argv.slice(2);
const file = 'src/backend/automation/runner.ts';
const ranges = [[15, 15], [68, 68], [70, 71], [73, 73], [110, 126], [127, 147],
    [192, 192], [326, 345]];
const lines = fs.readFileSync(path.join(copy, file), 'utf8').split(/\r?\n/);
const excerpt = fs.readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8');
const expectedLines = ranges.flatMap(([start, end], index) => [
    ...(index ? [''] : []),
    '// @source ' + file + ' ' + (start === end ? start : start + '-' + end),
    ...lines.slice(start - 1, end),
]);
assert.deepEqual(excerpt.split(/\r?\n/), [...expectedLines, '']);

const decisions = {
    clamp: [116, 'if (task.next - now > periodOf(task)) task.next = now + periodOf(task);'],
    min: [117, 'Math.min(target, task.next)'],
    missed: [192, 'Math.max(0, Math.floor((to - from) / periodOf(task)))'],
    stalled: [136, 'now - task.next > Math.max(2 * period, STALL_MIN_MS)'],
    covered: [333, 'task.stallAt !== undefined && task.stallAt >= (since ?? now - 60_000)'],
    wakeMissed: [335, 'since !== undefined || now - task.seenAt > Math.max(2 * period, STALL_MIN_MS)'],
};
for (const [line, expression] of Object.values(decisions)) {
    assert.ok(lines[line - 1].includes(expression), expression);
}
const expression = name => decisions[name][1];
const oracle = vm.runInNewContext(stripTypeScriptTypes([
    ...[15, 68, 70, 71, 73].map(line => lines[line - 1]),
    '({effectResult, periodOf, sameSpec, gridAfter,',
    'clamp(task, now) { ' + expression('clamp') + ' return task.next; },',
    'min(target, task) { return ' + expression('min') + '; },',
    'missed(task, from, to) { return ' + expression('missed') + '; },',
    'stalled(task, now, period) { return ' + expression('stalled') + '; },',
    'covered(task, since, now) { return ' + expression('covered') + '; },',
    'wakeMissed(task, since, now, period) { return ' + expression('wakeMissed') + '; }})',
].join('\n')));

const counts = {};
const rows = [];
const expected = [];
const token = value => typeof value === 'string'
    ? 's' + Buffer.from(value).toString('hex') : String(value);
function add(entry, args, result) {
    rows.push([entry, ...args.map(token)].join(' '));
    expected.push(Number(result));
    counts[entry] = (counts[entry] ?? 0) + 1;
}

const resultNames = ['ok', 'empty', 'fail', 'timeout'];
const effectCodes = { done: 0, failed: 1, unknown: 2 };
for (const code of [0, 1, 2, 3, -1, 4, -9223372036854775808n, 9223372036854775807n]) {
    add('effect_code', [code], effectCodes[oracle.effectResult(resultNames[String(code)])]);
}
for (const seconds of [-1_000_000_000, -1, 0, 1, 86_400, 1_000_000_000]) {
    for (const has of [0, 1]) {
        const value = oracle.periodOf({ spec: { seconds: has ? seconds : undefined } });
        add('period_ms', [has, seconds], value === Infinity ? -1 : value);
    }
}

const base = { kind: 'script', script: { url: 'https://example.invalid', profile: 'é', on: {} },
    command: 'cmd', timeoutSeconds: 30, cwd: '/tmp', seconds: 1 };
const absent = { ...base, script: undefined, seconds: undefined };
const empty = { ...base, script: { url: '', profile: '' }, seconds: 0 };
const kindCode = { local: 0, script: 1 };
function sameCase(a, b, unusedA = '', unusedB = '') {
    const aScript = a.script;
    const bScript = b.script;
    add('same_spec', [
        kindCode[a.kind], kindCode[b.kind],
        Number(aScript?.url !== undefined), aScript?.url ?? unusedA,
        Number(bScript?.url !== undefined), bScript?.url ?? unusedB,
        Number(aScript?.profile !== undefined), aScript?.profile ?? unusedA,
        Number(bScript?.profile !== undefined), bScript?.profile ?? unusedB,
        Number(Boolean(aScript?.on)), Number(Boolean(bScript?.on)),
        a.command, b.command, a.timeoutSeconds, b.timeoutSeconds, a.cwd, b.cwd,
        Number(a.seconds !== undefined), a.seconds ?? 0,
        Number(b.seconds !== undefined), b.seconds ?? 7,
    ], oracle.sameSpec(a, b));
}
sameCase(base, { ...base, script: { ...base.script, on: { event: 'push' } } });
sameCase(absent, { ...absent, script: {} }, 'ignored A', 'ignored B');
for (const [key, value] of Object.entries({
    kind: 'local', command: '', timeoutSeconds: 31, cwd: '/', seconds: 2,
})) {
    sameCase(base, { ...base, [key]: value });
}
for (const [key, value] of Object.entries({ url: '', profile: '', on: undefined })) {
    sameCase(base, { ...base, script: { ...base.script, [key]: value } });
}
for (const key of ['url', 'profile']) {
    const present = { ...absent, script: { [key]: empty.script[key] } };
    sameCase(absent, present);
    sameCase(present, absent);
}
sameCase(absent, { ...absent, seconds: 0 });
sameCase({ ...absent, seconds: 0 }, absent);

const maxTime = 1_000_000_000_000_000;
const maxPeriod = 1_000_000_000_000;
const periods = [1, 1000, 4999, 5000, 5001, 86_400_000, maxPeriod];
function timerCases(next, now, period, since, stallAt) {
    const task = { next, seenAt: next, stallAt, spec: { seconds: period / 1000 } };
    // Some millisecond periods have no exact seconds representation in binary.
    assert.equal(oracle.periodOf(task), period);
    add('grid_after', [next, period, now], oracle.gridAfter(next, period, now));
    add('clamp_next', [next, now, period], oracle.clamp({ ...task }, now));
    for (const has of [0, 1]) {
        add('target_min', [has, now, next], oracle.min(has ? now : Infinity, task));
    }
    add('missed_count', [next, now, period], oracle.missed(task, next, now));
    add('stalled', [now, next, period], oracle.stalled(task, now, period));
    add('wake_missed', [Number(since !== undefined), now, next, period],
        oracle.wakeMissed(task, since, now, period));
    add('wake_covered', [Number(stallAt !== undefined), stallAt ?? 0,
        Number(since !== undefined), since ?? 0, now], oracle.covered(task, since, now));
}

for (const period of periods) {
    const threshold = Math.max(2 * period, 10_000);
    for (const next of [0, 60_000, maxTime - 1, maxTime]) {
        const deltas = [0, 1, -1, period - 1, period, period + 1,
            -period, -period - 1, 2 * period - 1, 2 * period, 2 * period + 1,
            threshold - 1, threshold, threshold + 1];
        for (const now of new Set([0, maxTime, ...deltas.map(delta => next + delta)])) {
            if (now < 0 || now > maxTime) continue;
            timerCases(next, now, period, undefined, undefined);
            timerCases(next, now, period, 0, now);
        }
    }
}
for (const offset of [-1, 0, 1]) {
    timerCases(0, 60_001, 1000, undefined, 1 + offset);
    timerCases(0, 60_001, 1000, 100, 100 + offset);
}

let seed = 0x15d7f777;
function randomWord() {
    seed ^= seed << 13;
    seed ^= seed >>> 17;
    seed ^= seed << 5;
    return seed >>> 0;
}
const rand = limit => (randomWord() * 2 ** 20 + (randomWord() >>> 12)) % limit;
const pick = values => values[rand(values.length)];
const words = ['', 'cmd', 'é', '💡', '\0', 'x y', '/tmp/path'];
function randomSpec() {
    return {
        kind: pick(['local', 'script']),
        script: rand(4) === 0 ? undefined : {
            url: pick([undefined, ...words]), profile: pick([undefined, ...words]),
            on: rand(2) ? {} : undefined,
        },
        command: pick(words), timeoutSeconds: rand(300), cwd: pick(words),
        seconds: pick([undefined, 0, 1, 30]),
    };
}
for (let i = 0; i < 3000; i++) {
    const next = rand(maxTime + 1);
    const now = rand(maxTime + 1);
    const period = i % 2 ? (rand(maxPeriod / 1000) + 1) * 1000 : pick(periods);
    timerCases(next, now, period, rand(2) ? next : undefined, rand(2) ? now : undefined);
    const a = randomSpec();
    sameCase(a, pick([a, { ...a, cwd: pick(words) }, randomSpec()]));
}
assert.ok(rows.length >= 20_000);
fs.writeFileSync(casesPath, rows.join('\n') + '\n');
process.stdout.write(JSON.stringify(counts) + '\n' + expected.join('\n') + '\n');

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { setImmediate } from 'node:timers/promises';
import vm from 'node:vm';

const [blob, budgetBlob, ...runners] = process.argv.slice(2);
const source = path => stripTypeScriptTypes(readFileSync(path, 'utf8')
    .replace(/^import .*;$/gm, '').replace(/^export /gm, ''));
const settle = source(blob);
const budget = source(budgetBlob);
const delay = /Math\.max\(0, until - \(performance\.now\(\) - started\)\)/;
const pinnedDelay = settle.match(delay)?.[0];
assert(pinnedDelay);

function replace(text, from, to) {
    assert.equal(text.split(from).length, 2, from);
    return text.replace(from, to);
}

const build = body => new vm.Script(budget + '\n' + body + '\nsettleBackup');
const original = build(settle);
const instrumented = build(replace(settle, pinnedDelay, 'delayAt(until, performance.now(), started)'));
const evaluate = new vm.Script(
    `(until, now, started) => ${replace(pinnedDelay, 'performance.now()', 'now')}`
).runInNewContext();
const view = new DataView(new ArrayBuffer(8));
function hex(value) {
    view.setFloat64(0, value);
    return view.getBigUint64(0).toString(16).padStart(16, '0');
}
function float(bits) {
    view.setBigUint64(0, BigInt('0x' + bits));
    return view.getFloat64(0);
}
const key = args => args.map(hex).join(' ');

const mutations = [
    ['restart-clock', build(replace(settle, pinnedDelay,
        'Math.max(0, until - (performance.now() - (until === CLOSE_BACKUP_WAIT_MS ? performance.now() : started)))'))],
    ['fixed-grace', build(replace(settle, pinnedDelay,
        'until === CLOSE_BACKUP_WAIT_MS ? 5000 : ' + pinnedDelay))],
    ['skip-zero', build(replace(settle,
        `timer = setTimeout(() => resolve(false), ${pinnedDelay});`,
        `const delay = ${pinnedDelay}; if (delay === 0) resolve(false); else timer = setTimeout(() => resolve(false), delay);`))],
    ['reassociate', build(replace(settle, pinnedDelay,
        'Math.max(0, (until - performance.now()) + started)'))],
];

function deferred() {
    let resolve, reject;
    const promise = new Promise((yes, no) => { resolve = yes; reject = no; });
    return { promise, resolve, reject };
}

async function trace(script, fixture, lookup = evaluate) {
    const events = [];
    const calls = [];
    let clock = fixture.start;
    let next = 0;
    const timers = new Map();
    const done = deferred();
    const err = new Error('deferred backup rejection');
    if (fixture.alreadyDone) done.resolve();
    const job = {
        folder: '/fixture/backup',
        detail: fixture.detail ?? '',
        cleanup: fixture.cleanup ?? 'none',
        published: fixture.published ?? false,
        state: fixture.state ?? 'done',
        requestAbort() {
            events.push(['abort']);
            clock += fixture.abortCost ?? 0;
        },
        retire() { events.push(['retire']); },
    };
    const main = script.runInNewContext({
        Promise,
        performance: { now() { events.push(['clock', hex(clock)]); return clock; } },
        setTimeout(callback, ms) {
            const id = ++next;
            events.push(['timer', id, hex(ms)]);
            timers.set(id, callback);
            return id;
        },
        clearTimeout(id) {
            assert(timers.delete(id), 'unexpected timer identity');
            events.push(['clear', id]);
        },
        delayAt(...args) {
            calls.push(args);
            return lookup(...args);
        },
    });
    let outcome;
    main({ backupRun: fixture.noJob ? null : { done: done.promise, job } }).then(
        result => { outcome = result ? ['report', result.folder, result.detail] : ['done']; },
        reason => { outcome = ['rejection', reason === err, reason.message]; },
    );
    await setImmediate();
    for (const [action, value] of fixture.steps) {
        if (action === 'fire') {
            clock = value;
            const first = timers.entries().next().value;
            if (first) {
                events.push(['fire', first[0]]);
                first[1]();
            }
        } else if (action === 'resolve') {
            done.resolve();
        } else {
            assert.equal(action, 'reject');
            done.reject(err);
        }
        await setImmediate();
    }
    assert(outcome, `${fixture.name}: promise still pending`);
    assert.equal(timers.size, 0);
    return { result: { events, outcome }, calls };
}

const at = (action, time) => [action, time];
const fixture = (name, props = {}) => ({ name, start: 200, steps: [], ...props });
const fixed = [
    fixture('no job', { noJob: true }),
    fixture('already done', { alreadyDone: true }),
    fixture('first wait succeeds', { steps: [at('resolve')] }),
    fixture('late timer and second wait succeeds', { abortCost: 50, steps: [at('fire', 10700), at('resolve')] }),
    fixture('first wait rejects', { steps: [at('reject')] }),
    fixture('second wait rejects', { steps: [at('fire', 10200), at('reject')] }),
    fixture('abort burns remaining budget', { abortCost: 5000, steps: [at('fire', 10200), at('fire', 15200)] }),
    fixture('late timeout while deleting', { cleanup: 'deleting', steps: [at('fire', 16000), at('fire', 16001)] }),
    fixture('published but pending', { published: true, steps: [at('fire', 10200), at('fire', 15200)] }),
    fixture('aborted and kept', { state: 'aborted', cleanup: 'kept', detail: 'aborted fixture', steps: [at('resolve')] }),
    fixture('failed with detail', { state: 'failed', detail: 'failure fixture', steps: [at('resolve')] }),
    fixture('unknown without detail', { state: 'unknown', steps: [at('resolve')] }),
    fixture('fractional', { start: 0.3, abortCost: 0.125, steps: [at('fire', 10000.425), at('resolve')] }),
    fixture('fractional cancellation', { start: 0.3, steps: [at('fire', 15000.3), at('fire', 15000.3)] }),
];

const seed = 0x9ae04b17;
let state = seed;
function random() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
}

const numeric = [
    [15000, 10750, 200], [15000, 15200, 200], [10000, 10000.3, 0.3],
    [-0, +0, -0], [0, -0, +0], [1, Number.MAX_VALUE, -Number.MAX_VALUE],
    [1, -Number.MAX_VALUE, Number.MAX_VALUE], [0, Number.MIN_VALUE, 0],
    [0, 0, Number.MIN_VALUE], [0.5, 0.7, 0.3],
];
for (let i = 0; i < 20_000; ++i) {
    const until = (i % 3 === 0) ? (random() | 0) / 87_123 : (i % 3 === 1 ? 10000 : 15000);
    const start = (random() | 0) / 7_019.1;
    const now = start + until + (random() | 0) / (i % 2 ? 29_017.3 : 2 ** 47);
    numeric.push([until, now, start]);
}
const fixtures = [...fixed];
for (let i = 0; i < 48; ++i) {
    const start = random() / 38_709.7;
    const fire = start + 10000 + random() / 731_379.3;
    fixtures.push(fixture(`seeded ${i}`, {
        start,
        cleanup: i % 3 === 0 ? 'deleting' : 'none',
        published: i % 2 === 0,
        abortCost: random() / 830_371.7,
        steps: [at('fire', fire), i % 2 ? at('resolve') : at('fire', start + 23000)],
    }));
}

const expected = [];
for (const f of fixtures) {
    const { result } = await trace(original, f);
    const observed = await trace(instrumented, f);
    assert.deepEqual(observed.result, result, f.name);
    expected.push(result);
    numeric.push(...observed.calls);
}

const tags = index => expected[index].events.map(event => event[0]);
assert.deepEqual(tags(0), []);
assert.deepEqual(tags(1), ['clock', 'clock', 'timer', 'clear']);
assert.deepEqual(tags(3), ['clock', 'clock', 'timer', 'fire', 'clear', 'abort', 'clock', 'timer', 'clear']);
assert.equal(expected[3].events[7][2], hex(4450));
assert.deepEqual(expected[4].outcome, ['rejection', true, 'deferred backup rejection']);
assert.deepEqual(expected[5].outcome, expected[4].outcome);
assert.deepEqual(expected[6].events[7], ['timer', 2, hex(+0)]);
assert(tags(6).indexOf('retire') > tags(6).lastIndexOf('clear'));
assert.equal(expected[7].outcome[1], '/fixture/backup');
assert.match(expected[7].outcome[2], /삭제/);
assert.notEqual(expected[7].outcome[2], expected[8].outcome[2]);
assert.deepEqual(expected[9].outcome, ['report', '/fixture/backup', 'aborted fixture']);
assert.deepEqual(expected[10].outcome, ['report', '/fixture/backup', 'failure fixture']);
assert.equal(expected[11].outcome[0], 'report');

for (const [name, mutant] of mutations) {
    let witness;
    for (const [i, f] of fixed.entries()) {
        const result = (await trace(mutant, f)).result;
        // Exclude direct clock-call count as a witness for resetting the origin.
        const effects = row => ({ ...row, events: row.events.filter(event => event[0] !== 'clock') });
        try {
            assert.deepEqual(effects(result), effects(expected[i]));
        } catch {
            witness = f.name;
            break;
        }
    }
    assert(witness, name);
    console.log('KILLED', name, witness);
}

const inputs = numeric.map(key);
const numbers = numeric.map(args => hex(evaluate(...args)));
for (const runner of runners) {
    const child = spawnSync(runner, { input: inputs.join('\n') + '\n', encoding: 'utf8', maxBuffer: 4 << 20 });
    assert.ifError(child.error);
    assert.equal(child.status, 0, child.stderr);
    const actual = child.stdout.trimEnd().split('\n');
    assert.equal(actual.length, numbers.length);
    const byInput = new Map();
    for (let i = 0; i < numbers.length; ++i) {
        assert.equal(actual[i], numbers[i], `${runner} scalar ${inputs[i]}`);
        byInput.set(inputs[i], float(actual[i]));
    }
    const lookup = (...args) => {
        const input = key(args);
        assert(byInput.has(input), input);
        return byInput.get(input);
    };
    for (const [i, f] of fixtures.entries()) {
        assert.deepEqual((await trace(instrumented, f, lookup)).result, expected[i], f.name);
    }
    console.log('MATCH', runner, numbers.length, 'bit-exact values,', fixtures.length,
        'host traces, seed=0x' + seed.toString(16));
}

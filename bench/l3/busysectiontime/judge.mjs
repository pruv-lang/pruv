import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [blob, ...runners] = process.argv.slice(2);
const ELAPSED = 'Math.floor((Date.now() - startedAt) / 1000)';
const REMAINING = 'MIN_SHOWN_MS - (Date.now() - shownAt)';
const DWELL = 'if (wait > 0)';

function replace(source, from, to) {
    assert.equal(source.split(from).length, 2, from);
    return source.replace(from, to);
}

// The imported localization and formatting functions stay in the host. Record
// formatting arguments so an incorrect elapsed value cannot be masked by formatting.
const source = readFileSync(blob, 'utf8').replace(/^import .*;$/gm, '').replace(/^export /gm, '');
const busy = stripTypeScriptTypes(source);
const build = text => new vm.Script(text + '\ncreateBusy');
const original = build(busy);
const bound = (text, fn) => replace(replace(text, ELAPSED, fn('elapsed', 'startedAt', ELAPSED)),
    REMAINING, fn('remaining', 'shownAt', REMAINING));
const observed = build(bound(busy, (op, start, expr) => `observe('${op}', Date.now(), ${start}, (${expr}))`));
const native = build(bound(busy, (op, start) => `result('${op}', Date.now(), ${start})`));
const bits = new DataView(new ArrayBuffer(8));

function hex(x) {
    bits.setFloat64(0, x);
    return bits.getBigUint64(0).toString(16).padStart(16, '0');
}

function number(raw) {
    bits.setBigUint64(0, BigInt('0x' + raw));
    return bits.getFloat64(0);
}

function deferred() {
    let resolve, reject;
    const promise = new Promise((yes, no) => { resolve = yes; reject = no; });
    return { promise, resolve, reject };
}

async function trace(script, fixture, routes = {}) {
    const log = [];
    const calls = [];
    let clock = fixture.start;
    let nextTimer = 0;
    let nextNode = 0;
    const timers = new Map();

    function node(name) {
        const attrs = new Map();
        const children = [];
        const el = {
            name, parentElement: null, disabled: false, title: 'original', isConnected: true,
            style: new Proxy({}, {
                set(obj, key, value) {
                    obj[key] = value;
                    log.push(['style', name, key, value]);
                    return true;
                },
            }),
            classList: {
                toggle: (key, on) => log.push(['class', name, key, on]),
                remove: (...keys) => keys.forEach(key => log.push(['class', name, key, false])),
            },
            setAttribute(key, value) {
                attrs.set(key, value);
                log.push(['attr', name, key, value]);
            },
            removeAttribute(key) {
                attrs.delete(key);
                log.push(['remove-attr', name, key]);
            },
            set textContent(value) { log.push(['text', name, value]); },
            set className(value) { log.push(['class-name', name, value]); },
            append(...items) {
                for (const child of items) {
                    children.push(child);
                    child.parentElement = el;
                    log.push(['append', name, child.name]);
                }
            },
            remove() {
                assert(el.parentElement);
                log.push(['remove', name]);
                el.parentElement.detach(el);
                el.parentElement = null;
            },
            detach(child) {
                const at = children.indexOf(child);
                assert(at >= 0);
                children.splice(at, 1);
            },
            focus: () => log.push(['focus', name]),
        };
        return el;
    }

    function register(kind, callback, delay) {
        const id = ++nextTimer;
        timers.set(id, { kind, callback, delay });
        log.push(['register', id, kind, delay]);
        return id;
    }

    function clear(kind, id) {
        assert.equal(timers.get(id)?.kind, kind);
        log.push(['clear', kind, id]);
        timers.delete(id);
    }

    const button = node('button');
    const parent = node('status-parent');
    const body = node('body');
    const document = { body, activeElement: button, createElement: tag => node(tag + ':' + ++nextNode) };
    const context = vm.createContext({
        document,
        Date: { now: () => clock },
        t: key => key,
        formatElapsed(seconds) {
            log.push(['format', seconds]);
            return Math.floor(seconds) + 's';
        },
        setTimeout: (fn, ms) => register('timeout', fn, ms),
        setInterval: (fn, ms) => register('interval', fn, ms),
        clearTimeout: id => clear('timeout', id),
        clearInterval: id => clear('interval', id),
        queueMicrotask,
        observe(op, a, b, output) {
            calls.push({ op, a, b, output: hex(output) });
            return output;
        },
        ...routes,
    });
    const state = script.runInContext(context)(button, {
        status: () => parent,
        delay: fixture.delay,
    });
    const work = Array.from({ length: fixture.steps ?? 1 }, deferred);
    let settled = false;
    state.run(async step => {
        const values = [];
        for (const [index, item] of work.entries()) {
            const value = await step('step ' + (index + 1), item.promise);
            log.push(['step-result', index, value]);
            values.push(value);
        }
        return values.join(',');
    }, { manual: true }).then(value => {
        log.push(['fulfilled', value]);
        settled = true;
    }, error => {
        log.push(['rejected', error.message]);
        settled = true;
    });
    for (const [at, action, value] of fixture.events) {
        clock = at;
        log.push(['event', at, action, value]);
        if (action === 'resolve') {
            work[value].resolve('value-' + value);
        } else if (action === 'reject') {
            work[value].reject(Error('work error'));
        } else {
            const kind = action === 'interval' ? 'interval' : 'timeout';
            const found = [...timers].find(([, timer]) => timer.kind === kind
                && (value === undefined || timer.delay === value));
            if (found) {
                const [id, timer] = found;
                if (kind === 'timeout') timers.delete(id);
                log.push(['fire', id, kind, timer.delay]);
                timer.callback();
            } else {
                log.push(['missing', kind, value]);
            }
        }
        // Fixed microtask depth exceeds the nested run / step / finally / settle chain.
        for (let turn = 0; turn < 16; turn++) await Promise.resolve();
        log.push(['snapshot', settled, state.running, button.disabled, button.title,
            [...timers].map(([id, t]) => [id, t.kind, t.delay])]);
    }
    return { calls, log };
}

const start = 10_000;
const ring = start + 2700;
const shown = [ring, 'timer', 250];
const tick = age => [start + age, 'interval', 1000];
const finish = (at, step = 0) => [at, 'resolve', step];
const fireWait = at => [at, 'timer'];
const get = (name, events, extra = {}) => ({ name, start, events, ...extra });
const fixed = [
    get('interval-and-dwell-399', [shown, tick(2999), tick(3000), tick(3999),
        // Timer dispatch and Date.now() are independently controlled. The wall
        // clock can move back relative to the latest interval callback.
        finish(ring + 399), fireWait(ring + 400)]),
    get('dwell-400', [shown, finish(ring + 400)]),
    get('dwell-401', [shown, finish(ring + 401)]),
    get('before-ring', [finish(start + 100)]),
    get('backwards-after-ring', [shown, finish(ring - 75), fireWait(ring + 400)]),
    get('reject-after-ring', [shown, [ring + 200, 'reject', 0], fireWait(ring + 400)]),
    get('early-status-later-ring', [[start + 100, 'timer', 50], tick(2999),
        [start + 3002, 'timer', 200], tick(3999), finish(start + 4010)],
    { delay: { ringAfterMs: 200, statusAfterMs: 50 } }),
    get('successive-steps', [[start + 270, 'timer', 250], finish(start + 669),
        fireWait(start + 670), [start + 940, 'timer', 250], finish(start + 1340, 1)], { steps: 2 }),
    get('fractional-dwell', [shown, finish(ring + 399.25), fireWait(ring + 400)]),
];

const scalarContext = vm.createContext({
    Date: { now: () => scalarContext.now }, startedAt: 0, shownAt: 0, MIN_SHOWN_MS: 400,
});
assert(busy.includes('const MIN_SHOWN_MS = 400;'));
const elapsed = new vm.Script(ELAPSED);
const remaining = new vm.Script(REMAINING);
const byOp = { elapsed, remaining };
const scalar = [];
function sample(op, a, b) {
    Object.assign(scalarContext, { now: a, startedAt: b, shownAt: b });
    const value = byOp[op].runInContext(scalarContext);
    scalar.push({ op, a, b, output: hex(value) });
}

const negativeFraction = [-1, 0];
for (const [a, b] of [negativeFraction, [-0, 0], [0, -0], [399, 0], [400, 0], [401, 0],
    [2999, 0], [3000, 0], [3999, 0], [400.25, 100], [5, 105], [2 ** 54, 1],
    [-Number.MAX_VALUE, Number.MAX_VALUE], [Number.MAX_VALUE, -Number.MAX_VALUE]]) {
    sample('elapsed', a, b);
    sample('remaining', a, b);
}
let rng = 0x7a11b057;
function roll(max) {
    rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
    return (rng / 2 ** 32) * max;
}
for (let i = 0; i < 20_000; i++) {
    const anchor = (roll(2) - 1) * 2 ** (i % 54);
    const now = anchor + roll(40_000) - 20_000;
    sample('elapsed', now, anchor);
    sample('remaining', now, anchor);
}
const fixtures = fixed.concat(Array.from({ length: 48 }, (_, i) => {
    const lag = 250 + roll(3000);
    const age = roll(1000) - 250;
    return get('seed-' + i, [[start + lag, 'timer', 250], finish(start + lag + age),
        fireWait(start + lag + 400)]);
}));
const traces = [];
for (const item of fixtures) {
    const expected = (await trace(original, item)).log;
    assert(!expected.some(row => row[0] === 'missing' && !item.name.startsWith('seed-')), item.name);
    assert.equal(expected.at(-1)[1], true, item.name);
    assert.deepEqual(expected.at(-1).slice(2), [false, false, 'original', []], item.name);
    const { calls, log } = await trace(observed, item);
    assert.deepEqual(log, expected, item.name);
    traces.push({ item, expected, calls });
}
const byAction = (at, action) => traces[at].expected.filter(row => row[0] === action);
assert.deepEqual(byAction(0, 'format'), [['format', 3], ['format', 3]]);
assert.deepEqual(byAction(0, 'register').map(row => row.slice(2)),
    [['timeout', 250], ['interval', 1000], ['timeout', 1]]);
assert.equal(byAction(1, 'register').length, 2);
assert.equal(byAction(2, 'register').length, 2);
assert.equal(byAction(3, 'register').length, 1);
assert.equal(byAction(4, 'register').at(-1)[3], 475);
assert.deepEqual(byAction(5, 'rejected'), [['rejected', 'work error']]);
assert.deepEqual(byAction(7, 'fulfilled'), [['fulfilled', 'value-0,value-1']]);
assert.equal(byAction(8, 'register').at(-1)[3], 0.75);

Object.assign(scalarContext, { now: negativeFraction[0], startedAt: negativeFraction[1] });
for (const [name, expr] of [['truncate', 'Math.trunc((Date.now() - startedAt) / 1000)'],
    ['unrounded', '(Date.now() - startedAt) / 1000']]) {
    assert.equal(scalar[0].output, hex(-1));
    assert.notEqual(hex(new vm.Script(expr).runInContext(scalarContext)), scalar[0].output);
    console.log('KILLED', name, 'negative fractional elapsed');
}
const mutants = [
    ['started-at-dwell', replace(replace(replace(busy, 'let shownAt = 0;',
        'let shownAt = 0; let sectionStartedAt = 0;'),
    'const startedAt = Date.now();', 'const startedAt = Date.now(); sectionStartedAt = startedAt;'),
    REMAINING, 'MIN_SHOWN_MS - (Date.now() - sectionStartedAt)'), 0],
    ['timeout-at-equality', replace(busy, DWELL, 'if (wait >= 0)'), 1],
];
for (const [name, text, index] of mutants) {
    const { item, expected } = traces[index];
    const actual = (await trace(build(text), item)).log;
    assert.notDeepEqual(actual, expected, 'surviving mutant: ' + name);
    console.log('KILLED', name, item.name);
}

const all = scalar.concat(traces.flatMap(({ calls }) => calls));
const encode = ({ op, a, b }) => `${op} ${hex(a)} ${hex(b)}`;
const payload = all.map(encode).join('\n') + '\n';
for (const runner of runners) {
    const proc = spawnSync(runner, { input: payload, encoding: 'utf8', maxBuffer: 4 * 1024 ** 2 });
    if (proc.error) throw proc.error;
    assert.equal(proc.status, 0, proc.stderr);
    const output = proc.stdout.trimEnd().split('\n');
    assert.equal(output.length, all.length, runner);
    for (let i = 0; i < all.length; i++) {
        assert.equal(output[i], all[i].output, `${runner}: ${i} ${encode(all[i])}`);
    }
    let offset = scalar.length;
    for (const { item, expected, calls } of traces) {
        let index = 0;
        const { log } = await trace(native, item, {
            result(op, a, b) {
                assert(index < calls.length, item.name);
                assert.equal(encode({ op, a, b }), encode(calls[index++]), item.name);
                return number(output[offset++]);
            },
        });
        assert.equal(index, calls.length, item.name);
        assert.deepEqual(log, expected, `${runner}: ${item.name}`);
    }
    assert.equal(offset, output.length, runner);
    console.log(runner, 'agrees:', scalar.length, 'scalar results,', traces.length, 'complete traces');
}
console.log('SEED 0x7a11b057', fixed.length, 'fixed traces,', fixtures.length - fixed.length, 'seeded traces');

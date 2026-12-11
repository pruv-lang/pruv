import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { EventEmitter } from 'node:events';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [blob, ...runners] = process.argv.slice(2);
const source = readFileSync(blob, 'utf8').replace(/^import .*;$/gm, '').replace(/^export /gm, '');
const exhaustion = 'tries >= CLEAR_RETRIES';
const eligibility = 'tab.shown && !tab.closed && !tab.emulated';
const removal = "contents.removeListener('destroyed', cancel);";

function replace(text, from, to) {
    assert.equal(text.split(from).length, 2, from);
    return text.replace(from, to);
}

const build = text => new vm.Script(stripTypeScriptTypes(text) + '\ncreatePark');
const original = build(source);
const substituted = build(replace(replace(source, exhaustion, 'retryExhausted(tries)'),
    eligibility, 'retryEligible(tab.shown, tab.closed, tab.emulated)'));
const mutants = [
    ['strict-budget', 'three-failures', build(replace(source, exhaustion, 'tries > CLEAR_RETRIES'))],
    ['stale-capture', 'hidden-before-timer', build(replace(
        replace(source, eligibility, 'eligibleAtRegistration'),
        'const timer = setTimeout(() => {',
        `const eligibleAtRegistration = ${eligibility}; const timer = setTimeout(() => {`))],
    ['missing-closed', 'closed-before-timer', build(replace(source, eligibility, 'tab.shown && !tab.emulated'))],
    ['leaked-listener', 'second-success', build(replace(source, removal, ''))],
];

const visible = [true, false, false];
const fixtures = [
    ['first-success', { steps: [{ ok: true }] }],
    ['second-success', { steps: [{}, { ok: true }] }],
    ['three-failures', { steps: [{}, {}, {}, { ok: true }] }],
    ['initially-destroyed', { destroyed: true, steps: [{}] }],
    ['destroyed-before-rejection', { steps: [{ beforeReject: true }] }],
    ['destroyed-before-timer', { steps: [{ destroy: true }] }],
    ['hidden-before-timer', { steps: [{ next: [false, false, false] }] }],
    ['shown-before-timer', { flags: [false, false, false], steps: [{ next: visible }, { ok: true }] }],
    ['closed-before-timer', { steps: [{ next: [true, true, false] }] }],
    ['reemulated-before-timer', { steps: [{ next: [true, false, true] }] }],
];

async function trace(script, fixture, decisions = {}) {
    const events = [];
    const pending = [];
    const timers = new Map();
    let id = 0;
    let destroyed = fixture.destroyed ?? false;
    const contents = new EventEmitter();
    contents.isDestroyed = () => {
        events.push(['read-destroyed', destroyed, contents.listenerCount('destroyed')]);
        return destroyed;
    };
    contents.on('newListener', (name, listener) => {
        if (name === 'destroyed') events.push(['listen', typeof listener]);
    });
    contents.on('removeListener', name => {
        if (name === 'destroyed') events.push(['unlisten']);
    });
    const tab = {
        view: { webContents: contents },
        emuSize: { width: 12, height: 34 }, emuRetry: true,
    };
    const flags = ([shown, closed, emulated]) => Object.assign(tab, { shown, closed, emulated });
    const destroy = () => {
        destroyed = true;
        events.push(['destroy']);
        contents.emit('destroyed');
    };
    const state = () => [tab.shown, tab.closed, tab.emulated, tab.emuSize, tab.emuRetry];
    contents.debugger = {
        sendCommand(method) {
            events.push(['send', method, ...state()]);
            return new Promise((resolve, reject) => pending.push({ resolve, reject }));
        },
    };
    flags(fixture.flags ?? [true, false, true]);
    const createPark = script.runInNewContext({
        ...decisions,
        setTimeout(callback, delay) {
            timers.set(++id, callback);
            events.push(['arm', id, delay]);
            return id;
        },
        clearTimeout(timer) {
            events.push(['cancel', timer, timers.delete(timer)]);
        },
    });
    createPark({ applyLayout: () => events.push(['layout', ...state()]) }).clearEmulation(tab);
    for (const step of fixture.steps) {
        const send = pending.shift();
        if (!send) break;
        if (step.beforeReject) destroy();
        if (step.ok) {
            events.push(['resolve']);
            send.resolve();
        } else {
            events.push(['reject']);
            send.reject(new Error('synthetic rejection'));
        }
        await Promise.resolve();
        if (step.next) {
            flags(step.next);
            events.push(['flags', ...state()]);
        }
        if (step.destroy) destroy();
        for (const [timer, callback] of timers) {
            timers.delete(timer);
            events.push(['fire', timer]);
            callback();
        }
    }
    return { events, state: state(), listeners: contents.listenerCount('destroyed'),
        pending: pending.length, timers: [...timers.keys()] };
}

const names = result => result.events.map(([name]) => name);
const fixed = new Map();
for (const [name, fixture] of fixtures) fixed.set(name, await trace(original, fixture));
const first = fixed.get('first-success');
assert.deepEqual(names(first), ['read-destroyed', 'send', 'layout', 'resolve']);
assert.deepEqual(first.events[1], ['send', 'Emulation.clearDeviceMetricsOverride', true, false, false, null, false]);
assert.deepEqual(names(fixed.get('initially-destroyed')), ['read-destroyed', 'layout']);
assert.deepEqual(fixed.get('initially-destroyed').state, [true, false, false, null, false]);
const second = fixed.get('second-success');
assert.deepEqual(names(second), [
    'read-destroyed', 'send', 'layout', 'reject', 'read-destroyed', 'arm', 'listen',
    'fire', 'unlisten', 'read-destroyed', 'read-destroyed', 'send', 'layout', 'resolve',
]);
assert.deepEqual(second.events[5], ['arm', 1, 250]);
assert.deepEqual(second.events[9], ['read-destroyed', false, 0]);
assert.equal(second.listeners, 0);
const failures = names(fixed.get('three-failures'));
assert.equal(failures.filter(name => name === 'send').length, 3);
assert.equal(failures.filter(name => name === 'arm').length, 2);
assert.equal(failures.at(-1), 'reject'); // An exhausted budget skips even the destruction read.
assert.ok(names(fixed.get('destroyed-before-timer')).includes('cancel'));
assert.ok(!names(fixed.get('destroyed-before-timer')).includes('fire'));
assert.ok(!names(fixed.get('destroyed-before-rejection')).includes('arm'));
assert.equal(names(fixed.get('shown-before-timer')).filter(name => name === 'send').length, 2);
for (const name of ['hidden-before-timer', 'closed-before-timer', 'reemulated-before-timer']) {
    const events = names(fixed.get(name));
    assert.deepEqual(events.slice(-2), ['fire', 'unlisten']);
    assert.equal(fixed.get(name).listeners, 0);
}
for (const [mutant, name, script] of mutants) {
    const fixture = fixtures.find(([key]) => key === name)[1];
    assert.notDeepEqual(await trace(script, fixture), fixed.get(name), mutant);
    console.log('KILLED', mutant, name);
}

const seed = 0xa10c1ea2;
let random = seed;
function next() {
    random = (Math.imul(random, 1664525) + 1013904223) >>> 0;
    return random >>> 8;
}
const bits = n => [Boolean(n & 1), Boolean(n & 2), Boolean(n & 4)];
const rows = Array.from({ length: 40 }, (_, i) => [i >> 3, ...bits(i)]);
for (let i = 0; i < 20_000; i++) rows.push([next() % 100_000, ...bits(next())]);
const evaluate = new vm.Script(
    `${stripTypeScriptTypes(source)}\n[(tries) => ${exhaustion}, (tab) => ${eligibility}]`).runInNewContext();
const input = rows.map(([tries, ...args]) => [tries, ...args.map(Number)].join(' ')).join('\n') + '\n';
const expected = rows.map(([tries, shown, closed, emulated]) =>
    `${+evaluate[0](tries)} ${+evaluate[1]({ shown, closed, emulated })}`);

for (const runner of runners) {
    const result = spawnSync(runner, { input, encoding: 'utf8', maxBuffer: 2 ** 22 });
    assert.equal(result.status, 0, result.error?.message ?? result.stderr);
    const outputs = result.stdout.trimEnd().split('\n');
    assert.equal(outputs.length, expected.length);
    for (let i = 0; i < expected.length; i++) assert.equal(outputs[i], expected[i], `scalar row ${i}`);
    const lookup = (tries, shown, closed, emulated) =>
        outputs[tries * 8 + +shown + 2 * +closed + 4 * +emulated];
    const decisions = {
        retryExhausted: tries => lookup(tries, false, false, false)[0] === '1',
        retryEligible: (...args) => lookup(0, ...args)[2] === '1',
    };
    for (const [name, fixture] of fixtures) {
        assert.deepEqual(await trace(substituted, fixture, decisions), fixed.get(name), name);
    }
    console.log('PASS', runner, 'fixed traces', fixtures.length,
        'fixed scalar rows', 40, 'seeded scalar rows', 20_000, 'seed', seed.toString(16));
}

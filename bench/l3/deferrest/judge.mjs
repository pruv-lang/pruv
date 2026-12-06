import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import vm from 'node:vm';

const [copy, caseFile] = process.argv.slice(2);
const fixture = readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8');
const sections = fixture.split(/^\/\/ @source /m);
assert.equal(sections.shift(), '');
assert(sections.length);
const source = sections.map(section => {
    const newline = section.indexOf('\n');
    const [, path, first, last] = /^(\S+) (\d+)-(\d+)$/.exec(section.slice(0, newline));
    const lines = section.slice(newline + 1).replace(/\n$/, '').split('\n');
    assert.equal(lines.length, Number(last) - Number(first) + 1);
    const pinned = readFileSync(join(copy, path), 'utf8').split('\n');
    lines.forEach((line, i) => assert.equal(line, pinned[Number(first) + i - 1], path + ':' + (Number(first) + i)));
    return lines.join('\n');
}).join('\n');
const script = new vm.Script(stripTypeScriptTypes(source)
    .replace(/^export (?=function|async function)/gm, ''));

function world() {
    const w = { now: 0, timer: null, ran: 0, errors: [], quit: undefined };
    let n = 0;
    const context = vm.createContext({
        app: {
            once(_event, listener) { w.quit = listener; },
            removeListener(_event, listener) { if (w.quit === listener) w.quit = undefined; },
        },
        randomUUID: () => 'id-' + (++n),
        t: key => key,
        Date: { now: () => w.now },
        setTimeout(callback, delay) {
            assert.equal(w.timer, null);
            return w.timer = { callback, delay };
        },
        clearTimeout(timer) { if (w.timer === timer) w.timer = null; },
    });
    script.runInContext(context);
    w.api = context;
    const readError = new Error('read failed');
    w.configure = (run = async () => { w.ran++; }, hasRestart = true) =>
        context.configureDeferredRestart(async () => {
            if (!w.state) throw readError;
            return w.state;
        }, hasRestart ? run : undefined, () => {}, (_id, error) => w.errors.push(error));
    w.step = async ([readOk, current, now, active, delegations, ending, storageError]) => {
        assert(w.timer, 'Expected a scheduled callback');
        const { callback } = w.timer;
        w.now = now;
        w.state = readOk ? { active, delegations: delegations ? {} : undefined, ending, storageError } : undefined;
        if (!current) context.cancelDeferredRestart();
        w.timer = null;
        const runs = w.ran;
        const errors = w.errors.length;
        callback();
        await new Promise(setImmediate);
        if (w.timer) {
            assert.equal(w.ran, runs);
            assert.equal(w.errors.length, errors);
            return w.timer.delay;
        }
        if (w.errors.length !== errors) {
            assert.equal(w.errors.length, errors + 1);
            assert.equal(w.ran, runs);
            const error = w.errors.at(-1);
            if (error === readError) return 1;
            assert.equal(error.message, 'desktop.restart.saveFirst');
            return 3;
        }
        assert(w.ran === runs || w.ran === runs + 1);
        return w.ran === runs ? 0 : 2;
    };
    return w;
}

const idle = [0, 0, 0, 0];
const failure = [0, 1, 0, ...idle];

function startPoll(w) {
    w.configure();
    w.api.scheduleAfterRequests(async () => { w.ran++; });
}

async function reachDelay(w, delay) {
    for (let i = 0; w.timer.delay !== delay && i < 4; i++) {
        await w.step(failure);
    }
    assert.equal(w.timer.delay, delay);
}

function gate(call, errors) {
    try { call(); }
    catch (error) {
        assert(Object.hasOwn(errors, error.message), error.message);
        return errors[error.message];
    }
    return 0;
}

async function verdict([entry, ...args]) {
    const w = world();
    const { api } = w;
    switch (entry) {
    case 'next_delay':
        startPoll(w);
        await reachDelay(w, args[0]);
        return w.step(failure);
    case 'poll_step': {
        const [readOk, current, failedMs, delay, ...flags] = args;
        startPoll(w);
        await reachDelay(w, delay);
        assert(delay !== 1000 || failedMs === 0);
        return w.step([readOk, current, failedMs, ...flags]);
    }
    case 'poll_trace': {
        const [length, ...steps] = args;
        assert.equal(steps.length, 7 * length);
        startPoll(w);
        const trace = [];
        for (let i = 0; i < steps.length; i += 7) {
            trace.push(await w.step(steps.slice(i, i + 7)));
        }
        return trace.join(',');
    }
    case 'schedule_gate': {
        const [hasStatus, applying] = args;
        const schedule = () => gate(() => api.scheduleAfterRequests(async () => {}),
            { 'restart-unavailable': 1, 'desktop.close.alreadyPreparing': 2 });
        if (!applying) {
            if (hasStatus) w.configure();
            return schedule();
        }
        let result;
        w.configure(async () => {
            if (!hasStatus) w.quit();
            result = schedule();
            w.ran++;
        });
        api.scheduleRestart('restart');
        assert.equal(await w.step([1, 1, 0, ...idle]), 2);
        assert.notEqual(result, undefined);
        return result;
    }
    case 'restart_gate': {
        const [kind, updateReady, hasRestart] = args;
        w.configure(undefined, hasRestart);
        // A successful outer gate can always enter scheduleAfterRequests here.
        if (updateReady) api.configureDeferredUpdate({ ready: () => true, run: async () => {} });
        return gate(() => api.scheduleRestart(kind === 1 ? 'update-apply' : 'restart'),
            { 'update-not-ready': 1, 'restart-unavailable': 2 });
    }
    default: throw new Error('Unknown entry ' + entry);
    }
}

for (const test of JSON.parse(readFileSync(caseFile, 'utf8'))) {
    console.log(await verdict(test));
}

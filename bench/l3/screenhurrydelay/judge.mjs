import assert from 'node:assert/strict';
import { isDeepStrictEqual } from 'node:util';
import { spawnSync } from 'node:child_process';
import { EventEmitter } from 'node:events';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { setImmediate } from 'node:timers/promises';
import vm from 'node:vm';

const [blob, ...runners] = process.argv.slice(2);
const source = readFileSync(blob, 'utf8').replace(/^import .*;$/gm, '').replace(/^export /gm, '');
const timeoutExpr = 'Math.max(0, deadline - Date.now())';
const hurryExpr = 'Math.max(0, deadline - HURRY_BEFORE_MS - Date.now())';
function replace(text, from, to) {
    assert.equal(text.split(from).length, 2, from);
    return text.replace(from, to);
}
const build = text => new vm.Script(stripTypeScriptTypes(text) + '\ncreateScreenCommandWait');
const original = build(source);
const withLocalTimeout = (text, expression) => replace(text,
    timeoutExpr + ');\n      timer.unref?.();', expression + ');\n      timer.unref?.();');
const substituted = build(replace(withLocalTimeout(source, 'delayAt(0, deadline, Date.now())'),
    hurryExpr, 'delayAt(1, deadline, Date.now())'));
const lead = source.match(/^const HURRY_BEFORE_MS = (\d+);$/m)?.[1];
assert.equal(lead, '3000');
const evaluate = vm.runInNewContext(`
    const HURRY_BEFORE_MS = ${lead};
    [
        (deadline, now) => ${timeoutExpr.replace('Date.now()', 'now')},
        (deadline, now) => ${hurryExpr.replace('Date.now()', 'now')},
    ]
`);

const bits = new DataView(new ArrayBuffer(8));
function hex(value) {
    bits.setFloat64(0, value);
    return bits.getBigUint64(0).toString(16).padStart(16, '0');
}
function number(value) {
    bits.setBigUint64(0, BigInt('0x' + value));
    return bits.getFloat64(0);
}
const key = args => args.map(hex).join(' ');
const mutants = [
    ['shared-clock', 0, build(replace(withLocalTimeout(source,
        'Math.max(0, deadline - (sampled = Date.now()))'), hurryExpr,
        'Math.max(0, deadline - HURRY_BEFORE_MS - sampled)').replace(
        'let hurryTimer: NodeJS.Timeout | undefined;', 'let sampled = 0; let hurryTimer: NodeJS.Timeout | undefined;'))],
    ['fixed-hurry', 1, build(replace(source, hurryExpr, '3000'))],
    ['hurry-on-destroyed', 5, build(replace(source,
        "if (!contents.isDestroyed()) deps.toOwner(ctx, 'lair:app-command-hurry'",
        "deps.toOwner(ctx, 'lair:app-command-hurry'"))],
    ['armed-after-reply', 4, build(replace(source, 'if (hurryTimer) clearTimeout(hurryTimer);', ''))],
];

async function trace(script, fixture, lookup = (entry, ...args) => evaluate[entry](...args)) {
    const events = [];
    const calls = [];
    const samples = [...fixture.samples];
    const timers = new Map();
    let next = 0;
    let clock = 6000;
    const url = 'https://fixture.invalid/';
    const page = contentsId => {
        const contents = Object.assign(new EventEmitter(), {
            destroyed: false,
            isDestroyed() { return this.destroyed; },
            isLoading: () => false, isCrashed: () => false, getURL: () => url,
        });
        const window = Object.assign(new EventEmitter(), {
            isDestroyed: () => false, isVisible: () => true, isMinimized: () => false,
        });
        return { contents, window, ctx: { contentsId, pageId: contentsId * 10 } };
    };
    const first = page(1);
    const second = page(2);
    let reply;
    const context = vm.createContext({
        Buffer,
        APP_COMMANDS: [], MAIN_COMMANDS: [],
        SCREEN_AI_COMMANDS: { 'terminal-read': { ai: 'read' } },
        SCREEN_TERMINAL_NOT_FOUND: 'terminal-not-found',
        SCREEN_PREVIEW_ARG: 'preview', SCREEN_COMMAND_WAITS_MAX: 64,
        SCREEN_COMMAND_DATA_MAX_BYTES: 10000,
        screenCommandNeedsVisibleWindow: () => false,
        screenCommandWaitMs: () => 4000,
        wire: (key, args) => ({ key, ...args }),
        wireLocal: message => message.key,
        isWireText: () => false,
        Date: { now() {
            if (samples.length) clock = samples.shift();
            events.push(['clock', clock]);
            return clock;
        } },
        setTimeout(callback, delay) {
            const id = ++next;
            const handle = { id, unref() { events.push(['unref', id]); } };
            events.push(['timer', id, hex(delay)]);
            timers.set(id, { handle, callback });
            return handle;
        },
        clearTimeout(handle) {
            assert.equal(timers.get(handle.id)?.handle, handle, 'clear exact timer handle');
            timers.delete(handle.id);
            events.push(['clear', handle.id]);
        },
        delayAt(entry, ...args) {
            calls.push(args);
            return lookup(entry, ...args);
        },
    });
    const createData = vm.runInContext('fields => ({ ...fields })', context);
    const make = script.runInContext(context);
    const host = make({
        targetId: 'local', pageUrl: url, lastFocused: () => first, pages: () => [first, second],
        isLive: () => true, fromSender: event => event.ctx,
        onRemove() {
            events.push(['subscribe']);
            return () => events.push(['unsubscribe']);
        },
        handle(_name, fn) { reply = fn; return () => {}; },
        toOwner(ctx, channel, value) {
            const payload = typeof value === 'string' ? value : { ...value };
            events.push(['send', ctx.contentsId, channel, payload]);
            if (channel === 'lair:app-command' && fixture.fail) throw new Error('synthetic send failure');
            return true;
        },
    });
    host.registerReply();
    const settlement = host.sendScreenCommand({ command: 'terminal-read', callId: 'fixture-call' });
    let result;
    settlement.then(value => { result = value; });
    await setImmediate();
    for (const [kind, id] of fixture.steps) {
        if (kind === 'fire') {
            const timer = timers.get(id);
            if (timer) {
                events.push(['fire', id]);
                timer.callback();
            }
        } else if (kind === 'destroy') {
            first.contents.destroyed = true;
        } else {
            const ctx = id === 1 ? first.ctx : second.ctx;
            const answer = kind === 'retry'
                ? { ok: false, code: 'failed', message: 'fixture', data: createData({ reason: 'terminal-not-found' }) }
                : { ok: true, status: 'done', data: createData({ id }) };
            reply({ ctx }, { callId: 'fixture-call', result: answer });
        }
        await setImmediate();
    }
    assert(result, fixture.name + ': command did not settle');
    return { calls, observed: structuredClone({
        events, result, armed: [...timers.keys()],
        listeners: [first, second].map(p => [p.contents.eventNames(), p.window.eventNames()]),
    }) };
}

const fixture = (name, timeout, hurry, steps, extra = {}) =>
    ({ name, samples: [6000, timeout, hurry], steps, ...extra });
const fixed = [
    fixture('distinct clock samples', 6900, 7001, [['fire', 2], ['fire', 1]]),
    fixture('one millisecond before hurry', 6900, 6999, [['fire', 2], ['reply', 1]]),
    fixture('exactly at hurry', 6900, 7000, [['fire', 2], ['reply', 1]]),
    fixture('both overdue', 10001, 10002, [['fire', 1], ['fire', 2]]),
    fixture('early reply', 6800, 6801, [['reply', 1], ['fire', 2]]),
    fixture('destroyed before hurry', 6800, 6801, [['destroy'], ['fire', 2], ['fire', 1]]),
    fixture('send failure', 6800, 6801, [['fire', 2]], { fail: true }),
    fixture('retry reuses deadline', 6800, 6801, [['retry', 1], ['reply', 1], ['fire', 4], ['reply', 2]],
        { samples: [6000, 6800, 6801, 6900, 6950, 6951] }),
];

const seed = 0x71e1a14d;
let state = seed;
function random() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
}
const numeric = [[-0, +0], [+0, -0], [0, Number.MIN_VALUE], [0, -Number.MIN_VALUE],
    [Infinity, Infinity], [-Infinity, -Infinity], [NaN, 1], [1, NaN],
    [1e20, 1e20], [Number.MAX_VALUE, -Number.MAX_VALUE], [10000, 6999], [10000, 7000]];
for (let i = 0; i < 20_000; ++i) {
    const deadline = (random() | 0) / (i % 3 ? 137.1 : 0.00001);
    const lead = i % 2 ? 3000 : 0;
    const now = deadline - lead + (random() | 0) / (i % 3 ? 139_003.7 : 2 ** 52);
    numeric.push([deadline, now]);
}
const fixtures = [...fixed];
for (let i = 0; i < 48; ++i) {
    const t = 6000 + random() % 4500;
    fixtures.push(fixture('seeded ' + i, t, t + random() % 30,
        i % 2 ? [['reply', 1]] : [['fire', 2], ['fire', 1]]));
}

const expected = [];
for (const f of fixtures) {
    const { observed } = await trace(original, f);
    const alternate = await trace(substituted, f);
    assert.deepEqual(alternate.observed, observed, f.name);
    assert.deepEqual(observed.armed, []);
    numeric.push(...alternate.calls);
    expected.push(observed);
}
const byTag = (i, tag) => expected[i].events.filter(event => event[0] === tag);
assert.deepEqual(byTag(0, 'timer'), [['timer', 1, hex(3100)], ['timer', 2, hex(+0)]]);
assert.deepEqual(byTag(0, 'send')[1], ['send', 1, 'lair:app-command-hurry', 'fixture-call']);
assert.equal(byTag(1, 'timer')[1][2], hex(1));
assert.equal(byTag(2, 'timer')[1][2], hex(+0));
assert.deepEqual(byTag(3, 'timer'), [['timer', 1, hex(+0)], ['timer', 2, hex(+0)]]);
assert.deepEqual(byTag(4, 'clear'), [['clear', 1], ['clear', 2]]);
assert.equal(byTag(5, 'send').length, 1);
assert.equal(expected[6].result.code, 'not-ready');
assert.deepEqual(byTag(7, 'send').filter(event => event[2] === 'lair:app-command')
    .map(event => [event[1], event[3].deadlineAt]), [[1, 10000], [2, 10000]]);
assert.equal(expected[7].result.data.id, 2);

for (const [name, index, mutant] of mutants) {
    const witness = fixed[index];
    const { observed } = await trace(mutant, witness);
    const effects = row => ({ ...row, events: row.events.filter(event => event[0] !== 'clock') });
    assert(!isDeepStrictEqual(effects(observed), effects(expected[index])), name);
    console.log('KILLED', name, witness.name);
}

const inputs = numeric.map(key);
for (const runner of runners) {
    const child = spawnSync(runner, { input: inputs.join('\n') + '\n', encoding: 'utf8', maxBuffer: 4 << 20 });
    assert.ifError(child.error);
    assert.equal(child.status, 0, child.stderr);
    const actual = child.stdout.trimEnd().split('\n');
    assert.equal(actual.length, inputs.length);
    const rows = new Map();
    for (const [i, args] of numeric.entries()) {
        const values = actual[i].split(' ').map(number);
        const expectedValues = Array.from(evaluate, fn => fn(...args));
        assert.deepEqual(values, expectedValues, runner + ': ' + inputs[i]);
        rows.set(inputs[i], values);
    }
    for (const [i, f] of fixtures.entries()) {
        const lookup = (entry, ...args) => {
            const row = rows.get(key(args));
            assert(row, key(args));
            return row[entry];
        };
        assert.deepEqual((await trace(substituted, f, lookup)).observed, expected[i], f.name);
    }
    console.log('MATCH', runner, inputs.length, 'scalar pairs,', fixtures.length,
        'host traces, seed=0x' + seed.toString(16));
}

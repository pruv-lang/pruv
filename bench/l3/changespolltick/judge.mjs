import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [blob, ...lanes] = process.argv.slice(2);
const lines = readFileSync(blob, 'utf8').split('\n');
const select = (start, end) => lines.slice(start - 1, end).join('\n');
const source = [select(27, 27), select(46, 46), select(58, 72)].join('\n');
const subtract = 'until - Date.now()';
const expire = 'left <= 0';
const cap = 'Math.min(CHANGES_POLL_MS, left)';
const fresh = 'if (now.loaded && !now.fromCache) { resolve(true); return; }';

function replace(text, from, to) {
    assert.equal(text.split(from).length, 2, from);
    return text.replace(from, to);
}

function build(text) {
    return new vm.Script(`(() => { ${stripTypeScriptTypes(text)}\nreturn waitChangesList; })()`);
}

const original = build(source);
const substituted = build(replace(replace(replace(source, subtract, 'portLeft(until, Date.now())'),
    expire, 'portExpired(left)'), cap, 'portDelay(left)'));
const mutants = [
    ['strict-expiration', 'left-0', build(replace(source, expire, 'left < 0'))],
    ['fixed-delay', 'partial-tail', build(replace(source, cap, 'CHANGES_POLL_MS'))],
    ['repeat-reread', 'repeated-cache', build(replace(source, 'now.loaded && !reread', 'now.loaded'))],
    ['timeout-before-fresh', 'fresh-at-expiry', build(replace(replace(source, fresh, ''),
        `if (${expire}) { resolve(false); return; }`, `if (${expire}) { resolve(false); return; }\n      ${fresh}`))],
    ['nan-to-100', 'nan-to-fresh', build(replace(source, cap, 'left < CHANGES_POLL_MS ? left : CHANGES_POLL_MS'))],
];

const folder = '/synthetic/project';
const unloaded = { folder, view: 'changes', loaded: false, fromCache: false };
const cached = { ...unloaded, loaded: true, fromCache: true };
const ready = { ...unloaded, loaded: true };
const closed = null;
const moved = { ...unloaded, folder: '/synthetic/other' };
const switched = { ...unloaded, view: 'base' };

const fixtures = [
    { name: 'closed', states: [closed], clocks: [] },
    { name: 'moved', states: [unloaded, moved], clocks: [1000] },
    { name: 'switched', states: [unloaded, switched], clocks: [1000] },
    { name: 'fresh-at-expiry', until: 1200, states: [ready], clocks: [1200] },
    { name: 'cached-at-expiry', states: [cached], clocks: [1200] },
    { name: 'repeated-cache', states: [cached, cached, cached], clocks: [1000, 1150, 1200] },
    { name: 'unloaded-to-fresh', states: [unloaded, { ...ready, folder: folder + '/\\' }], clocks: [1000] },
    { name: 'partial-tail', states: [unloaded, unloaded, unloaded], clocks: [1000, 1130, 1200] },
    { name: 'nan-to-fresh', states: [unloaded, ready], clocks: [NaN] },
    ...[-1, 0, 0.25, 99, 100, 101].map(left => ({
        name: `left-${left}`, states: [unloaded, ready], clocks: [1200 - left, 1200],
    })),
];

const seed = 0xa1c10c28;
let state = seed;
function random() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
}

const binary = new DataView(new ArrayBuffer(8));
function bits(value) {
    binary.setFloat64(0, Number.isNaN(value) ? NaN : value);
    return binary.getBigUint64(0).toString(16).padStart(16, '0');
}

function fromBits(word) {
    binary.setBigUint64(0, BigInt(`0x${word}`));
    return binary.getFloat64(0);
}

const key = (until, sample) => `${bits(until)} ${bits(sample)}`;
const special = [-Infinity, -Number.MAX_VALUE, -1, -Number.MIN_VALUE, -0, 0,
    Number.MIN_VALUE, 0.25, 99, 100, 101, Number.MAX_VALUE, Infinity, NaN];
const fixed = [
    ...special.flatMap(until => special.map(sample => [until, sample])),
    ...fixtures.flatMap(({ until = 1200, clocks }) => clocks.map(sample => [until, sample])),
];

function arbitraryFloat() {
    binary.setUint32(0, random());
    binary.setUint32(4, random());
    return binary.getFloat64(0);
}

const seededFixtures = Array.from({ length: 20_000 }, (_, index) => {
    const until = (random() % 4096) / 4;
    const left = (random() % 1024 - 128) / 4;
    const stateKinds = [unloaded, cached, ready, moved, switched, closed];
    return {
        name: `seeded-${index}`, until,
        states: [stateKinds[random() % 3], stateKinds[random() % stateKinds.length], ready],
        clocks: [index % 128 ? until - left : NaN, until],
    };
});
const seededScalars = Array.from({ length: 20_000 }, () => [arbitraryFloat(), arbitraryFloat()]);
const pairs = [...fixed, ...seededScalars,
    ...seededFixtures.flatMap(({ until, clocks }) => clocks.map(sample => [until, sample]))];

const contexts = new WeakMap();

function withHost(script, host) {
    let context = contexts.get(script);
    if (!context) {
        context = vm.createContext(host);
        contexts.set(script, context);
    } else {
        Object.assign(context, host);
    }
    return script.runInContext(context);
}

async function trace(script, fixture, decisions) {
    const { until = 1200, states, clocks } = fixture;
    const events = [];
    const timers = [];
    let stateIndex = 0;
    let clockIndex = 0;
    let current;
    const run = withHost(script, {
        changesReady: () => {
            assert(stateIndex < states.length, fixture.name);
            const snapshot = states[stateIndex];
            events.push(['ready', stateIndex]);
            stateIndex++;
            return snapshot;
        },
        rereadChangesForAi: () => events.push(['reread']),
        Date: { now() {
            assert(clockIndex < clocks.length, fixture.name);
            const clock = clocks[clockIndex++];
            events.push(['clock', bits(clock)]);
            return clock;
        } },
        setTimeout: (callback, delay) => {
            assert.equal(timers.length, 0, fixture.name);
            events.push(['timer', bits(delay)]);
            timers.push(callback);
        },
        portLeft: (until, sample) => {
            current = decisions.get(key(until, sample));
            assert(current, fixture.name);
            return current.left;
        },
        portExpired: left => {
            assert.equal(bits(left), bits(current.left));
            return current.expired;
        },
        portDelay: left => {
            assert.equal(bits(left), bits(current.left));
            return current.delay;
        },
    });
    const settled = run(folder, until);
    assert.equal(events[0]?.[0], 'ready', 'first tick must run synchronously');
    while (timers.length) timers.shift()();
    const resolved = await settled;
    return { events, resolved };
}

const traces = [];
for (const fixture of [...fixtures, ...seededFixtures]) traces.push(await trace(original, fixture));
const witnesses = new Map(fixtures.map(({ name }, index) => [name, traces[index]]));
const calls = name => witnesses.get(name).events.map(([call]) => call);
assert.deepEqual(witnesses.get('fresh-at-expiry'), { events: [['ready', 0]], resolved: true });
assert.deepEqual(calls('cached-at-expiry'), ['ready', 'reread', 'clock']);
assert.equal(witnesses.get('cached-at-expiry').resolved, false);
assert.equal(calls('repeated-cache').filter(call => call === 'reread').length, 1);
assert.deepEqual(witnesses.get('partial-tail').events.filter(([call]) => call === 'timer'),
    [['timer', bits(100)], ['timer', bits(70)]]);
assert.equal(witnesses.get('partial-tail').resolved, false);
assert(witnesses.get('unloaded-to-fresh').resolved);
assert.deepEqual(witnesses.get('nan-to-fresh').events.find(([call]) => call === 'timer'),
    ['timer', bits(NaN)]);

for (const [mutant, witness, script] of mutants) {
    const fixture = fixtures.find(({ name }) => name === witness);
    assert.notDeepEqual(await trace(script, fixture), witnesses.get(witness), mutant);
    console.log('KILLED', mutant, witness);
}

assert(source.includes(`const left = ${subtract};`) && source.includes(`if (${expire})`) && source.includes(cap));
const scalarOracle = new vm.Script(select(46, 46) + `
    (until, sample) => {
        const Date = { now: () => sample };
        const left = ${subtract};
        return [left, ${expire}, ${cap}];
    }`).runInNewContext();
const input = pairs.map(([until, sample]) => key(until, sample)).join('\n') + '\n';
const expected = pairs.map(([until, sample]) => {
    const [left, expired, delay] = scalarOracle(until, sample);
    return `${bits(left)} ${Number(expired)} ${bits(delay)}`;
});
const allFixtures = [...fixtures, ...seededFixtures];
for (const lane of lanes) {
    const run = spawnSync(lane, { input, encoding: 'utf8', maxBuffer: 2 ** 23 });
    assert.equal(run.status, 0, run.error ?? run.stderr);
    const rows = run.stdout.trimEnd().split('\n');
    assert.equal(rows.length, pairs.length);
    const decisions = new Map();
    for (const [index, row] of rows.entries()) {
        assert.equal(row, expected[index], `${lane}: scalar ${index}`);
        const [left, expired, delay] = row.split(' ');
        decisions.set(key(...pairs[index]), {
            left: fromBits(left), expired: expired === '1', delay: fromBits(delay),
        });
    }
    for (const [index, fixture] of allFixtures.entries()) {
        assert.deepEqual(await trace(substituted, fixture, decisions), traces[index],
            `${lane}: ${fixture.name}`);
    }
    console.log('PASS', lane, pairs.length, 'scalar rows including', seededScalars.length,
        'seeded +', fixtures.length, 'fixed and', seededFixtures.length, 'seeded host traces',
        `seed=0x${seed.toString(16)}`);
}

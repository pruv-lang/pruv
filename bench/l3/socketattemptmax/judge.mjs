import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [file, prepared, ...runners] = process.argv.slice(2);
const source = readFileSync(file, 'utf8').replace(/^import .*;$/gm, '');
const code = stripTypeScriptTypes(source);
const maxSite = 'latestAttempt = Math.max(latestAttempt, connect.attempt);';
const connectSite = 'const binding = await connectTerminalSocketPort({ ...connect, signal });';
for (const site of [maxSite, connectSite]) {
    assert.equal(code.split(site).length, 2, 'oracle site must be unique');
}
const args = ['parentPort', 'workerData', 'adaptRemoteParentPort', 'startRemoteRuntime',
    'connectTerminalSocketPort', 'update'];
const pinned = new Function(...args, code);
const adapted = new Function(...args, code.replace(maxSite, maxSite.replace('Math.max', 'update')));
const delayed = new Function(...args, code.replace(maxSite, '').replace(connectSite,
    connectSite + '\n' + maxSite));
const jsMax = new Function('previous', 'incoming',
    'return ' + maxSite.split(' = ')[1].replace('latestAttempt, connect.attempt', 'previous, incoming'));

function dispatch(native, maxWord) {
    const eligible = value => Number.isSafeInteger(value) && value >= 0 &&
        value <= maxWord && !Object.is(value, -0);
    return (previous, incoming) => eligible(previous) && eligible(incoming) ?
        native(previous, incoming) : jsMax(previous, incoming);
}

function deferred() {
    let resolve;
    let reject;
    const promise = new Promise((yes, no) => { resolve = yes; reject = no; });
    return { promise, resolve, reject };
}

const arrival = (id, attempt) => ({ terminalSocket: {
    id, attempt, socketPath: '/synthetic/' + id, bootSecret: 'fixture-' + id, bootEpoch: 91,
} });
const close = attempt => ({ terminalSocketClose: { attempt } });
const drain = () => new Promise(resolve => setImmediate(resolve));

async function observe(fixture, load = pinned, update = undefined) {
    const events = [];
    const bindings = new Map();
    let receive;
    const parentPort = {
        on(event, handler) { assert.equal(event, 'message'); assert.equal(receive, undefined); receive = handler; },
        postMessage(value) { events.push(['message', structuredClone(value)]); },
    };
    let onMessage;
    const runtimePort = {
        postMessage: parentPort.postMessage,
        onMessage(callback) { onMessage = callback; },
    };
    function runtime({ port, webRoot }) {
        assert.equal(webRoot, '/synthetic/web');
        if (fixture.receiver === false) return;
        port.onMessage((message, [port]) => {
            const record = [...bindings.values()].find(binding => binding.port === port);
            assert(record, 'inbound must receive the original binding port object');
            events.push(['inbound', structuredClone(message), record.id]);
        });
        assert.equal(typeof onMessage, 'function');
    }
    function connect({ signal, ...request }) {
        const { id } = request;
        assert(!bindings.has(id));
        events.push(['connect', request]);
        assert.equal(signal.aborted, false);
        signal.addEventListener('abort', () => events.push(['abort', id]), { once: true });
        const connection = deferred();
        const closing = deferred();
        const port = { start() { assert.equal(this, port); events.push(['start', id]); } };
        const binding = {
            port,
            close() {
                assert.equal(this, binding);
                events.push(['close', id]);
                return fixture.holdClose === id ? closing.promise : Promise.resolve();
            },
        };
        bindings.set(id, { id, port, connection, closing });
        return connection.promise.then(() => binding);
    }

    load(parentPort, { webRoot: '/synthetic/web' }, original => {
        assert.equal(original, parentPort);
        return runtimePort;
    }, runtime, connect, update);
    for (const [action, first, second] of fixture.steps) {
        switch (action) {
            case 'arrive': receive(arrival(first, second)); break;
            case 'resolve': bindings.get(first).connection.resolve(); break;
            case 'reject': bindings.get(first).connection.reject(new Error('fixture rejection')); break;
            case 'close': receive(close(first)); break;
            case 'finish-close': bindings.get(first).closing.resolve(); break;
            default: assert.fail(action);
        }
        await drain();
    }
    return events;
}

const arrive = (id, attempt) => ['arrive', id, attempt];
const resolve = id => ['resolve', id];
const fixtures = [
    { name: '2 then 1, old completes first',
        steps: [arrive('new', 2), arrive('old', 1), resolve('old'), resolve('new')], published: ['new'] },
    { name: '2 then 1, new completes first',
        steps: [arrive('new', 2), arrive('old', 1), resolve('new'), resolve('old')], published: ['new'] },
    { name: '1 then 2, first completes late',
        steps: [arrive('old', 1), arrive('new', 2), resolve('new'), resolve('old')], published: ['new'] },
    { name: 'equal attempts',
        steps: [arrive('first', 3), arrive('second', 3), resolve('second'), resolve('first')], published: ['second', 'first'] },
    { name: 'no inbound receiver', receiver: false,
        steps: [arrive('only', 1), resolve('only')], published: [] },
    { name: 'rejected connection',
        steps: [arrive('only', 4), ['reject', 'only']], published: [] },
    { name: 'cancel while connecting',
        steps: [arrive('only', 1), ['close', 1], resolve('only')], published: [] },
    { name: 'close old and current published bindings', holdClose: 'old',
        steps: [arrive('old', 1), resolve('old'), arrive('new', 2), ['finish-close', 'old'],
            resolve('new'), ['close', 1], ['close', 2]], published: ['old', 'new'] },
    { name: 'nonintegral attempts',
        steps: [arrive('float', 1.25), resolve('float')], published: ['float'] },
    { name: 'negative attempt',
        steps: [arrive('negative', -1), resolve('negative')], published: [] },
    { name: 'unsafe integer attempt',
        steps: [arrive('unsafe', 2 ** 53), resolve('unsafe')], published: ['unsafe'] },
    { name: 'NaN poisons later attempts',
        steps: [arrive('nan', NaN), arrive('later', 7), resolve('nan'), resolve('later')], published: [] },
    { name: '32-bit word limit', maxWord: 0xffffffff,
        steps: [arrive('too-wide', 0x100000000), resolve('too-wide')], published: ['too-wide'] },
    { name: 'negative zero release attempt',
        steps: [arrive('zero', -0), resolve('zero')], published: ['zero'] },
];

const key = (previous, incoming) => `${previous} ${incoming}`;
const pairs = new Map();
function record(previous, incoming) {
    const result = jsMax(previous, incoming);
    pairs.set(key(previous, incoming), result);
    return result;
}

const expected = [];
for (const fixture of fixtures) {
    const events = await observe(fixture);
    assert.deepEqual(events.filter(entry => entry[0] === 'start').map(entry => entry[1]), fixture.published);
    const replacement = await observe(fixture, adapted, dispatch(record, fixture.maxWord ?? Number.MAX_SAFE_INTEGER));
    assert.deepEqual(replacement, events, fixture.name);
    expected.push(events);
}
assert.deepEqual(expected[6].map(event => event[0]), ['connect', 'abort', 'close', 'message']);
assert.deepEqual(expected[6].at(-1), ['message', { terminalSocketClosed: { attempt: 1 } }]);
assert.deepEqual(expected[7].slice(-3), [
    ['message', { terminalSocketClosed: { attempt: 1 } }],
    ['close', 'new'],
    ['message', { terminalSocketClosed: { attempt: 2 } }],
]);
const fallback = dispatch(() => assert.fail('outside native domain'), 0xffffffff);
for (const pair of [[-0, -0], [NaN, 8], [8, NaN], [7, -2], [0, 1.5], [0, 2 ** 32],
    [Infinity, 1], [2 ** 53, 9]]) {
    assert(Object.is(fallback(...pair), jsMax(...pair)));
}

const seed = 295_002;
const max = Number.MAX_SAFE_INTEGER;
const scalars = [[0, 0], [0, 1], [2, 1], [3, 3], [max, 0], [0, max], [max - 1, max], [max, max]];
let state = seed;
function next() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
}
function attempt() { return (next() % 0x200000) * 0x100000000 + next(); }
for (let index = 0; index < 20_000; index++) {
    const previous = attempt();
    const nextAttempt = index % 4 === 0 ? previous : index % 4 === 1 ? 0 : attempt();
    scalars.push([previous, nextAttempt]);
}
const scalarAnswers = scalars.map(pair => jsMax(...pair));
writeFileSync(prepared, scalars.map(pair => pair.join(' ')).join('\n') + '\n');

for (const runner of runners) {
    const keys = [...pairs.keys()];
    const input = [...scalars.map(pair => pair.join(' ')), ...keys].join('\n') + '\n';
    const result = spawnSync(runner, { input, encoding: 'utf8', maxBuffer: 4 * 1024 * 1024 });
    assert.equal(result.status, 0, result.error?.message ?? result.stderr);
    const values = result.stdout.trim().split('\n').map(Number);
    assert.deepEqual(values, [...scalarAnswers, ...pairs.values()], runner);
    const native = new Map(keys.map((pair, index) => [pair, values[scalars.length + index]]));
    function lookup(previous, incoming) {
        const pair = key(previous, incoming);
        assert(native.has(pair), 'unexpected native decision ' + pair);
        return native.get(pair);
    }
    for (const [index, fixture] of fixtures.entries()) {
        const update = dispatch(lookup, fixture.maxWord ?? Number.MAX_SAFE_INTEGER);
        assert.deepEqual(await observe(fixture, adapted, update), expected[index], fixture.name);
    }
    console.log(`${runner.split('/').at(-1)}: ${scalars.length} scalar cases, ${pairs.size} worker pairs, ${fixtures.length} complete traces`);
}

for (const [name, load, update] of [
    ['unconditional latest arrival', adapted, (_, incoming) => incoming],
    ['minimum', adapted, Math.min],
    ['update only after connect resolves', delayed, undefined],
]) {
    assert.notDeepEqual(await observe(fixtures[0], load, update), expected[0], name);
    console.log(`mutant killed: ${name} (${fixtures[0].name})`);
}
const checksum = scalarAnswers.reduce((sum, value) => sum + BigInt(value), 0n);
console.log(`seed ${seed}; 8 fixed scalar + 20000 seeded; ${fixtures.length} host traces; 8 direct fallback cases`);
console.log('CHECKSUM ' + BigInt.asUintN(64, checksum * 4096n));

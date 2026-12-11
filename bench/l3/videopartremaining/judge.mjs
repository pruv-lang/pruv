import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [file, ...runners] = process.argv.slice(2);
const lines = readFileSync(file, 'utf8').split('\n');
const read = lines.slice(42, 52).join('\n');
const write = lines.slice(176, 179).join('\n');
const source = lines.slice(211, 225).join('\n');
const chunkDeclaration = lines[14];
const chunk = 1024 * 1024;
const limit = 64 * chunk;
const seed = 295_001;
const bounds = /\b(length|chunk\.length) - done\b/g;
assert.equal([...read.matchAll(bounds)].length, 1);
assert.equal([...write.matchAll(bounds)].length, 1);
assert.equal(chunkDeclaration, 'const CHUNK = 1024 * 1024;');

class VideoError extends Error {}

function adapter(open, remaining, cursorMutant = false) {
    const substitute = text => remaining ? text.replace(bounds, 'remaining($1, done)') : text;
    let writer = substitute(write);
    if (cursorMutant) writer = writer.replace('chunk.length - done)', 'chunk.length - done, done)');
    const body = stripTypeScriptTypes([
        chunkDeclaration, substitute(read), writer, source,
    ].join('\n')) + '\nreturn { readAt, writeAll, writeSource };';
    return new Function('open', 'createHash', 'THEME_LIMITS', 'VideoError', 'remaining', body)(
        open, createHash, { videoFileBytes: limit }, VideoError, remaining,
    );
}

function bytes(count) {
    return Buffer.from(Array.from({ length: count }, (_, i) => (i * 17 + 13) % 251));
}

function handle({ input = Buffer.alloc(0), cursor = 0, cap = [], rejectAt, syncReject = false } = {}) {
    const events = [];
    const buffers = [];
    const written = Buffer.alloc(input.length + cursor);
    let transfers = 0;
    let end = cursor;
    const failure = new Error('scripted transfer rejection');
    function transfer(kind, buffer, offset, count, position) {
        if (!buffers.includes(buffer)) buffers.push(buffer);
        events.push({ kind, id: buffers.indexOf(buffer), viewOffset: buffer.byteOffset -
            (buffer.buffer === input.buffer ? input.byteOffset : buffers[0].byteOffset),
            viewLength: buffer.byteLength, offset, count, position });
        assert(Number.isInteger(offset) && offset >= 0 && count > 0);
        assert(offset + count <= buffer.byteLength, 'requested range escapes buffer');
        const step = transfers++;
        if (step === rejectAt) throw failure;
        return Math.min(count, cap[step] ?? count);
    }
    const port = {
        async read(buffer, offset, count, position) {
            assert(Number.isInteger(position) && position >= 0);
            const max = transfer('read', buffer, offset, count, position);
            const bytesRead = Math.min(max, Math.max(0, input.length - position));
            input.copy(buffer, offset, Math.min(position, input.length), position + bytesRead);
            events.at(-1).transferred = bytesRead;
            return { bytesRead };
        },
        async write(buffer, offset, count, position) {
            const bytesWritten = transfer('write', buffer, offset, count, position);
            const start = position ?? cursor;
            assert(start + bytesWritten <= written.length, 'write escapes destination');
            written.set(buffer.subarray(offset, offset + bytesWritten), start);
            if (position === undefined) cursor += bytesWritten;
            end = Math.max(end, start + bytesWritten);
            events.at(-1).transferred = bytesWritten;
            return { bytesWritten };
        },
        async sync() {
            events.push({ kind: 'sync' });
            if (syncReject) throw failure;
        },
        async close() { events.push({ kind: 'close' }); },
    };
    return { port, snapshot: () => ({ events, cursor, bytes: written.subarray(0, end) }),
        failure, buffers };
}

const small = bytes(19);
const sliced = small.subarray(2, 16);
const fixtures = [
    { name: 'read full', method: 'readAt', data: small, base: 3, count: 8 },
    { name: 'read one-byte', method: 'readAt', data: small, base: 5, count: 6, cap: Array(6).fill(1) },
    { name: 'read irregular', method: 'readAt', data: small, base: 4, count: 12, cap: [1, 5, 2] },
    { name: 'read empty', method: 'readAt', data: small, base: 2, count: 0 },
    { name: 'read immediate EOF', method: 'readAt', data: small, base: 22, count: 5 },
    { name: 'read truncated', method: 'readAt', data: small, base: 15, count: 12, cap: [1, 2] },
    { name: 'read rejection', method: 'readAt', data: small, base: 2, count: 8, cap: [3], rejectAt: 1 },
    { name: 'write full', method: 'writeAll', data: sliced, cursor: 3 },
    { name: 'write one-byte', method: 'writeAll', data: sliced, cursor: 4, cap: Array(14).fill(1) },
    { name: 'write irregular', method: 'writeAll', data: sliced, cursor: 3, cap: [2, 1, 5] },
    { name: 'write empty', method: 'writeAll', data: sliced.subarray(0, 0), cursor: 2 },
    { name: 'write rejection', method: 'writeAll', data: sliced, cursor: 3, cap: [3], rejectAt: 1 },
];
for (const size of [chunk - 1, chunk, chunk + 1]) {
    const data = bytes(size);
    fixtures.push(
        { name: `source ${size} success`, method: 'writeSource', data, cap: [5, 19] },
        { name: `source ${size} write reject`, method: 'writeSource', data, cap: [5, 19], rejectAt: 1 },
        { name: `source ${size} sync reject`, method: 'writeSource', data, cap: [5, 19], syncReject: true },
    );
}

async function observe(fixture, remaining, cursorMutant = false) {
    const { method, data, cursor, cap, rejectAt, syncReject, base, count } = fixture;
    const device = handle({ input: data, cursor, cap, rejectAt, syncReject });
    const open = async (...args) => {
        device.snapshot().events.push({ kind: 'open', args });
        return device.port;
    };
    const port = adapter(open, remaining, cursorMutant);
    const args = method === 'readAt' ? [device.port, base, count] :
        method === 'writeAll' ? [device.port, data] : [data, 'synthetic'];
    let result;
    let rejected;
    try { result = await port[method](...args); }
    catch (error) { rejected = { name: error.name, message: error.message, same: error === device.failure }; }
    const { buffers } = device;
    if (method === 'readAt' && !rejected && buffers.length) {
        assert.equal(result.buffer, buffers[0].buffer);
        assert.equal(result.byteOffset, buffers[0].byteOffset);
    }
    if (method === 'writeAll' && buffers.length) assert.equal(buffers[0], data);
    if (method === 'writeSource') {
        for (const [index, view] of buffers.entries()) {
            assert.equal(view.buffer, data.buffer);
            assert.equal(view.byteOffset, data.byteOffset + index * chunk);
        }
    }
    return { result, rejected, ...device.snapshot() };
}

const pairs = new Map();
const originalRemaining = new Function('length', 'done', 'return ' + read.match(bounds)[0]);
function record(total, done) {
    const pair = `${total} ${done}`;
    const answer = originalRemaining(total, done);
    pairs.set(pair, answer);
    return answer;
}
let state = seed;
function next() { state = (Math.imul(state, 1664525) + 1013904223) >>> 0; return state; }
const scalars = [[0, 0], [1, 0], [1, 1], [chunk - 1, 1], [chunk, 0], [chunk + 1, chunk],
    [Number.MAX_SAFE_INTEGER, 0], [Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER - 1]];
for (let index = 0; index < 20_000; index++) {
    const total = next() % (chunk + 65);
    const done = [0, total, next() % (total + 1)][index % 3];
    scalars.push([total, done]);
}
const scalarAnswers = scalars.map(pair => originalRemaining(...pair));
const expected = [];
for (const fixture of fixtures) {
    const snapshot = await observe(fixture);
    assert.deepEqual(await observe(fixture, record), snapshot, fixture.name);
    const fails = fixture.rejectAt !== undefined || fixture.syncReject;
    assert.equal(snapshot.rejected?.same ?? false, Boolean(fails), fixture.name);
    if (fixture.method === 'readAt' && !fails) {
        assert.deepEqual(snapshot.result, fixture.data.subarray(fixture.base, fixture.base + fixture.count));
    }
    if (fixture.method === 'writeAll' && !fails) {
        assert.equal(snapshot.cursor, fixture.cursor + fixture.data.length);
        assert.deepEqual(snapshot.bytes.subarray(fixture.cursor), fixture.data);
    }
    if (fixture.method === 'writeSource') {
        assert.deepEqual(snapshot.events.at(-1), { kind: 'close' });
        assert.equal(snapshot.events.filter(event => event.kind === 'sync').length, fixture.rejectAt ? 0 : 1);
        if (!fails) {
            assert.deepEqual(snapshot.bytes, fixture.data);
            assert.deepEqual(snapshot.result, {
                bytes: fixture.data.length, hash: createHash('sha256').update(fixture.data).digest('hex'),
            });
        }
    }
    expected.push(snapshot);
}
console.log(`host: ${fixtures.length} fixtures; ${expected.flatMap(result => result.events)
    .filter(event => event.kind === 'read' || event.kind === 'write').length} transfer calls`);

for (const runner of runners) {
    const keys = [...pairs.keys()];
    const input = [...scalars.map(pair => pair.join(' ')), ...keys].join('\n') + '\n';
    const process = spawnSync(runner, { input, encoding: 'utf8', maxBuffer: 4 * 1024 * 1024 });
    assert.equal(process.status, 0, process.error?.message ?? process.stderr);
    const values = process.stdout.trim().split('\n').map(Number);
    assert.deepEqual(values, [...scalarAnswers, ...pairs.values()], runner);
    const results = new Map(keys.map((key, index) => [key, values[scalars.length + index]]));
    for (const [index, fixture] of fixtures.entries()) {
        const lookup = (total, done) => {
            const key = `${total} ${done}`;
            assert(results.has(key), 'unexpected native call ' + key);
            return results.get(key);
        };
        assert.deepEqual(await observe(fixture, lookup), expected[index], fixture.name);
    }
    console.log(`${runner.split('/').at(-1)}: ${scalars.length} scalar cases, ${keys.length} I/O pairs, ${fixtures.length} complete traces`);
}

for (const [name, mutation, reset] of [
    ['repeat original count', total => total, false],
    ['shorten count by one', (total, done) => total - done - 1, false],
    ['reset implicit write cursor', undefined, true],
]) {
    const index = fixtures.findIndex(fixture => fixture.name === (reset ? 'write full' :
        name.startsWith('shorten') ? 'read full' : 'read irregular'));
    const result = await observe(fixtures[index], mutation, reset);
    assert.notDeepEqual(result, expected[index], name);
    console.log(`mutant killed: ${name} (${fixtures[index].name})`);
}
console.log(`seed ${seed}; 8 fixed scalar + 20000 seeded`);

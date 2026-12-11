import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { stripTypeScriptTypes } from 'node:module';

const source = await readFile(process.argv[2], 'utf8');
const seed = 0x0a110416;
const kept = [200, 206, 416];
const nullBody = new Set([204, 205, 304]);

function load(text) {
    const js = stripTypeScriptTypes(text.replace('export async function', 'async function'));
    return new Function(js + '\nreturn fetchThemeFallback;')();
}

const oracle = load(source);
const path = 'theme/synthetic.bin';
const request = new Request('https://example.invalid/theme');
const extra = { 'X-Overlay': 'overlay', 'X-Added': 'extra' };
const payload = Uint8Array.of(0, 33, 255);
const headers = { 'x-overlay': 'upstream', 'x-preserved': 'keep' };

async function observe(fetch, status, profile = 'stream') {
    let calls = 0;
    let cancels = 0;
    const body = status === undefined || nullBody.has(status) || profile === 'null-body'
        ? null
        : new ReadableStream({
            pull(controller) {
                controller.enqueue(payload);
                controller.close();
            },
            cancel() {
                cancels++;
                if (profile === 'cancel-reject') throw new Error('synthetic cancel failure');
            },
        }, { highWaterMark: 0 });
    const upstream = status === undefined ? null : new Response(body, { status, headers });
    const fallback = profile === 'absent' ? undefined : async (actualPath, actualRequest) => {
        assert.equal(actualPath, path);
        assert.equal(actualRequest, request);
        calls++;
        if (profile === 'reject') throw new Error('synthetic fallback failure');
        return upstream;
    };
    const response = await fetch(fallback, path, request, extra);
    const result = response === null ? null : {
        status: response.status,
        headers: [...response.headers],
        hasBody: response.body !== null,
        payload: Buffer.from(await response.arrayBuffer()).toString('hex'),
    };
    return { result, calls, cancels, upstreamHeaders: upstream && [...upstream.headers] };
}

const fixed = [
    ['accepted-200', 200], ['accepted-206', 206], ['accepted-416', 416],
    ['rejected-201', 201], ['rejected-204', 204], ['rejected-302', 302],
    ['rejected-404', 404], ['rejected-500', 500],
    ['rejected-null-205', 205], ['rejected-null-304', 304],
    ['rejected-null-599', 599, 'null-body'],
    ['accepted-null-200', 200, 'null-body'],
    ['cancel-rejected-404', 404, 'cancel-reject'],
];

function expected(status, profile) {
    const accepted = kept.includes(status);
    const hasBody = !nullBody.has(status) && profile !== 'null-body';
    return {
        result: accepted ? {
            status,
            headers: [['x-added', 'extra'], ['x-overlay', 'overlay'], ['x-preserved', 'keep']],
            hasBody,
            payload: hasBody ? '0021ff' : '',
        } : null,
        calls: 1,
        cancels: Number(!accepted && hasBody),
        upstreamHeaders: [['x-overlay', 'upstream'], ['x-preserved', 'keep']],
    };
}

const fixedResults = new Map();
const rows = [];
async function check(label, status, profile) {
    const actual = await observe(oracle, status, profile);
    assert.deepEqual(actual, expected(status, profile), label);
    rows.push(`${label}\t${status}\t${Number(actual.result === null)}`);
    return actual;
}

for (const [label, status, profile] of fixed) {
    fixedResults.set(label, await check(label, status, profile));
}
for (const profile of ['absent', 'null', 'reject']) {
    assert.deepEqual(await observe(oracle, undefined, profile), {
        result: null,
        calls: Number(profile !== 'absent'),
        cancels: 0,
        upstreamHeaders: null,
    }, profile);
}

const predicate = 'upstream.status !== 200 && upstream.status !== 206 && upstream.status !== 416';
assert.equal(source.split(predicate).length, 2);
for (const [name, replacement, witness] of [
    ['accept-all-2xx', '(upstream.status < 200 || upstream.status >= 300) && upstream.status !== 416', 'rejected-201'],
    ['drop-416', 'upstream.status !== 200 && upstream.status !== 206', 'accepted-416'],
    ['reject-206', 'upstream.status !== 200 && upstream.status !== 416', 'accepted-206'],
]) {
    const mutant = load(source.replace(predicate, replacement));
    const [, status, profile] = fixed.find(([label]) => label === witness);
    const actual = await observe(mutant, status, profile);
    assert.notEqual(actual.result === null, fixedResults.get(witness).result === null, name);
    console.error(`Mutant ${name} killed by ${witness}`);
}

for (let status = 200; status <= 599; status++) {
    await check('domain', status);
}

let state = seed;
function random() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
}
for (let i = 0; i < 20_000; i++) {
    const choice = random() % 12;
    const status = choice < kept.length ? kept[choice] : 200 + random() % 400;
    await check('seeded', status);
}
process.stdout.write(rows.join('\n') + '\n');
console.error(`Oracle seed=0x${seed.toString(16)} fixed=${fixed.length} domain=400 seeded=20000 caller-only=3`);

import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { stripTypeScriptTypes } from 'node:module';

const seed = 0x0af1233;
const cut = await readFile(process.argv[2], 'utf8');

function load(source) {
    const js = stripTypeScriptTypes(source.replace('export async function', 'async function'));
    return new Function('Readable', js + '\nreturn { byteRange, serveByteRange };')({
        toWeb: () => new ReadableStream(),
    });
}

function replaceOnce(source, from, to) {
    assert.equal(source.split(from).length, 2, from);
    return source.replace(from, to);
}

const fixed = [
    ['head-unsatisfiable', 'HEAD', 6, ['bytes=6-']],
    ['head-suffix', 'HEAD', 6, ['bytes=-2']],
    ['bounded', 'GET', 6, ['bytes=2-4']],
    ['empty-dash', 'GET', 0, ['bytes=-']],
    ['broken', 'GET', 6, ['broken']],
    ['missing-header', 'GET', 6, []],
    ['present-empty', 'GET', 6, ['  \t']],
    ['get-unsatisfiable', 'GET', 6, ['bytes=6-']],
    ['head-missing', 'HEAD', 6, []],
    ['empty-valid', 'GET', 0, ['bytes=0-']],
    ['empty-missing', 'GET', 0, []],
    ['zero-suffix', 'GET', 6, ['bytes=-0']],
    ['suffix-clamped', 'GET', 6, ['bytes=-23']],
    ['end-clamped', 'GET', 6, ['bytes=3-18446744073709551616']],
    ['end-less-than-start', 'GET', 6, ['bytes=4-2']],
    ['case-sensitive', 'GET', 6, ['Bytes=0-1']],
    ['repeated-header', 'GET', 6, ['bytes=0-1', 'bytes=2-3']],
    ['multiple-in-one', 'GET', 6, ['bytes=0-1,2-3']],
    ['http-trim', 'head', 6, [' \tbytes=0-1\t ']],
    ['scene-nbsp', 'GET', 6, ['\u00a0bytes=0-1\u00a0']],
    ['scene-mixed-trim', 'GET', 6, ['\u00a0\t\vbytes=0-1\f\u00a0']],
    ['whitespace-inside', 'GET', 6, ['bytes= 0-1']],
    ['non-ascii-digit', 'GET', 6, ['bytes=¹-']],
    ['big-start', 'GET', Number.MAX_SAFE_INTEGER, ['bytes=9007199254740990-']],
    ['big-end', 'GET', Number.MAX_SAFE_INTEGER, ['bytes=1-9007199254740993']],
    ['rounded-outside', 'GET', Number.MAX_SAFE_INTEGER, ['bytes=9007199254740993-']],
    ['very-long-decimal', 'GET', 6, ['bytes=-' + '9'.repeat(400)]],
    ['leading-zeros', 'GET', 6, ['bytes=' + '0'.repeat(400) + '2-3']],
    ['base-416', 'HEAD', 6, ['bytes=6-'], 1],
    ['base-200', 'GET', 6, [], 1],
    ['base-206', 'GET', 6, ['bytes=1-1'], 1],
    ['base-case-duplicates', 'GET', 6, ['bytes=0-3'], 2],
];

function request(method, fields) {
    return new Request('https://example.invalid/scene', { method, headers: fields.map(h => ['Range', h]) });
}

function base(profile) {
    const headers = { 'Cache-Control': 'no-store', 'X-Scene-Test': 'keep' };
    if (profile === 1) {
        Object.assign(headers, {
            'Content-Type': 'background/type',
            'Accept-Ranges': 'none',
            'Content-Length': '17',
            'Content-Range': 'background',
        });
    } else if (profile === 2) {
        Object.assign(headers, {
            'content-type': 'lower/type',
            'Content-Type': 'title/type',
            'content-range': 'lower-range',
            'Content-Range': 'title-range',
        });
    }
    return headers;
}

async function result(api, size, req, profile) {
    const range = api.byteRange(req.headers.get('range'), size);
    const parser = range === null ? 'full' : range === 'bad' ? 'bad' : `partial ${range.start} ${range.end}`;
    const calls = [];
    const handle = {
        async close() { calls.push('close'); },
        createReadStream(args) {
            calls.push(Object.keys(args).length ? `stream(${args.start},${args.end})` : 'stream({})');
            return {};
        },
    };
    const response = await api.serveByteRange({ size, handle }, req, base(profile), 'video/webm');
    const headers = [...response.headers].map(([key, value]) => `${key}=${value}`).join(';');
    const wire = [response.status, Number(response.body !== null), headers, calls.join(',')].join('|');
    return [parser, wire];
}

const api = load(cut);
const oldMediaGrammar = /^bytes=(\d*)-(\d*)$/;
function mediaMatches(header) {
    const text = header?.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+$/g, '');
    const found = text && oldMediaGrammar.exec(text);
    return !!(found && (found[1] || found[2]));
}
assert.equal(mediaMatches(request('GET', ['bytes=0-1']).headers.get('range')), true);
const nbsp = request('GET', ['\u00a0bytes=0-1\u00a0']).headers.get('range');
assert.equal(mediaMatches(nbsp), false);
assert.deepEqual(api.byteRange(nbsp, 6), { start: 0, end: 1 });
assert.throws(() => request('GET', ['\u2003bytes=0-1']), TypeError);
assert.throws(() => request('GET', ['bytes=0\n-1']), TypeError);

const expected = new Map();
async function emit([name, method, size, fields, profile = 0]) {
    const req = request(method, fields);
    const h = req.headers.get('range');
    const input = [Number(req.method === 'HEAD'), size, profile, Number(h !== null),
        h ? Buffer.from(h).toString('hex') : '-'].join(' ');
    const [parser, wire] = await result(api, size, req, profile);
    if (name !== 'seeded') expected.set(name, [parser, wire]);
    process.stdout.write([name, input, parser, wire].join('\t') + '\n');
}
for (const row of fixed) await emit(row);

for (const [name, from, to] of [
    ['head-before-validation', "if (range === 'bad')", "if (range === 'bad' && request.method !== 'HEAD')"],
    ['end-exclusive-length', 'range.end - range.start + 1', 'range.end - range.start'],
    ['full-stream-for-partial', 'createReadStream(range ?? {})', 'createReadStream({})'],
    ['streaming-empty-file', "request.method === 'HEAD' || !file.size", "request.method === 'HEAD'"],
]) {
    const mutant = load(replaceOnce(cut, from, to));
    let witness;
    for (const [label, method, size, fields, profile = 0] of fixed) {
        const actual = await result(mutant, size, request(method, fields), profile);
        if (actual[1] !== expected.get(label)[1]) { witness = label; break; }
    }
    assert.ok(witness, `${name} survived`);
    console.error(`Pinned JS mutant ${name}: killed by ${witness}`);
}

let state = seed;
function random() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
}
const pick = values => values[random() % values.length];
for (let i = 0; i < 20_000; i++) {
    const size = pick([0, 1, 6, random() % 200_000, Number.MAX_SAFE_INTEGER - (random() % 16)]);
    const digits = () => pick(['0', String(random() % 16), String(random()), String(size), String(size + 1),
        '9007199254740993', '9'.repeat(25 + random() % 390), '00000000000000003']);
    const a = digits(), b = digits();
    const prefix = pick(['', '', ' \t', '\u00a0', '\v', '\f\u00a0']);
    const suffix = pick(['', '', ' \t', '\u00a0', '\v', '\f\u00a0']);
    const value = pick([`bytes=${a}-${b}`, `bytes=${a}-`, `bytes=-${b}`, 'bytes=-',
        `Bytes=${a}-`, `bytes=${a}-${b},0-2`, `bytes=${a} -${b}`, '', 'other']);
    const fields = pick([[], [prefix + value + suffix], [prefix + value + suffix], [value, 'bytes=0-2']]);
    await emit(['seeded', pick(['GET', 'HEAD']), size, fields, pick([0, 0, 1, 2])]);
}
console.error(`Scene seed=0x${seed.toString(16)} fixed=${fixed.length} seeded=20000`);

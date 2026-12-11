import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { basename, extname, join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [directory, seed, random] = process.argv.slice(2);
const sources = new Map();
const verified = new Map();
for (const [file, from, to, digest] of [
    ['src/shared/share-format.ts', 10, 21, 'd8f5b5a78c6ad8b47a1f4e1496d9fddd35edc5ddf05c5045658a7209685ffe75'],
    ['src/shared/share-format.ts', 32, 34, 'ceadf1bc1f7db11711e27f533fcc790e66ff12e30e665c57a649080e1261b124'],
    ['src/shared/share-format.ts', 43, 47, '616c41e2cf708fb179eed2f387e8ee7d8a412c25fc585612020e3d15f35b35a0'],
    ['src/backend/share-build.ts', 44, 45, '0f1ff00756179ab6ffe1f34796dca664bc02fdcd2891550d53c9f4be8a0e056d'],
    ['src/backend/share-build.ts', 47, 239, '7addfb9d59cdda5854d9d412a881313b10cd856a30f4ce67c070d36e723b69de'],
    ['src/backend/diagnostics.ts', 12, 14, 'c540e07cfeade893d70b2f94f10af2b378e197b6b4adf3909b17133fdb386c97'],
    ['src/backend/diagnostics.ts', 253, 280, '8e5b6c2bd93acf6008e0d32c88e77694c2ce5876bea6f31915ce737ef60f860c'],
]) {
    if (!sources.has(file)) {
        const nested = join(directory, file);
        const path = existsSync(nested) ? nested : join(directory, basename(file));
        sources.set(file, readFileSync(path, 'utf8').split(/\r?\n/));
        verified.set(file, []);
    }
    const text = sources.get(file).slice(from - 1, to).join('\n');
    assert.equal(createHash('sha256').update(text).digest('hex'), digest, file + ':' + from + '-' + to);
    verified.get(file).push([from, to]);
}

function lines(file, from, to) {
    assert(verified.get(file).some(([lo, hi]) => lo <= from && to <= hi));
    return sources.get(file).slice(from - 1, to).join('\n');
}
const format = 'src/shared/share-format.ts';
const build = 'src/backend/share-build.ts';
const diag = 'src/backend/diagnostics.ts';
const sb = (from, to) => lines(build, from, to);
const headKeys = ['web.share.reportVerified', 'web.share.reportUnverified', 'web.share.reportRemaining'];
const fields = ['verified', 'unverified', 'remaining'];
const wire = key => key.split('.').at(-1);
class WireError extends Error {}
const context = {
    wire, WireError, wireKo: String, extname, TextDecoder, Buffer,
    originLabel: String, splitReply: body => ({body}), asyncReplyDisplay: text => text,
    webText: {in: (language, key) => language[headKeys.indexOf(key)] ?? key},
};
const oracle = runInNewContext(stripTypeScriptTypes([
    lines(format, 10, 21), lines(format, 32, 34), lines(format, 43, 47),
    lines(diag, 12, 14), lines(diag, 253, 280), sb(44, 45), sb(47, 239),
    'function turns(input, session, included, skipped) {\n' + sb(106, 121) + '\n}',
    'function first(input, observe) {\n' + sb(167, 172) + '\nobserve(wantedFile);\n}\n}',
    'function find(included, wantedFile) {\n' + sb(177, 177) + '\nreturn index;\n}',
    'function inResult(turn, file) {\nfor (const wantedFile of [file]) {\n' + sb(181, 183)
        + '\nreturn true;\n}\nreturn false;\nfunction note() {}\n}',
    '({SHARE_LIMITS, SHARE_IMAGE_TYPES, SHARE_PATH_PREFIX, shareLink, add, redact, scanText, scanReport,'
        + ' reportText, decodeText, buildShare, turns, first, find, inResult})',
].join('\n').replace(/^export /gm, '')), context);

const home = '/fixture/account';
const hex = value => Buffer.from(value).toString('hex') || '-';
const texts = items => [items.length, ...items.map(hex)].join(' ');
const numbers = values => Array.from(values, Number).join(',') || '-';
const counts = ({secrets, emails, paths}) => numbers([secrets, emails, paths]);
const zero = {secrets: 0, emails: 0, paths: 0};
const cases = [];
function add(input, expected, normalized = expected, known = 'KD-1') {
    const row = {input: input.join(' '), expected: String(expected)};
    if (normalized !== expected) Object.assign(row, {normalized: String(normalized), known});
    cases.push(row);
}
function addCounts(a, b) {
    const names = Object.keys(zero);
    const left = Object.fromEntries(names.map((key, i) => [key, BigInt(a[i])]));
    const right = Object.fromEntries(names.map((key, i) => [key, BigInt(b[i])]));
    oracle.add(left, right);
    const cap = 2n ** 62n;
    add(['add_counts', ...a, ...b], names.map(key => left[key]).join(','),
        names.map(key => left[key] < cap ? left[key] : cap).join(','), 'KD-2');
}
function turns(wanted, ids, flags) {
    const rows = [];
    let index;
    const observe = (code) => rows.push(index, code);
    const session = {turns: {
        *[Symbol.iterator]() {
            for (index = 0; index < ids.length; index++) {
                yield {id: ids[index], status: flags[index] ? 'completed' : 'running'};
            }
        },
    }};
    const included = [];
    const push = included.push.bind(included);
    included.push = turn => { observe(0); return push(turn); };
    try {
        oracle.turns({turnIds: wanted}, session, included, {
            push: row => observe({notCompleted: 1, turnLimit: 2}[row.reasonI18n]),
        });
    } catch (error) {
        assert(error instanceof WireError && error.message === 'noTurns');
        assert(!rows.some((value, i) => i % 2 === 1 && value === 0));
    }
    add(['pick_turns', texts(wanted), texts(ids), numbers(flags)], numbers(rows));
}
function files(ids, paths) {
    const files = ids.map((id, index) => ({turnId: id, path: paths[index], index}));
    const first = [];
    oracle.first({files}, file => first.push(file.index));
    add(['first_files', texts(ids), texts(paths)], numbers(first));
}
function result(path, paths, changes, deleted, ck, ckDeleted) {
    const map = (items, flags) => items.map((path, i) => ({path, kind: flags?.[i] ? 'deleted' : 'modified'}));
    const turn = {resultFiles: map(paths), changes: map(changes, deleted), checkpoint: {files: map(ck, ckDeleted)}};
    add(['in_result', hex(path), texts(paths), texts(changes), numbers(deleted), texts(ck), numbers(ckDeleted)],
        Number(oracle.inResult(turn, {path})));
}
async function draft(turns, files = [], options = {}) {
    const sizes = options.sizes?.slice();
    context.Buffer = sizes ? {byteLength: () => {
        assert(sizes.length > 0);
        return sizes.shift();
    }} : Buffer;
    try {
        return await oracle.buildShare({
            session: {title: '', turns},
            turnIds: turns.map(turn => turn.id), files,
            language: options.heads ?? headKeys, foreign: options.foreign ?? false,
            locate: options.locate ?? (() => ({folder: 'fixture', rel: 'out.txt'})),
            read: options.read ?? (async () => ({bytes: Buffer.from('ok'), at: 'fixture'})),
        });
    } finally {
        context.Buffer = Buffer;
    }
}
const turn = (properties = {}) => ({id: 'turn', status: 'completed', prompt: '', reply: '', ...properties});
const code = {fileLimit: 1, otherTurn: 2, foreign: 3, notResult: 4, outside: 5,
    imageSize: 6, textSize: 7, kind: 8, totalLimit: 9};
function gateResult(built, path) {
    const skipped = built.skipped.find(row => row.path === path);
    const value = skipped ? code[skipped.reasonI18n] : 0;
    assert.notEqual(value, undefined);
    if (!skipped) assert(built.files.some(file => file.path === path));
    return value;
}
async function pre(counted, index, foreign, inResult, spot) {
    // Seed the ladder's counter with previously accepted fixtures. A Proxy supplies
    // foreign only at the probe so earlier files can seed even conflicting gates.
    const paths = Array.from({length: counted}, (_, i) => 'seed-' + i);
    const probe = 'probe';
    const files = paths.map(path => ({turnId: 'turn', path, now: true}));
    let probing = false;
    const item = {get turnId() { probing = true; return index < 0 ? 'unknown' : 'turn'; }, path: probe, now: true};
    const options = {
        get foreign() { return foreign && probing; },
        locate: (_turn, path) => path !== probe || spot ? {folder: 'fixture', rel: 'out.txt'} : undefined,
    };
    // Forward a dynamic foreign property to the exact body.
    const built = await oracle.buildShare({
        session: {title: '', turns: [turn({resultFiles: [...paths, ...(inResult ? [probe] : [])].map(path => ({path}))})]},
        turnIds: ['turn'], files: [...files, item], language: headKeys,
        get foreign() { return options.foreign; },
        locate: options.locate, read: async () => ({bytes: Buffer.from('ok'), at: 'fixture'}),
    });
    assert.equal(built.files.filter(file => file.path !== probe).length, counted);
    add(['pre_gate', counted, index, +foreign, +inResult, +spot], gateResult(built, probe));
}
async function body(image, length, nul, valid) {
    const payload = Buffer.alloc(length, 65);
    if (nul) payload[0] = 0;
    if (!valid) payload[length - 1] = 255;
    const built = await draft([turn({resultFiles: [{path: 'probe'}]})], [{turnId: 'turn', path: 'probe', now: true}], {
        locate: () => ({folder: 'fixture', rel: image ? 'out.png' : 'out.txt'}),
        read: async () => ({bytes: payload, at: 'fixture'}),
    });
    add(['body_gate', +image, length, +nul, +valid], gateResult(built, 'probe'));
}
async function total(size, rawSize, grow, rawGrow) {
    const built = await draft([turn({resultFiles: [{path: 'probe'}]})], [{turnId: 'turn', path: 'probe', now: true}],
        {sizes: [size, rawSize, grow - 1, rawGrow - 1]});
    add(['total_gate', size, rawSize, grow, rawGrow], gateResult(built, 'probe'));
}
async function report(groups, heads) {
    const items = Object.fromEntries(fields.map((field, i) => [field, groups[i]]));
    const scanned = oracle.scanReport(items);
    add(['has_report', ...groups.map(texts)], Number(Boolean(scanned)));
    add(['report_counts', ...groups.map(texts), hex(home)], counts(scanned?.findings ?? zero));
    const built = await draft([turn({report: items})], [], {heads});
    const section = built.sections.find(s => s.kind === 'report');
    add(['report_text', ...groups.map(texts), ...heads.map(hex)],
        hex(section?.raw ?? oracle.reportText(items, heads)));
    if (scanned) {
        assert.equal(section.masked, oracle.reportText(scanned.masked, heads));
        assert.equal(counts(built.findings), counts(scanned.findings));
        add(['report_text', ...fields.map(field => texts(scanned.masked[field] ?? [])), ...heads.map(hex)], hex(section.masked));
    }
    for (const field of fields) {
        add(['mask_lines', texts(items[field]), hex(home)], texts(scanned?.masked[field] ?? []));
        add(['list_counts', texts(items[field]), hex(home)],
            counts(oracle.scanReport({[field]: items[field]})?.findings ?? zero));
    }
}
async function names(paths, prompt, engine, model) {
    const built = await draft([turn({prompt, execution: {engine, model}, attachments: paths.map(name => ({name}))})]);
    const actual = built.raw.turns[0].attachments;
    add(['base_names', texts(paths)], texts(actual));
    for (let i = 0; i < paths.length; i++) add(['base_name', hex(paths[i])], hex(actual[i]));
    add(['prompt_counts', ...[prompt, engine, model, home].map(hex)],
        counts(built.sections.find(section => section.kind === 'prompt').findings));
}
context.homedir = () => home;

for (const [fn, key] of Object.entries({share_turn_limit: 'turns', share_file_limit: 'files',
    share_text_bytes: 'textBytes', share_image_bytes: 'imageBytes', share_total_bytes: 'totalBytes'})) {
    add([fn], oracle.SHARE_LIMITS[key]);
}
add(['share_path_prefix'], hex(oracle.SHARE_PATH_PREFIX));
for (const value of ['', '/', '////', 'https://예/😀///', '한', '/a/b', '//\n', '///\r\n']) {
    add(['share_link', hex(value), hex('아이디'), hex('🔑')], hex(oracle.shareLink(value, '아이디', '🔑')));
}
const mimeCodes = new Map([['image/png', 1], ['image/jpeg', 2], ['image/gif', 3], ['image/webp', 4]]);
for (const ext of ['png', 'jpg', 'jpeg', 'gif', 'webp', 'PNG', 'svg', '', 'constructor', '__proto__', 'toString']) {
    const actual = oracle.SHARE_IMAGE_TYPES[ext];
    const spec = Object.hasOwn(oracle.SHARE_IMAGE_TYPES, ext) ? mimeCodes.get(actual) : 0;
    add(['image_mime', hex(ext)], mimeCodes.get(actual) ?? (actual ? 'truthy inherited value' : 0), spec);
}
const ids = Array.from({length: 104}, (_, i) => '턴' + i);
turns([...ids, ids[0], 'unknown'], [...ids, ids[0]], ids.map((_, i) => i !== 101).concat(true));
turns(['unknown'], ids, ids.map(() => true));
turns([], [], []);
files(['a', 'a', 'a\0b', 'a'], ['b\0c', 'b\0c', 'c', '다른']);
result('x', [], ['x'], [true], ['x'], [false]);
result('x', [], ['x'], [true], ['x'], [true]);
addCounts([0, 2, 3], [1, 5, 8]);
addCounts([2n ** 62n - 1n, 2n ** 63n - 1n, 0], [1, 4, 2n ** 63n - 1n]);
for (const bytes of [[], [0], [255], [65, 0, 255], [255, 65], [65, 0]]) {
    // A fatal decoder probe distinguishes the early NUL return from bad UTF-8.
    let decoded = false;
    context.TextDecoder = class { decode() { decoded = true; } };
    oracle.decodeText(Buffer.from(bytes));
    context.TextDecoder = TextDecoder;
    add(['has_nul', hex(bytes)], Number(!decoded));
}
for (const n of [0, 19, 20]) for (let flags = 0; flags < 16; flags++) {
    await pre(n, flags & 1 ? 0 : -1, Boolean(flags & 2), Boolean(flags & 4), Boolean(flags & 8));
}
for (const [image, limit] of [[false, oracle.SHARE_LIMITS.textBytes], [true, oracle.SHARE_LIMITS.imageBytes]]) {
    for (const length of [2, limit - 1, limit, limit + 1]) for (let flags = 0; flags < 4; flags++) {
        await body(image, length, Boolean(flags & 1), Boolean(flags & 2));
    }
}
const limit = oracle.SHARE_LIMITS.totalBytes;
for (const size of [0, limit - 1, limit]) for (const grow of [1, 2, limit]) {
    await total(size, 0, grow, 1);
    await total(0, size, 1, grow);
}
const words = ['', '한😀', 'a/b/c', 'a\\b', 'a/', '/a//', '末\\', 'a@b.example',
    'token=fixture-only', '/fixture/account/한', '/Users/example/work', 'Bearer fixture00'];
for (const value of words) {
    const scanned = oracle.scanText(value);
    add(['redact_text', hex(value), hex(home)], hex(scanned.masked));
    add(['redact_counts', hex(value), hex(home)], counts(scanned.findings));
}
await names(words, words[8], words[7], words[9]);
for (let mask = 0; mask < 8; mask++) {
    await report(fields.map((_, i) => mask & (1 << i) ? words.slice(7 + i, 10 + i) : []), ['확인', '未', '😀']);
}
let state = Number(seed) >>> 0;
function pick(n) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 8) % n;
}
const sample = () => words[pick(words.length)];
const list = () => Array.from({length: pick(8)}, sample);
const flags = xs => xs.map(() => Boolean(pick(2)));
for (let i = 0; i < Number(random); i++) {
    const input = list(), wanted = list(), path = sample(), ck = list();
    switch (i % 6) {
        case 0: turns(wanted, input, flags(input)); break;
        case 1: files(input, input.map(sample)); break;
        case 2: result(path, list(), input, flags(input), ck, flags(ck)); break;
        case 3:
            add(['find_turn', texts(input), hex(path)], oracle.find(input.map(id => ({id})), {turnId: path}));
            break;
        case 4: await names(input, sample(), sample(), sample()); break;
        case 5: await report([input, wanted, ck], [sample(), sample(), sample()]); break;
    }
}

const historical = cases.length;
turns(['a'], ['a'], [true]);
files([], []);
files(['a'], ['same']);
const cookieFixtures = [
    ['Set-Cookie:', 'Set-Cookie:<redacted>', '1,0,0'],
    ['Cookie: demo', 'Cookie: <redacted>', '1,0,0'],
    ['sEt-CoOkIe:\t', 'sEt-CoOkIe:\t<redacted>', '1,0,0'],
    ['sEt-CoOkIe:\tdemo', 'sEt-CoOkIe:\t<redacted>', '1,0,0'],
    ['x-cookie: demo', 'x-cookie: demo', '0,0,0'],
    ['Cookie: demo\r\nSet-Cookie: demo\r\na@b.example /fixture/account/a',
        'Cookie: <redacted>\r\nSet-Cookie: <redacted>\r\n<email> ~/a', '2,1,1'],
];
for (const [raw, masked, findings] of cookieFixtures) {
    const scan = oracle.scanText(raw);
    assert.equal(scan.masked, masked);
    assert.equal(counts(scan.findings), findings);
    add(['redact_text', hex(raw), hex(home)], hex(scan.masked));
    add(['redact_counts', hex(raw), hex(home)], counts(scan.findings));
    const built = await draft([turn({prompt: raw})]);
    const section = built.sections.find(item => item.kind === 'prompt');
    assert.equal(section.raw, raw);
    assert.equal(section.masked, masked);
    assert.equal(built.masked.turns[0].prompt, masked);
    assert.equal(counts(section.findings), findings);
    assert.equal(counts(built.findings), findings);
    add(['scan_prompt', ...[raw, '', '', home].map(hex)], hex(section.masked) + ';' + counts(section.findings));
}
process.stdout.write(JSON.stringify({historical, cases}));

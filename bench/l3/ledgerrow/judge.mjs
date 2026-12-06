import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import vm from 'node:vm';

const [sourcePath, excerptPath, seed, randomCount] = process.argv.slice(2);
const source = readFileSync(sourcePath, 'utf8').split(/\r?\n/);
const excerpt = readFileSync(excerptPath, 'utf8').trimEnd().split('\n');
const range = (lo, hi) => Array.from({length: hi - lo + 1}, (_, i) => lo + i);
const lines = [...range(81, 113), 116, ...range(123, 143)];
assert.equal(excerpt.length, lines.length);
lines.forEach((line, i) => assert.equal(source[line - 1], excerpt[i], `Lair line ${line}`));

let lastParsed;
const context = vm.createContext({JSON: {
    parse(text) {
        lastParsed = JSON.parse(text);
        return lastParsed;
    },
}});
// The excerpt stops before the closing brace of readMemoryOrigins.
const script = stripTypeScriptTypes(excerpt.join('\n') + '\n}\n')
    .replace(/^export /gm, '');
vm.runInContext(script, context);
const {parseDetail, parseUndo, toRun, toItem, readMemoryOrigins} = context;
const owns = Object.hasOwn;
const plain = value => value !== null && typeof value === 'object' && !Array.isArray(value);
function parseKind(text) {
    if (text === null) return 0;
    let value;
    try { value = JSON.parse(text); } catch { return 1; }
    if (plain(value)) return 2;
    if (Array.isArray(value)) return 3;
    if (value === null) return 4;
    return 5;
}

const cases = [];
const put = (op, args, expected) => cases.push([
    [op, ...args.map(value => typeof value === 'boolean' ? +value : value)].join(' '),
    (Array.isArray(expected) ? expected : [expected]).join(' '),
]);
function flags(row, names) {
    return names.reduce((bits, key, i) => bits + (owns(row, key) ? 2 ** i : 0), 0);
}

const texts = [null, '{broken', '', ...[{}, {origin: {}}, [], [1], null, 0, -7, '', '한', false, true]
    .map(value => JSON.stringify(value))];
for (const text of texts) {
    const code = parseKind(text);
    lastParsed = undefined;
    const detail = parseDetail(text);
    put('D', [code], +(detail === lastParsed));
    put('U', [code], +(parseUndo(text) !== undefined));
}
put('K', [], [0, 1, 2, 3, 4, 5]);

function item(detailText, undoText, target, outcome, code) {
    const actual = toItem({seq: '12', kind: 'memory', source_ref: 'src', state: 'done',
        target_ref: target, outcome, code, detail_json: detailText, undo_json: undoText});
    put('I', [target !== null, outcome !== null, code !== null, parseKind(undoText)],
        flags(actual, ['targetRef', 'outcome', 'code', 'undo']));
}
for (const text of texts) {
    for (const target of [null, '', '-9']) {
        for (const outcome of [null, '', 'imported']) {
            for (const code of [null, '', 'ok']) item(text, text, target, outcome, code);
        }
    }
}

function run(counts, ended) {
    const names = ['folders', 'imported', 'already', 'needs_action', 'failed', 'planned', 'undone', 'undoable'];
    const actual = toRun({id: 'r', kind: 'memory', started_at: 'start', state: 'done', ended_at: ended,
        ...Object.fromEntries(names.map((name, i) => [name, counts[i]]))});
    const c = actual.counts;
    put('R', [...counts.map(Number), ended !== null], [actual.folders, c.imported, c.already,
        c.needsAction, c.failed, c.planned, c.undone, c.undoable, +owns(actual, 'endedAt')]);
}
for (const ended of [null, '', 'end']) {
    run(['0', '1', '-2', 3, '4', 5, '6', '9007199254740991'], ended);
    run(Array(8).fill(0), ended);
}

function read(ids, rowsByRef) {
    const chunks = [];
    const db = {prepare() {
        return {all(...chunk) {
            chunks.push(chunk);
            return chunk.flatMap(ref => rowsByRef.get(ref) ?? []);
        }};
    }};
    return {chunks, found: readMemoryOrigins(db, new Set(ids))};
}

function origins(text) {
    const row = {target_ref: '0', detail_json: text, started_at: '0'};
    const {found} = read(['0'], new Map([['0', [row]]]));
    const origin = parseKind(text) === 2 ? JSON.parse(text).origin : undefined;
    const object = plain(origin);
    const fields = ['tool', 'app', 'display'];
    put('O', [object, ...fields.flatMap(key => {
        const value = object ? origin[key] : undefined;
        return [typeof value === 'string', Boolean(value)];
    })], flags(found.get('0'), fields));
}
const values = [undefined, null, '', '한', ' ', 0, 8, false, true, [], {}];
const originTexts = [...texts, ...values.map(origin => JSON.stringify({origin}))];
for (const tool of values) {
    for (const app of values) {
        for (const display of values) originTexts.push(JSON.stringify({origin: {tool, app, display}}));
    }
}
originTexts.forEach(origins);

function originsBatch(ids, refs, textAt) {
    const rowsByRef = new Map();
    for (const ref of ids) rowsByRef.set(ref, []);
    for (const [i, ref] of refs.entries()) {
        rowsByRef.get(ref).push({target_ref: ref, detail_json: textAt(i), started_at: String(i)});
    }
    // Preserve input row order within each query, independently of the bound ID order.
    const chunks = [];
    const rows = [];
    const db = {prepare() {
        return {all(...chunk) {
            chunks.push(chunk);
            const matched = chunk.flatMap(ref => rowsByRef.get(ref));
            matched.sort((a, b) => Number(a.started_at) - Number(b.started_at));
            rows.push(...matched);
            return matched;
        }};
    }};
    const found = readMemoryOrigins(db, new Set(ids));
    assert.deepEqual(chunks.flat(), ids);
    let from = 0;
    const expected = chunks.flatMap(chunk => {
        const start = from;
        from += chunk.length;
        return [start, from];
    });
    put('C', [ids.length], expected);
    const positions = new Map(rows.map((row, i) => [row.started_at, i]));
    put('L', rows.map(row => row.target_ref), Array.from(found, ([key, row]) => {
        const i = positions.get(row.at);
        assert.equal(rows[i].target_ref, key);
        return i;
    }));
}

const id = i => String(-9223372036854775808n + BigInt(i) * 104729n);
const fixedText = i => originTexts[i % originTexts.length];
for (const n of [0, 1, 499, 500, 501, 999, 1000, 1001]) {
    const ids = Array.from({length: n}, (_, i) => id(i));
    originsBatch(ids, [...ids].reverse().concat(ids.filter((_, i) => i % 3 === 0)), fixedText);
}
originsBatch(['42', '-7', '9223372036854775807'], ['-7', '42', '-7', '9223372036854775807', '42'], fixedText);
originsBatch(['-1'], ['-1', '-1', '-1'], fixedText);

let state = Number(seed) >>> 0;
function pick(n) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 8) % n;
}
for (let i = 0; i < Number(randomCount); i++) {
    const text = originTexts[pick(originTexts.length)];
    const choose = options => options[pick(options.length)];
    origins(text);
    item(text, choose(texts), choose([null, '', 'target']), choose([null, '', 'done']),
        choose([null, '', 'code']));
    run(Array.from({length: 8}, () => String(pick(200001) - 100000)), choose([null, '', 'end']));
    const ids = Array.from({length: pick(64) + 1}, (_, j) => id(j + 100));
    const refs = Array.from({length: pick(128)}, () => choose(ids));
    originsBatch(ids, refs, () => originTexts[pick(originTexts.length)]);
}
process.stdout.write(JSON.stringify(cases));

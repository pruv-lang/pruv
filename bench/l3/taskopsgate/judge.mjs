import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [file, seed, randomCount] = process.argv.slice(2);
// Expand the constructor's parameter properties for Node's strip-only mode (regex edit, one hit).
const original = readFileSync(file, 'utf8');
const properties = /constructor\(readonly (\w+):[^,]+, readonly (\w+):[^,]+, readonly (\w+)\?:[^)]+\) \{ super\(\1\);/g;
const hits = original.match(properties)?.length ?? 0;
if (hits !== 1) throw new Error(`constructor edit: ${hits} hits`);
const source = stripTypeScriptTypes(original.replace(properties,
    'constructor($1, $2, $3) { super($1); this.$1 = $1; this.$2 = $2; this.$3 = $3;'));
const oracle = await import('data:text/javascript;base64,' + Buffer.from(source).toString('base64'));
const { validOp, fitResult, guard, outcomeOf, OpFailure, TASK_FETCH_METHODS, SITE_DATA_KINDS } = oracle;
const emit = (kind, facts, expected) => console.log(JSON.stringify([kind, [kind, ...facts].join(' '), String(expected)]));

const absent = value => value === undefined;
const len = value => typeof value === 'string' ? value.length : 0;
const maybe = value => value === undefined ? 'none' : '+' + value;
const maybeLen = value => maybe(absent(value) ? undefined : len(value));
const integer = value => maybe(Number.isSafeInteger(value) ? value : undefined);
const safe = value => absent(value) || Number.isSafeInteger(value);
const optionalText = value => absent(value) || typeof value === 'string';
const optionalArray = value => absent(value) || Array.isArray(value);
const list = value => {
    const items = Array.isArray(value) ? value : [];
    return [items.length, items.reduce((max, item) => Math.max(max, len(item)), 0), items.every(item => len(item) > 0)];
};

function valid(value) {
    const op = value ?? {};
    let kind = op.op;
    let facts;
    switch (kind) {
        case 'read':
            facts = [optionalArray(op.selectors) && optionalArray(op.attrs) &&
                (absent(op.text) || typeof op.text === 'boolean') && safe(op.offset) && safe(op.limit),
                ...list(op.selectors), ...list(op.attrs), integer(op.offset), integer(op.limit)];
            break;
        case 'click':
            facts = [absent(op.selector) ? safe(op.x) && safe(op.y) : optionalText(op.selector) && safe(op.index),
                maybeLen(op.selector), integer(op.index), integer(op.x), integer(op.y)];
            break;
        case 'wait':
            facts = [[op.selector, op.urlIncludes, op.expression].every(optionalText) && safe(op.timeoutMs),
                maybeLen(op.selector), maybeLen(op.urlIncludes), maybeLen(op.expression), integer(op.timeoutMs)];
            break;
        case 'evaluate': facts = [len(op.expression)]; break;
        case 'fetch': {
            const record = op.headers !== null && typeof op.headers === 'object' && !Array.isArray(op.headers);
            const entries = record ? Object.entries(op.headers) : [];
            const names = list(entries.map(([name]) => name));
            const values = entries.map(([, value]) => value);
            facts = [optionalText(op.body) && (absent(op.headers) || record) && values.every(v => typeof v === 'string'),
                len(op.url), absent(op.method) || TASK_FETCH_METHODS.includes(op.method), maybeLen(op.body),
                names[0], names[1], list(values)[1], names[2]];
            break;
        }
        case 'fill': facts = [typeof op.value === 'string', len(op.selector), len(op.value)]; break;
        case 'press': facts = [len(op.key)]; break;
        case 'goto': facts = [len(op.url)]; break;
        case 'handoff-show': facts = [len(op.title)]; break;
        case 'clear-site-data':
            facts = [absent(op.kinds) || Array.isArray(op.kinds) && op.kinds.every(k => SITE_DATA_KINDS.includes(k))];
            break;
        case 'screenshot':
        case 'cookies': facts = []; break;
        default: kind = 'other'; facts = [];
    }
    emit(kind, facts, validOp(value));
}

function fit(value) {
    const size = JSON.stringify(value ?? null).length;
    let accepted = true;
    try { fitResult(value); } catch (error) {
        if (!(error instanceof OpFailure) || error.code !== 'limit' || error.sent !== true) throw error;
        accepted = false;
    }
    emit('fit', [size], accepted);
}

function outcome(sent, error, matched, label) {
    let expected;
    try {
        const result = outcomeOf({ sent, error, matched, label }, 'about:blank');
        if (result.sent !== true) throw new Error('unexpected successful outcome');
        expected = 'sent:' + (result.label?.length ?? 0);
    } catch (failure) {
        if (!(failure instanceof OpFailure)) throw failure;
        expected = failure.code === 'ambiguous' ? 'ambiguous:' + failure.value.matched : failure.code;
    }
    emit('outcome', [typeof sent === 'boolean' ? sent : 'other',
        ['ambiguous', 'timeout'].includes(error) ? error : 'other',
        maybe(typeof matched === 'number' ? matched : undefined), len(label)], expected);
}

function script(deadline) {
    emit('guard', [Object.is(deadline, -0) ? '-0' : deadline],
        'x' + Buffer.from(guard(deadline)).toString('hex'));
}

const str = n => 'x'.repeat(n);
const lengths = (max, f) => [0, 1, max - 1, max, max + 1].forEach(n => f(str(n)));
const vals = (max, f) => [undefined, null, '1', NaN, Infinity, 0.5, -2, -1, 0, 1, max, max + 1].forEach(f);
const cases = (op, field, values, base = {}) => values.forEach(value => valid({ op, ...base, [field]: value }));
const stringField = (op, field, max, base = {}) => {
    lengths(max, value => valid({ op, ...base, [field]: value }));
    cases(op, field, [undefined, null, 1, '🙂'.repeat(Math.floor(max / 2)), '🙂'.repeat(Math.floor(max / 2) + 1)], base);
};
const headerCount = count => Object.fromEntries(Array.from({ length: count }, (_, i) => ['h' + i, '']));

for (const bad of [null, undefined, 4, 'read', {}, [], { op: 'unknown' }, { op: 'windows' }]) valid(bad);
for (const op of ['read', 'click', 'wait', 'evaluate', 'fetch', 'fill', 'press', 'goto', 'handoff-show',
    'clear-site-data', 'screenshot', 'cookies']) valid({ op });
cases('read', 'selectors', [null, {}, [], [''], [1], ...[199, 200, 201].map(n => Array(n).fill('a'))]);
cases('read', 'attrs', [null, {}, [], [''], [1], ...[19, 20, 21].map(n => Array(n).fill('a'))]);
lengths(1000, value => valid({ op: 'read', selectors: ['a', value] }));
lengths(100, value => valid({ op: 'read', attrs: ['a', value] }));
cases('read', 'text', [null, true, false, 'true']);
vals(Number.MAX_SAFE_INTEGER, offset => valid({ op: 'read', offset }));
vals(500, limit => valid({ op: 'read', limit }));
stringField('click', 'selector', 1000, { x: 0, y: 0 });
vals(10000, index => valid({ op: 'click', selector: 'a', index, x: null }));
for (const field of ['x', 'y']) vals(100000, value => valid({ op: 'click', x: 0, y: 0, [field]: value, index: null }));
for (const [field, max] of [['selector', 1000], ['urlIncludes', 4000], ['expression', 100000]]) {
    stringField('wait', field, max);
    vals(60000, timeoutMs => valid({ op: 'wait', [field]: 'a', timeoutMs }));
}
for (let mask = 0; mask < 8; mask++) {
    valid({ op: 'wait', selector: mask & 1 ? 's' : undefined,
        urlIncludes: mask & 2 ? 'u' : undefined, expression: mask & 4 ? 'e' : undefined });
}
stringField('evaluate', 'expression', 100000);
stringField('fetch', 'url', 10000);
stringField('fetch', 'body', 1048576, { url: 'a' });
cases('fetch', 'method', [undefined, ...TASK_FETCH_METHODS, 'get', 'OPTIONS', '', null], { url: 'a' });
cases('fetch', 'headers', [undefined, null, 3, [], {}, { a: 7 }, ...[49, 50, 51].map(headerCount)], { url: 'a' });
lengths(200, name => valid({ op: 'fetch', url: 'a', headers: { [name]: '' } }));
lengths(8000, value => valid({ op: 'fetch', url: 'a', headers: { a: value } }));
stringField('fill', 'selector', 1000, { value: '' });
stringField('fill', 'value', 10000, { selector: 'a' });
stringField('press', 'key', 40);
stringField('goto', 'url', 10000);
stringField('handoff-show', 'title', 10000);
cases('clear-site-data', 'kinds', [undefined, null, 'cookies', [], SITE_DATA_KINDS,
    ['cookies', 'cookies'], ['cache', 'bad'], [1]]);
valid({ op: 'screenshot', selector: null });
valid({ op: 'cookies', kinds: null });

for (const size of [2, 262143, 262144, 262145]) fit(str(size - 2));
fit(null);
fit('🙂'.repeat(131071));
fit('🙂'.repeat(131072));
for (const sent of [true, false, undefined, 'unknown', 1])
    for (const error of ['ambiguous', 'timeout', 'other', undefined])
        for (const matched of [undefined, null, '1', 0, 1, 10001, Number.MAX_SAFE_INTEGER])
            outcome(sent, error, matched);
// Fixed label cases: absent, empty, not a string, around the cap, a surrogate pair on unit 60, and failed results.
let fixed = 0;
const labelCase = (sent, error, matched, label) => { fixed++; outcome(sent, error, matched, label); };
for (const label of [undefined, '', 7, {}, ...[1, 59, 60, 61, 200].map(n => 'x'.repeat(n)), 'x'.repeat(59) + '🙂'])
    labelCase(true, undefined, undefined, label);
for (const [error, matched] of [['ambiguous', 2], ['timeout', undefined], ['not-found', undefined]])
    for (const label of ['x', 'x'.repeat(61)]) labelCase(false, error, matched, label);
console.error(`fixed label cases: ${fixed}`);
const edge = 2 ** 53;
for (const deadline of [-edge, -edge + 1, -100.75, -2, -1.5, -1, -0.5, -Number.MIN_VALUE,
    -0, 0, Number.MIN_VALUE, 0.5, 0.9999999999999999, 1, 1.5, 1e12 + 0.75, edge - 1, edge]) script(deadline);

let state = Number(seed) >>> 0;
function pick(n) {
    state = (Math.imul(1664525, state) + 1013904223) >>> 0;
    return Math.floor(state * n / 4294967296);
}
const from = values => values[pick(values.length)];
const near = max => from([0, 1, max - 1, max, max + 1, pick(max + 2)]);
const word = max => str(near(max));
for (let i = 0; i < Number(randomCount); i++) {
    // Share templates across random cases while varying independent fields.
    const options = [
        () => ({ op: 'read', selectors: Array(near(200)).fill(word(1000)), attrs: Array(near(20)).fill(word(100)),
            limit: near(500), offset: pick(3) ? near(20) : -1 }),
        () => ({ op: 'click', selector: from([undefined, word(1000)]), index: near(10000), x: near(100000), y: near(100000) }),
        () => ({ op: 'wait', [from(['selector', 'urlIncludes', 'expression'])]: word(4000), timeoutMs: near(60000) }),
        () => ({ op: 'evaluate', expression: word(100000) }),
        () => ({ op: 'fetch', url: word(10000), method: from([...TASK_FETCH_METHODS, 'GETT']),
            headers: pick(2) ? headerCount(near(50)) : { [word(200)]: word(8000) }, body: word(128) }),
        () => ({ op: 'fill', selector: word(1000), value: word(10000) }),
        () => ({ op: 'press', key: word(40) }),
        () => ({ op: 'goto', url: word(10000) }),
        () => ({ op: 'handoff-show', title: word(10000) }),
        () => ({ op: 'clear-site-data', kinds: [from([...SITE_DATA_KINDS, 'bad'])] }),
    ];
    valid(from(options)());
    fit(str(262142 + pick(401) - 200));
    outcome(from([true, false, undefined]), from(['ambiguous', 'timeout', 'other']), from([undefined, pick(100000)]),
        from([undefined, '', 5, str(near(60)), str(pick(300))]));
    script((pick(2_000_000) - 1_000_000) / 8);
}

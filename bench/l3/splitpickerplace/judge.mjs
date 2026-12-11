import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { isDeepStrictEqual } from 'node:util';
import vm from 'node:vm';

const [blob, ...runners] = process.argv.slice(2);
const source = readFileSync(blob, 'utf8').replace(/^import .*;$/gm, '').replace(/^export /gm, '');
const invalid = 'anchor.disabled || rect.width === 0 || rect.height === 0';
const left = 'Math.max(4, Math.min(rect.right - width, window.innerWidth - width - 4))';
const top = 'rect.bottom + 4';
function replace(text, from, to) {
    assert.equal(text.split(from).length, 2, from);
    return text.replace(from, to);
}
const build = text => new vm.Script(stripTypeScriptTypes(text) + '\nopenPaneSplitPicker');
const original = build(source);
const substituted = build(replace(replace(replace(source, 'if (' + invalid + ')', `
    const disabled = anchor.disabled;
    const anchorWidth = disabled ? 1 : rect.width;
    const anchorHeight = disabled || anchorWidth === 0 ? 1 : rect.height;
    if (invalidAt(disabled, anchorWidth, anchorHeight))`),
    left, 'leftAt(rect.right, width, window.innerWidth)'), top, 'topAt(rect.bottom)'));
const [invalidOracle, leftOracle, topOracle] = vm.runInNewContext(`[
    (disabled, width, height) => {
        const anchor = { disabled }, rect = { width, height };
        return ${invalid};
    },
    (right, width, innerWidth) => {
        const rect = { right }, window = { innerWidth };
        return ${left};
    },
    bottom => {
        const rect = { bottom };
        return ${top};
    },
]`);
const oracles = [invalidOracle, leftOracle, topOracle];
const mutations = [
    ['reversed-clamp', 3, build(replace(source, left,
        'Math.min(Math.max(4, rect.right - width), window.innerWidth - width - 4)'))],
    ['rounded-left', 4, build(replace(source, left, 'Math.round(' + left + ')'))],
    ['rect-left', 0, build(replace(source, left, left.replace('rect.right', 'rect.left')))],
    ['zero-is-valid', 6, build(replace(source, invalid, 'anchor.disabled'))],
    ['missing-second-place', 9, build(replace(source, 'own.reposition();', ''))],
];

function trace(script, fixture, lookup = (entry, ...args) => oracles[entry](...args)) {
    const events = [];
    const calls = [[], [], []];
    let current = fixture.first;
    const anchor = {
        get disabled() { events.push(['get', 'disabled']); return current.disabled; },
        getBoundingClientRect() {
            events.push(['rect']);
            const rect = {};
            for (const k of ['width', 'height', 'left', 'right', 'bottom']) {
                Object.defineProperty(rect, k, { get() {
                    events.push(['get', k]);
                    return current[k];
                } });
            }
            return rect;
        },
        setAttribute(key, value) { events.push(['aria', key, value]); },
    };
    const window = {
        get innerWidth() { events.push(['get', 'innerWidth']); return current.innerWidth; },
    };
    let reposition;
    let tiles = 0;
    const open = script.runInNewContext({
        window,
        document: { body: { append() { events.push(['append']); } } },
        node(name) {
            if (name === 'button') {
                const tile = ++tiles;
                return {
                    setAttribute() {},
                    addEventListener() {},
                    focus(options) { events.push(['focus', tile, options.preventScroll]); },
                };
            }
            return {
                style: new Proxy({}, { set(style, key, value) {
                    events.push(['style', key, value]);
                    return Reflect.set(style, key, value);
                } }),
                setAttribute() {},
                append() {},
                addEventListener() {},
                remove() { events.push(['remove']); },
                get offsetWidth() { events.push(['get', 'pickerWidth']); return current.pickerWidth; },
            };
        },
        panesText: key => key,
        icon: () => '',
        escapeHtml: text => text,
        openPopover({ place, onClose }) {
            const handle = {
                open: true,
                reposition() {
                    events.push(['reposition']);
                    place();
                },
                close(reason) {
                    events.push(['close', reason]);
                    if (this.open) {
                        this.open = false;
                        onClose();
                    }
                },
            };
            events.push(['open']);
            place();
            if (fixture.second) current = fixture.second;
            reposition = handle;
            return handle;
        },
        invalidAt: (...args) => call(0, args),
        leftAt: (...args) => call(1, args),
        topAt: (...args) => call(2, args),
    });
    function call(entry, args) {
        calls[entry].push(args);
        return lookup(entry, ...args);
    }
    const answer = open({ anchor, runH() {}, runV() {}, keyH: '', keyV: '', hDisabled: fixture.hDisabled });
    if (fixture.resize && reposition.open) {
        current = fixture.resize;
        events.push(['resize']);
        reposition.reposition();
    }
    return { answer, events, stillOpen: reposition.open, calls };
}

const dimensions = (overrides = {}) => ({
    disabled: false, width: 20, height: 10, left: 60, right: 80, bottom: 18,
    pickerWidth: 37, innerWidth: 120, ...overrides,
});
const fixture = (name, overrides = {}, options = {}) => ({ name, first: dimensions(overrides), ...options });
const fixed = [
    fixture('right-aligned'),
    fixture('left clipping', { right: 14 }),
    fixture('right clipping', { right: 122 }),
    fixture('viewport narrower than picker', { innerWidth: 70, pickerWidth: 80 }),
    fixture('fractional', { right: 89.125, bottom: 19.375 }, { hDisabled: true }),
    fixture('disabled', { disabled: true }, { resize: dimensions() }),
    fixture('zero width', { width: -0 }),
    fixture('zero height', { height: 0 }),
    fixture('near-zero dimensions', { width: Number.MIN_VALUE, height: -Number.MIN_VALUE }),
    fixture('hidden on post-open placement', {}, { second: dimensions({ width: 0 }) }),
    fixture('hidden on resize', {}, { resize: dimensions({ height: 0 }) }),
];

const seed = 0x51e17a1e;
let state = seed;
function random() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
}
const numeric = fixed.map(({ first }) => first);
numeric.push(dimensions({ right: Number.MAX_VALUE, pickerWidth: -Number.MAX_VALUE, innerWidth: Number.MAX_VALUE }),
    dimensions({ bottom: -4 }), dimensions({ bottom: -0 }));
for (let i = 0; i < 20_000; ++i) {
    numeric.push(dimensions({
        disabled: i % 17 === 0,
        width: i % 13 === 0 ? 0 : random() / 7_908_777,
        height: i % 11 === 0 ? -0 : random() / 65_000_019,
        right: (random() | 0) / 7_908_777,
        bottom: (random() | 0) / 1_000_019,
        pickerWidth: random() % 500,
        innerWidth: random() % 1000,
    }));
}
const fixtures = [...fixed];
for (let i = 0; i < 48; ++i) {
    const measurements = numeric[random() % numeric.length];
    fixtures.push(fixture('seeded ' + i, measurements,
        { resize: dimensions({ height: i % 2 ? 0 : 30 }) }));
}
const effects = ({ calls, ...rest }) => rest;
const expected = fixtures.map(f => effects(trace(original, f)));
const reads = i => expected[i].events.filter(event => event[0] === 'get').map(event => event[1]);
const output = i => expected[i].events.filter(([kind]) => kind === 'style' || kind === 'focus' ||
    kind === 'aria' || kind === 'close' || kind === 'remove');
assert(output(0).some(event => isDeepStrictEqual(event, ['style', 'left', '43px'])));
assert(output(2).some(event => isDeepStrictEqual(event, ['style', 'left', '79px'])));
assert(output(3).some(event => isDeepStrictEqual(event, ['style', 'left', '4px'])));
assert(output(4).some(event => isDeepStrictEqual(event, ['style', 'left', '52.125px'])));
assert(output(4).some(event => isDeepStrictEqual(event, ['style', 'top', '23.375px'])));
assert.deepEqual(output(4).at(-1), ['focus', 2, true]);
assert.deepEqual(reads(5), ['disabled', 'disabled']);
assert.deepEqual(reads(6), ['disabled', 'width', 'disabled', 'width']);
assert.deepEqual(reads(7), ['disabled', 'width', 'height', 'disabled', 'width', 'height']);
assert(expected[8].answer);
assert(!expected[9].answer && !expected[9].stillOpen);
assert(expected[10].answer && !expected[10].stillOpen);
for (const i of [5, 6, 7, 9, 10]) {
    assert.deepEqual(output(i).slice(-3), [['close', 'external'], ['remove'], ['aria', 'aria-expanded', 'false']]);
}
for (const [name, index, mutant] of mutations) {
    const witness = fixed[index];
    assert(!isDeepStrictEqual(effects(trace(mutant, witness)), expected[index]), name);
    console.log('KILLED', name, witness.name);
}

const view = new DataView(new ArrayBuffer(8));
function hex(value) {
    view.setFloat64(0, value);
    return view.getBigUint64(0).toString(16).padStart(16, '0');
}
function number(value) {
    view.setBigUint64(0, BigInt('0x' + value));
    return view.getFloat64(0);
}
const encode = value => typeof value === 'boolean' ? String(+value) : hex(value);
const key = args => args.map(encode).join(' ');
const parts = f => [[f.disabled, f.width, f.height], [f.right, f.pickerWidth, f.innerWidth], [f.bottom]];
const rows = numeric.map(parts);
for (const [i, f] of fixtures.entries()) {
    const alternate = trace(substituted, f);
    assert.deepEqual(effects(alternate), expected[i], f.name);
    for (let entry = 0; entry < 3; ++entry) {
        for (const args of alternate.calls[entry]) {
            const row = parts(dimensions());
            row[entry] = args;
            rows.push(row);
        }
    }
}
const input = rows.map(row => key(row.flat())).join('\n') + '\n';
for (const runner of runners) {
    const child = spawnSync(runner, { input, encoding: 'utf8', maxBuffer: 4 << 20 });
    assert.ifError(child.error);
    assert.equal(child.status, 0, child.stderr);
    const actual = child.stdout.trimEnd().split('\n');
    assert.equal(actual.length, rows.length);
    const result = [new Map(), new Map(), new Map()];
    for (const [i, row] of rows.entries()) {
        const [invalid, left, top] = actual[i].split(' ');
        const values = [invalid === '1', number(left), number(top)];
        assert.match(invalid, /^[01]$/);
        assert.deepEqual(values, row.map((args, entry) => oracles[entry](...args)), runner + ': ' + i);
        for (let entry = 0; entry < 3; ++entry) result[entry].set(key(row[entry]), values[entry]);
    }
    const lookup = (entry, ...args) => {
        const id = key(args);
        assert(result[entry].has(id), id);
        return result[entry].get(id);
    };
    for (const [i, f] of fixtures.entries()) {
        assert.deepEqual(effects(trace(substituted, f, lookup)), expected[i], f.name);
    }
    console.log('MATCH', runner, rows.length, 'scalar triples,', fixtures.length,
        'host traces, seed=0x' + seed.toString(16));
}

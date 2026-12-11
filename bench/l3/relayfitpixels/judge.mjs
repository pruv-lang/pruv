import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [fitBlob, viewportBlob, ...runners] = process.argv.slice(2);
const source = path => readFileSync(path, 'utf8').replace(/^import .*;$/gm, '').replace(/^export /gm, '');
const relay = stripTypeScriptTypes(source(fitBlob));
const viewportSource = source(viewportBlob).match(/^function relayViewport\([\s\S]*?^}/m)?.[0];
assert(viewportSource);
const viewport = stripTypeScriptTypes(viewportSource);
const scaleExpr = 'Math.min(inner.width / size.width, inner.height / size.height)';
const extentExpr = axis => `Math.max(1, Math.floor(size.${axis} * scale))`;
const build = body => new vm.Script(viewport + '\n' + body + '\n({fitRelay, relayViewport})');
const original = build(relay);

function replace(text, from, to) {
    assert.equal(text.split(from).length, 2, from);
    return text.replace(from, to);
}
const instrumented = build(replace(replace(replace(relay, scaleExpr,
    'scaleAt(inner.width, inner.height, size.width, size.height)'),
    extentExpr('width'), 'extentAt(size.width, scale)'),
    extentExpr('height'), 'extentAt(size.height, scale)'));

const evaluate = new vm.Script(`(w, h, sw, sh) => {
    const inner = {width: w, height: h}, size = {width: sw, height: sh};
    const scale = ${scaleExpr};
    return [scale, ${extentExpr('width')}, ${extentExpr('height')}];
}`).runInNewContext();
const evaluateExtent = new vm.Script(`(source, scale) => {
    const size = {width: source};
    return ${extentExpr('width')};
}`).runInNewContext();
// Lock the scalar expressions to the pinned call sites before evaluating them
// on fractional and extreme dimensions that do not require constructing a DOM.
assert(relay.includes(scaleExpr) && relay.includes(extentExpr('width')) && relay.includes(extentExpr('height')));

const mutations = [
    ['select-larger', build(replace(relay, scaleExpr, scaleExpr.replace('Math.min', 'Math.max')))],
    ['round', build(replace(replace(relay, extentExpr('width'), extentExpr('width').replace('floor', 'round')),
        extentExpr('height'), extentExpr('height').replace('floor', 'round')))],
    ['no-upscale', build(replace(relay, scaleExpr, `Math.min(1, ${scaleExpr})`))],
    ['no-pixel-minimum', build(replace(replace(relay, extentExpr('width'), 'Math.floor(size.width * scale)'),
        extentExpr('height'), 'Math.floor(size.height * scale)'))],
    ['either-dimension-equal', build(replace(relay, 'style.width === width &&', 'style.width === width ||'))],
];

const bits = new DataView(new ArrayBuffer(8));
function hex(value) {
    bits.setFloat64(0, value);
    return bits.getBigUint64(0).toString(16).padStart(16, '0');
}
function float(raw) {
    bits.setBigUint64(0, BigInt('0x' + raw));
    return bits.getFloat64(0);
}
const key = args => args.map(hex).join(' ');
const size = (width, height) => ({ width, height });

function stageFor(width, height, options = {}) {
    const clientWidth = options.clientWidth ?? width + 4;
    const clientHeight = options.clientHeight ?? height + 3;
    return {
        clientWidth, clientHeight,
        offsetWidth: clientWidth + 3 + 7,
        offsetHeight: clientHeight + 2 + 5,
        rect: size(width + 3.25 + 3 + 7 + 0.625, height + 2.5 + 2 + 5 + 0.5),
        viaWindow: options.viaWindow,
    };
}

function trace(script, fixture, scaleLookup = (...args) => evaluate(...args)[0], extentLookup = evaluateExtent) {
    let events = [];
    const writes = [];
    const scales = [];
    const extents = [];
    const styleOf = (name, style) => new Proxy(style, {
        set(values, property, value) {
            events.push([name, property, value]);
            values[property] = value;
            return true;
        },
    });
    const computed = {
        paddingLeft: '1.25px', paddingRight: '2px', paddingTop: 'bad', paddingBottom: '2.5px',
        borderLeftWidth: '1.25px', borderRightWidth: '1.75px',
        borderTopWidth: '1px', borderBottomWidth: '1px',
    };
    const window = {
        devicePixelRatio: 1.75,
        getComputedStyle(stage) {
            assert.equal(stage, root.parentElement);
            events.push(['computed']);
            return computed;
        },
    };
    const root = { parentElement: null, style: styleOf('root', { width: fixture.rootWidth ?? '' }) };
    const intrinsic = fixture.intrinsic ?? size(99, 73);
    const image = {
        get naturalWidth() { events.push(['intrinsic-width']); return intrinsic.width; },
        get naturalHeight() { events.push(['intrinsic-height']); return intrinsic.height; },
        style: styleOf('image', { width: fixture.imageWidth ?? '', height: fixture.imageHeight ?? '' }),
    };
    const view = {
        root, image, natural: fixture.natural, op: null,
        opDot: styleOf('paint-dot', {}),
        opTo: styleOf('paint-to', {}),
        syncPick() { events.push(['sync']); },
    };
    const { fitRelay, relayViewport } = script.runInNewContext({
        window,
        scaleAt(...args) {
            scales.push(args);
            return scaleLookup(...args);
        },
        extentAt(...args) {
            extents.push(args);
            return extentLookup(...args);
        },
    });
    for (const stage of fixture.frames) {
        root.parentElement = stage ? {
            ...stage,
            ownerDocument: { defaultView: stage.viaWindow ? null : window },
            getBoundingClientRect() { events.push(['rect']); return stage.rect; },
        } : null;
        const inner = relayViewport(root);
        const viewportEvents = events;
        events = [];
        fitRelay(view);
        writes.push({
            inner: inner ? [inner.width, inner.height, inner.scale] : null,
            viewportEvents, events,
            css: [image.style.width, image.style.height, root.style.width],
        });
        events = [];
    }
    return { writes, scales, extents };
}

const cases = [
    { name: 'landscape 3:2', natural: size(3, 2), frames: [stageFor(10, 10)], css: ['10px', '6px', '10px'] },
    { name: 'portrait 2:3', natural: size(2, 3), frames: [stageFor(10, 10)], css: ['6px', '10px', '6px'] },
    { name: 'equal aspect', natural: size(30, 60), frames: [stageFor(12, 24)], css: ['12px', '24px', '12px'] },
    { name: 'fractional small axis', natural: size(4000, 1), frames: [stageFor(10, 10)], css: ['10px', '1px', '10px'] },
    { name: 'invalid stored overrides intrinsic', natural: size(0, 20), frames: [stageFor(10, 10)],
        imageWidth: '2px', imageHeight: '3px', rootWidth: '2px', css: ['', '', ''] },
    { name: 'intrinsic dimensions', natural: null, intrinsic: size(5, 10),
        frames: [stageFor(8, 10, { viaWindow: true })], css: ['5px', '10px', '5px'] },
    { name: 'missing stage', natural: size(5, 10), frames: [null], imageWidth: '5px',
        imageHeight: '10px', rootWidth: '5px', css: ['', '', ''] },
    { name: 'empty viewport', natural: size(5, 10), frames: [stageFor(0, 5)], imageWidth: '5px',
        imageHeight: '10px', rootWidth: '5px', css: ['', '', ''] },
    { name: 'same frame and only height changes', natural: size(3, 2),
        frames: [stageFor(10, 5), stageFor(10, 5), stageFor(7, 8)], css: ['7px', '4px', '7px'] },
    { name: 'same image CSS short circuits wrong root width', natural: size(3, 2),
        frames: [stageFor(10, 10)], imageWidth: '10px', imageHeight: '6px', rootWidth: '900px',
        css: ['10px', '6px', '900px'] },
    { name: 'client cap before scaling', natural: size(1, 1),
        frames: [stageFor(10, 10, { clientWidth: 10 })], css: ['6px', '6px', '6px'] },
];

const seed = 0x8f047131;
let state = seed;
function random() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
}

const numeric = [
    [10, 10, 3, 2], [10, 10, 2, 3], [10, 10, 4000, 1], [1, 1, 0.1, 0.1],
    [0.25, 2.5, 0.3, 1.1], [1, 2, Number.MAX_VALUE, Number.MIN_VALUE],
    [Number.MAX_VALUE, Number.MAX_VALUE, Number.MIN_VALUE, Number.MIN_VALUE],
    [Number.MIN_VALUE, Number.MIN_VALUE, Number.MAX_VALUE, Number.MAX_VALUE],
];
for (let i = 0; i < 20_000; ++i) {
    const extents = Array.from({ length: 4 }, () => (random() + 1) / 1024);
    if (i % 4 === 0) {
        for (let j = 0; j < extents.length; ++j) extents[j] *= 2 ** (random() % 1981 - 1000);
    }
    assert(extents.every(x => Number.isFinite(x) && x > 0));
    numeric.push(extents);
}
const fixtures = [...cases];
for (let i = 0; i < 48; ++i) {
    const stage = stageFor(1 + random() % 1800, 1 + random() % 1100);
    fixtures.push({
        name: `seeded ${i}`,
        natural: size((1 + random() % 95000) / 31.5, (1 + random() % 95000) / 31.5),
        frames: [stage, stage, stageFor(1 + random() % 1900, 1 + random() % 1200)],
    });
}

const expected = fixtures.map(f => {
    const reference = trace(original, f);
    const observed = trace(instrumented, f);
    assert.deepEqual(observed.writes, reference.writes, f.name);
    assert.equal(observed.extents.length, observed.scales.length * 2, f.name);
    numeric.push(...observed.scales);
    return reference.writes;
});
for (const [i, f] of cases.entries()) assert.deepEqual(expected[i].at(-1).css, f.css, f.name);
const effectTags = frame => frame.events.map(event => event[0]);
assert.deepEqual(expected[0][0].inner, [10, 10, 1.75]);
assert.deepEqual(effectTags(expected[0][0]),
    ['computed', 'rect', 'image', 'image', 'root', 'sync', 'paint-dot', 'paint-to']);
assert(!effectTags(expected[4][0]).some(tag => tag.startsWith('intrinsic') || tag === 'computed'));
assert.deepEqual(effectTags(expected[5][0]).slice(0, 3), ['intrinsic-width', 'intrinsic-width', 'intrinsic-height']);
assert.equal(expected[6][0].inner, null);
assert.equal(expected[7][0].inner, null);
assert.deepEqual(expected[8].map(frame => frame.css), [['7px', '5px', '7px'], ['7px', '5px', '7px'], ['7px', '4px', '7px']]);
assert.deepEqual(effectTags(expected[8][1]), ['computed', 'rect']);
assert.equal(effectTags(expected[8][2]).filter(tag => tag === 'sync').length, 1);
assert.deepEqual(effectTags(expected[9][0]), ['computed', 'rect']);
assert.deepEqual(expected[10][0].inner, [6.75, 10, 1.75]);

for (const [name, mutant] of mutations) {
    const witness = cases.find((f, i) => {
        const writes = trace(mutant, f).writes;
        try {
            assert.deepEqual(writes, expected[i]);
            return false;
        } catch {
            return true;
        }
    });
    assert(witness, name);
    console.log('KILLED', name, witness.name);
}

const inputs = numeric.map(key);
const values = numeric.map(args => key(evaluate(...args)));
for (const runner of runners) {
    const child = spawnSync(runner, { input: inputs.join('\n') + '\n', encoding: 'utf8', maxBuffer: 4 << 20 });
    assert.ifError(child.error);
    assert.equal(child.status, 0, child.stderr);
    const actual = child.stdout.trimEnd().split('\n');
    assert.equal(actual.length, values.length);
    const scales = new Map();
    const extents = new Map();
    for (const [i, input] of inputs.entries()) {
        assert.equal(actual[i], values[i], `${runner} scalar ${input}`);
        const [scale, width, height] = actual[i].split(' ').map(float);
        scales.set(input, scale);
        extents.set(key([numeric[i][2], scale]), width);
        extents.set(key([numeric[i][3], scale]), height);
    }
    const lookup = table => (...args) => {
        const input = key(args);
        assert(table.has(input), input);
        return table.get(input);
    };
    for (const [i, f] of fixtures.entries()) {
        assert.deepEqual(trace(instrumented, f, lookup(scales), lookup(extents)).writes, expected[i], f.name);
    }
    console.log('MATCH', runner, values.length, 'bit-exact triples,', fixtures.length,
        'host sequences, seed=0x' + seed.toString(16));
}

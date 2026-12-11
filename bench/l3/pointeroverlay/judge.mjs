import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { stripTypeScriptTypes } from 'node:module';

const seed = 0x0af2233;
const cut = await readFile(process.argv[2], 'utf8');

function replaceOnce(source, from, to) {
    assert.equal(source.split(from).length, 2, from);
    return source.replace(from, to);
}

function load(source) {
    // Expose closure state for inspection. Operational code is the pinned factory.
    const watched = replaceOnce(source, 'return { el, place, resize, clear, dispose: clear };',
        'return { el, place, resize, clear, dispose: clear, inspect: () => ({ last, shownAt }) };');
    const js = stripTypeScriptTypes(watched.replace('export function createAgentPointer', 'function createAgentPointer'));
    return new Function('node', 'setTimeout', 'clearTimeout', js + '\nreturn createAgentPointer;');
}

const bits = x => {
    const bytes = Buffer.alloc(8);
    bytes.writeDoubleBE(x);
    return bytes.toString('hex');
};
const point = at => at ? [bits(at.x), bits(at.y)].join(' ') : '-';
const rect = box => box ? [point(box), bits(box.w), bits(box.h)].join(' ') : '-';
const sample = at => at ? [point(at), at.action, rect(at.box)].join(' ') : '-';
const measure = (pageWidth, pageHeight, width, height) => ({ pageWidth, pageHeight, width, height });
const at = (x, y, action = 'move', box) => ({ x, y, action, box });
const box = (x, y, w, h) => ({ x, y, w, h });
const place = (value, size) => ({ op: 'p', value, size });
const resize = size => ({ op: 'r', size });
const timer = { op: 'b' };
const size = measure(200, 100, 100, 200);
const next = measure(200, 100, 200, 50);
const unit = measure(1, 1, 1, 1);

function run(factory, draw, ops) {
    let writes = [];
    let motion = '-';
    let now = 0;
    let id = 0;
    const timers = new Map();
    const elements = new Map();
    const layer = factory(
        (_, name) => {
            const attr = { style: {}, hidden: false };
            const label = { 'browser-agent-box': 'B', 'browser-agent-cursor': 'C', 'browser-agent-pointer': 'L' }[name];
            const classes = new Set();
            const element = {
                setAttribute() {},
                append() {},
                animate(frames) {
                    if (label === 'C') motion = frames[0].transform;
                    return { cancel() {} };
                },
                classList: {
                    contains: key => classes.has(key),
                    add: key => classes.add(key),
                    remove: key => classes.delete(key),
                },
                style: new Proxy(attr.style, {
                    set(obj, key, value) {
                        if (label) writes.push(label + '.' + key);
                        obj[key] = value;
                        return true;
                    },
                }),
                get hidden() { return attr.hidden; },
                set hidden(value) { if (label) writes.push(label + '.hidden'); attr.hidden = value; },
            };
            elements.set(label, element);
            return element;
        },
        (callback, delay) => {
            timers.set(++id, { callback, deadline: now + delay });
            return id;
        },
        timerId => timers.delete(timerId),
    )(draw ? { box: true } : undefined);
    const c = elements.get('C'), b = elements.get('B');
    return ops.map(op => {
        writes = [];
        motion = '-';
        if (op.op === 'p') layer.place(op.value, op.size);
        if (op.op === 'r') layer.resize(op.size);
        if (op.op === 'b') {
            now += 1600;
            for (const [key, timer] of timers) {
                if (timer.deadline <= now) {
                    timers.delete(key);
                    timer.callback();
                }
            }
        }
        const { last, shownAt } = layer.inspect();
        return [
            c.style.transform ?? '-', b.style.transform ?? '-', b.style.width ?? '-', b.style.height ?? '-',
            Number(layer.el.hidden), Number(b.hidden), sample(last), point(shownAt), motion, writes.join(',') || '-',
        ].join('|');
    }).join(';');
}

const fixed = [
    ['first-resize', false, [resize(size), resize(null)]],
    ['first-place', false, [place(at(25.3, 31.1), size)]],
    ['two-axis-small-box', true, [place(at(-3, 150, 'type', box(-3, 5, 1, 1)), size), resize(next)]],
    ['two-axis-large-box', true, [place(at(20, 25, 'type', box(-15, -2.75, 60, 50)), size), resize(next)]],
    ['default-box-off', false, [place(at(10, 25, 'type', box(1, 2, 30, 40)), size), resize(next)]],
    ['type-without-box', true, [place(at(9, 5, 'type', box(0, 1, 2, 3)), size), place(at(28, 2, 'type'), size), resize(next)]],
    ['hidden-box-resize', true, [place(at(9, 5, 'type', box(0, 1, 2, 3)), size), timer, resize(next)]],
    ['click-hides-box', true, [place(at(9, 5, 'type', box(0, 1, 2, 3)), size), place(at(28, -2, 'click'), size), resize(next)]],
    ['motion-from-fraction', false, [place(at(2.9999999999999996, 1.125), size), place(at(31.25, 47.5, 'scroll'), next)]],
    ['cursor-edges', true, [place(at(-250, -10), size), place(at(450, 450), size), resize(next)]],
    ['negative-tie', true, [place(at(0.5, 0.49999999999999994, 'type', box(-1.5, -0.4, 2.5, 3.5)), unit)]],
    ['negative-zero', true, [place(at(-0, -0, 'type', box(-0, -0, 2, 2)), unit)]],
    ['null-size-keeps-last', true, [place(at(4, 8, 'type', box(2, 4, 8, 16)), size), place(at(23, 78, 'press'), null),
        resize(null), resize(next)]],
];
for (const key of Object.keys(size)) {
    const absent = { ...size, [key]: 0 };
    fixed.push([`zero-${key}`, true, [place(at(5.5, 90, 'type', box(0, 0, 2, 4)), size),
        place(at(123, 456), absent), resize(absent), resize(next)]]);
}

function input(draw, ops) {
    const args = ops.map(op => {
        if (op.op === 'b') return 'b';
        const dimensions = op.size ? Object.values(op.size).map(bits).join(' ') : '-';
        return op.op === 'r' ? `r ${dimensions}` : `p ${dimensions} ${sample(op.value)}`;
    });
    return [Number(draw), ...args].join('/');
}

const factory = load(cut);
const expected = new Map();
let fixedOps = 0, seededOps = 0;
function emit([label, draw, ops]) {
    const trace = run(factory, draw, ops);
    if (label !== 'seeded') {
        expected.set(label, trace);
        fixedOps += ops.length;
    } else {
        seededOps += ops.length;
    }
    process.stdout.write([label, input(draw, ops), trace].join('\t') + '\n');
}
for (const row of fixed) emit(row);
assert.match(expected.get('two-axis-small-box'), /^translate\(0px, 200px\)\|translate\(-1px, 10px\)\|2px\|2px/);
assert.match(expected.get('two-axis-small-box'), /;translate\(0px, 50px\)\|translate\(-3px, 3px\)\|2px\|2px/);

for (const [name, from, to] of [
    ['shared-axis-scale', 'sy: size.height / size.pageHeight', 'sy: size.width / size.pageWidth'],
    ['box-uses-cursor-clamp', 'translate(at.box.x * scale.sx, at.box.y * scale.sy)',
        'translate(Math.max(0, at.box.x * scale.sx), Math.max(0, at.box.y * scale.sy))'],
    ['missing-minimum-extent', 'Math.max(2, Math.round(at.box.w * scale.sx))', 'Math.round(at.box.w * scale.sx)'],
    ['resize-from-display-coordinates', 'last.x * scale.sx', 'shownAt!.x * scale.sx'],
]) {
    const mutant = load(replaceOnce(cut, from, to));
    const witness = fixed.find(([label, draw, ops]) => run(mutant, draw, ops) !== expected.get(label));
    assert.ok(witness, `${name} survived`);
    console.error(`Pinned JS mutant ${name}: killed by ${witness[0]}`);
}

let state = seed;
function random() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
}
const pick = values => values[random() % values.length];
const coordinate = () => pick([-0, 0.49999999999999994, (random() % 4096 - 2048) / 4,
    (random() % 1024) / 3, -0.5, 2.5]);
function dimensions() {
    const dimension = () => pick([0, 1, 100, 200, (random() % 16384 + 1) / 8, (random() % 4096 + 1) / 3]);
    return pick([null, size, next, measure(dimension(), dimension(), dimension(), dimension())]);
}
function event() {
    return at(coordinate(), coordinate(), pick(['move', 'click', 'type', 'type', 'scroll', 'press']),
        pick([undefined, box(coordinate(), coordinate(), coordinate(), coordinate())]));
}
for (let i = 0; i < 20_000; i++) {
    const draw = !!(random() & 1);
    emit(['seeded', draw, [
        place(event(), dimensions()), resize(dimensions()), place(event(), dimensions()),
        pick([timer, resize(dimensions()), place(event(), dimensions())]), resize(dimensions()),
    ]]);
}
console.error(`Pointer seed=0x${seed.toString(16)} fixed=${fixed.length} ops=${fixedOps} seeded=20000 ops=${seededOps}`);

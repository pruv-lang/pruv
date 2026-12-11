import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [blob, ...runners] = process.argv.slice(2);
const TOP = 'r.y >= 22 ? r.y - 22 : r.y + r.height + 2';
const REJECT = 'r.width < 4 || r.height < 4';
const HIDE = "host.style.display = 'none';";
const PUSH = 'queue.push({ area: r });';

function replace(source, from, to) {
    assert.equal(source.split(from).length, 2, from);
    return source.replace(from, to);
}

const source = readFileSync(blob, 'utf8');
const begin = source.indexOf('export const areaScript');
assert(begin >= 0);
const area = stripTypeScriptTypes(source.slice(begin).replace(/^export /, ''));
const build = text => new vm.Script(text + '\nareaScript()');
const top = new vm.Script(TOP);
const reject = new vm.Script(REJECT);
const scalarContext = vm.createContext({ r: {} });
const bits = new DataView(new ArrayBuffer(8));

function hex(x) {
    bits.setFloat64(0, x);
    return bits.getBigUint64(0).toString(16).padStart(16, '0');
}

function number(raw) {
    bits.setBigUint64(0, BigInt('0x' + raw));
    return bits.getFloat64(0);
}

function next(x) {
    return number((BigInt('0x' + hex(x)) + 1n).toString(16));
}

function previous(x) {
    return number((BigInt('0x' + hex(x)) - 1n).toString(16));
}

const pointed = replace(area, 'const queue = [];', 'const queue = window.trackQueue([]);');
const original = build(pointed);
const instrument = (op, x, y, call) => `window.observe('${op}', ${x}, ${y}, (${call}))`;
const observed = build(replace(replace(pointed, TOP, instrument('top', 'r.y', 'r.height', TOP)),
    REJECT, instrument('reject', 'r.width', 'r.height', REJECT)));
const native = build(replace(replace(pointed, TOP, "window.result('top', r.y, r.height)"),
    REJECT, "window.result('reject', r.width, r.height)"));

function trace(script, fixture, routes = {}) {
    const calls = [];
    const log = [];
    const nodes = [];
    const listeners = new Map();
    const names = ['host', 'box', 'label', 'hint'];
    const window = {
        innerWidth: fixture.viewport[0],
        innerHeight: fixture.viewport[1],
        addEventListener: (name, handler) => listeners.set(name, handler),
        removeEventListener: name => listeners.delete(name),
        trackQueue: queue => {
            queue.push = function (item) {
                log.push(['push', item, nodes[0].style.display]);
                return Array.prototype.push.call(this, item);
            };
            return queue;
        },
        observe(op, a, b, output) {
            calls.push({ op, a, b, output: op === 'top' ? hex(output) : String(output) });
            return output;
        },
        ...routes,
    };
    const document = {
        documentElement: { appendChild: el => log.push(['attach', el.name]) },
        createElement() {
            const name = names[nodes.length];
            const style = new Proxy({ display: '' }, {
                set(target, key, value) {
                    target[key] = value;
                    if (key === 'cssText') {
                        target.display = /(?:^|;)display:([^;]+)/.exec(value)?.[1] ?? '';
                    } else {
                        log.push([name, key, value]);
                    }
                    return true;
                },
            });
            const el = {
                name, style,
                setAttribute: (key, value) => log.push([name, key, value]),
                set textContent(value) { log.push([name, 'text', value]); },
                append: (...children) => log.push([name, 'append', ...children.map(child => child.name)]),
                remove: () => log.push([name, 'remove']),
                setPointerCapture(id) {
                    log.push([name, 'capture', id]);
                    if (fixture.captureFails) throw Error('synthetic capture failure');
                },
            };
            nodes.push(el);
            return el;
        },
    };
    const context = vm.createContext({ window, document, t: key => key });
    new vm.Script(script.runInContext(context)).runInContext(context);
    for (const [name, clientX, clientY, button = 0] of fixture.events) {
        log.push(['event', name]);
        const before = log.length;
        listeners.get(name)({
            clientX, clientY, button, pointerId: 17,
            preventDefault: () => log.push(['prevent']),
            stopPropagation: () => log.push(['stop']),
            stopImmediatePropagation: () => log.push(['stop-immediate']),
        });
        const drained = window.__lairPick.drain();
        if (name === 'pointermove') {
            assert.equal(drained.length, 0, fixture.name);
            assert(!log.slice(before).some(([action]) => action === 'push'), fixture.name);
        }
        log.push(['drain', drained], ['visibility', ...nodes.map(node => node.style.display)]);
    }
    window.__lairPick.stop();
    assert.equal(listeners.size, 0);
    // Normalize cross-realm records for strict comparison in the harness.
    return { calls, log: JSON.parse(JSON.stringify(log)) };
}

const down = (x, y) => ['pointerdown', x, y];
const move = (x, y) => ['pointermove', x, y];
const up = (x, y) => ['pointerup', x, y];
const fixture = (name, events, viewport = [120, 90], captureFails = false) =>
    ({ name, events, viewport, captureFails });
const fixed = [
    fixture('both-exact-four', [down(0, 0), move(20, 25), up(4, 4)]),
    fixture('release-uses-final-reverse-and-clamped', [down(95, 65), move(119, 87), up(-70, -4)]),
    fixture('clamp-to-far-edges', [down(3, 6), move(4, 7), up(500, 500)], [53, 61], true),
    fixture('non-primary', [['pointerdown', 3, 6, 2], move(4, 7), up(20, 20)]),
    ...[previous(4), 4, next(4)].flatMap((value, i) => [
        fixture('width-' + i, [down(0, 0), move(9, 9), up(value, 8), up(50, 50)]),
        fixture('height-' + i, [down(0, 0), move(9, 9), up(8, value), up(50, 50)]),
    ]),
    ...[previous(22), 22, next(22)].map((value, i) =>
        fixture('label-' + i, [down(0, value), move(8, value + 6), up(8, value + 6)])),
];
const scalar = [];
function sample(op, a, b) {
    scalarContext.r = { y: a, width: a, height: b };
    const value = (op === 'top' ? top : reject).runInContext(scalarContext);
    scalar.push({ op, a, b, output: op === 'top' ? hex(value) : String(value) });
}

for (const y of [previous(22), 22, next(22), 0, -0, Number.MAX_VALUE]) {
    for (const height of [0, 4, 2 ** 54, Number.MAX_VALUE]) sample('top', y, height);
}
for (const width of [0, previous(4), 4, next(4), 9]) {
    for (const height of [0, previous(4), 4, next(4), 9]) sample('reject', width, height);
}
let rng = 0x4071a115;
function roll(n) {
    rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
    return (rng / 2 ** 32) * n;
}
for (let i = 0; i < 20_000; i++) {
    sample('top', roll(44), roll(8192));
    sample('reject', roll(9), roll(9));
}
const fixtures = fixed.concat(Array.from({ length: 64 }, (_, i) => fixture('seed-' + i, [
    down(roll(140) - 10, roll(110) - 10),
    move(roll(220) - 50, roll(190) - 50),
    up(roll(220) - 50, roll(190) - 50),
    up(50, 50),
])));
const traces = fixtures.map(item => {
    const expected = trace(original, item).log;
    const { calls, log } = trace(observed, item);
    assert.deepEqual(log, expected, item.name);
    return { item, expected, calls };
});
assert.deepEqual(traces[0].expected.filter(([action]) => action === 'push'),
    [['push', { area: { x: 0, y: 0, width: 4, height: 4 } }, 'none']]);
assert.deepEqual(traces[1].expected.filter(([action]) => action === 'push'),
    [['push', { area: { x: 0, y: 0, width: 95, height: 65 } }, 'none']]);
for (const i of [4, 5]) {
    assert.equal(traces[i].expected.filter(([action]) => action === 'push').length, 0);
}

const mutants = [
    ['inclusive-four', replace(pointed, REJECT, 'r.width <= 4 || r.height <= 4')],
    ['and', replace(pointed, REJECT, 'r.width < 4 && r.height < 4')],
    ['strict-22', replace(pointed, TOP, 'r.y > 22 ? r.y - 22 : r.y + r.height + 2')],
    ['hide-after-push', replace(pointed, `${HIDE}\n      ${PUSH}`, `${PUSH}\n      ${HIDE}`)],
];
for (const [name, text] of mutants) {
    const script = build(text);
    const witness = traces.slice(0, fixed.length).find(({ item, expected }) =>
        JSON.stringify(trace(script, item).log) !== JSON.stringify(expected));
    assert(witness, 'surviving mutant: ' + name);
    console.log('KILLED', name, witness.item.name);
}

const all = scalar.concat(traces.flatMap(({ calls }) => calls));
const encode = ({ op, a, b }) => `${op} ${hex(a)} ${hex(b)}`;
const payload = all.map(encode).join('\n') + '\n';
for (const runner of runners) {
    const proc = spawnSync(runner, { input: payload, encoding: 'utf8', maxBuffer: 4 * 1024 ** 2 });
    if (proc.error) throw proc.error;
    assert.equal(proc.status, 0, proc.stderr);
    const output = proc.stdout.trimEnd().split('\n');
    assert.equal(output.length, all.length, runner);
    for (let i = 0; i < all.length; i++) {
        assert.equal(output[i], all[i].output, `${runner}: ${i} ${encode(all[i])}`);
    }
    let offset = scalar.length;
    for (const { item, expected, calls } of traces) {
        let index = 0;
        const { log } = trace(native, item, {
            result(op, a, b) {
                assert(index < calls.length, item.name);
                assert.equal(encode({ op, a, b }), encode(calls[index++]), item.name);
                const value = output[offset++];
                return op === 'top' ? number(value) : value === 'true';
            },
        });
        assert.equal(index, calls.length, item.name);
        assert.deepEqual(log, expected, `${runner}: ${item.name}`);
    }
    assert.equal(offset, output.length, runner);
    console.log(runner, 'agrees:', scalar.length, 'scalar results,', traces.length, 'complete traces');
}
console.log('SEED 0x4071a115', fixed.length, 'fixed traces,', fixtures.length - fixed.length, 'seeded traces');

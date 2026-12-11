import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { compileFunction } from 'node:vm';

const commit = '1f721b8cbb1aa173a92073f4153a8ff3426b502e';
const path = 'src/renderer/browser-bookmark-edit.ts';
const sha256 = '2f91c36242646dd3fcbcea3fe36bcc5018edc0492e8bbd50e5ea42de181358bb';
const [copy, seed = '47643086', count = '20000'] = process.argv.slice(2);
const blob = copy
    ? readFileSync(join(copy, path))
    : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'),
        'show', `${commit}:${path}`]);
assert.equal(createHash('sha256').update(blob).digest('hex'), sha256, `${commit}:${path}`);
const lines = blob.toString('utf8').split('\n').slice(82, 101);
assert.equal(lines[0].trim(), 'function place(anchor: HTMLElement | undefined): void {');
assert.equal(lines.at(-1).trim(), '}');
const place = compileFunction(`${lines.join('\n')
    .replace('anchor: HTMLElement | undefined): void', 'anchor)')
    .replace(' as const', '')}\nplace(anchor);`, ['el', 'anchor', 'Math']);

const keys = ['position', 'top', 'left', 'right', 'width'];
const initialStyle = { position: 'absolute', top: '90px', left: '22px', right: '2px', width: '77px' };

function bits(value) {
    const buffer = Buffer.alloc(8);
    buffer.writeDoubleBE(value);
    return buffer.toString('hex');
}

function observe(fixture) {
    const trace = [];
    const style = { ...initialStyle };
    let roundedWidth;
    const math = {
        min: Math.min,
        max: Math.max,
        round(value) {
            const rounded = Math.round(value);
            roundedWidth ??= rounded;
            return rounded;
        },
    };
    const el = {
        style: new Proxy(style, {
            set(target, name, value) {
                trace.push(`set:${name}=${value}`);
                // CSS rejects a negative width and retains the last accepted declaration.
                if (name !== 'width' || value === '' || Number.parseFloat(value) >= 0) {
                    target[name] = value;
                }
                return true;
            },
        }),
        get offsetWidth() { return measure('width'); },
        get offsetHeight() { return measure('height'); },
    };
    function measure(dimension) {
        assert(fixture, 'Reset touched layout');
        const raw = fixture.sizes[dimension];
        const size = fixture.followWidth ? Math.max(0, Number.parseFloat(style.width) + raw) : raw;
        trace.push(`get:offset${dimension[0].toUpperCase()}${dimension.slice(1)}=${size}`);
        return size;
    }
    const anchor = fixture && {
        getBoundingClientRect() {
            trace.push('get:rect');
            return fixture.rect;
        },
        get ownerDocument() {
            trace.push('get:ownerDocument');
            return {
                get defaultView() {
                    trace.push('get:defaultView');
                    if (!fixture.view) return null;
                    return {
                        get innerWidth() {
                            trace.push('get:innerWidth');
                            return fixture.view.width;
                        },
                        get innerHeight() {
                            trace.push('get:innerHeight');
                            return fixture.view.height;
                        },
                    };
                },
            };
        },
    };
    place(el, anchor, math);
    if (fixture) trace.push(`width-bits:${bits(roundedWidth)}`);
    trace.push(`style:${keys.map(key => style[key]).join(',')}`);
    return trace;
}

function anchorFixture({ left = 11.5, right = 45.25, top = 100, bottom = 120,
    view = [400, 200], width = 320, height = 68, followWidth = false } = {}) {
    return {
        rect: { left, right, top, bottom },
        view: view && { width: view[0], height: view[1] },
        sizes: { width, height },
        followWidth,
    };
}

function input(fixture) {
    if (!fixture) return 'reset';
    const { rect: { left, right, top, bottom }, view, sizes: { width, height }, followWidth } = fixture;
    const viewport = view ? ['view', view.width, view.height] : ['fallback'];
    return ['anchor', left, right, top, bottom, ...viewport,
        followWidth ? 'follow' : 'fixed', width, height]
        .map(value => Object.is(value, -0) ? '-0' : String(value)).join(' ');
}

const fixed = [
    ['reset', undefined],
    ['inclusive-fit', anchorFixture()],
    ['just-over-fit', anchorFixture({ height: 69 })],
    ['measured-not-requested', anchorFixture({ left: 380, width: 120 })],
    ['measured-exceeds-requested', anchorFixture({ left: 380, width: 390 })],
    ['oversized', anchorFixture({ left: -5.5, width: 600, height: 400 })],
    ['dynamic-offsets', anchorFixture({ view: [152.5, 200], width: -24, height: -68, followWidth: true })],
    ['fallback', anchorFixture({ left: 70, right: 100.5, top: 50, bottom: 80.25, view: null, width: 24, height: 10 })],
    ['fractional-fallback', anchorFixture({ left: 13.5, right: 45.5, top: 100, bottom: 120.5,
        view: null, width: 17, height: 2 })],
    ['negative-tie', anchorFixture({ view: [13.5, 20], width: 3, height: 4 })],
    ['negative-zero', anchorFixture({ view: [15.5, 20], width: 3, height: 4 })],
    ['zero-width', anchorFixture({ view: [16, 20], width: 3, height: 4 })],
    ['zero-viewport', anchorFixture({ view: [0, 0], width: 2, height: 0 })],
    ['below-positive-tie', anchorFixture({ view: [16.499999999999996, 200] })],
    ['positive-tie', anchorFixture({ view: [16.5, 200] })],
    ['below-negative-tie', anchorFixture({ view: [15.499999999999998, 200] })],
    ['above-negative-tie', anchorFixture({ view: [15.500000000000002, 200] })],
    ['horizontal-fractional-limit', anchorFixture({ left: 400, view: [151.5, 200], width: 100 })],
    ['top-half-tie', anchorFixture({ bottom: 72.5, height: 0 })],
    ['reject-then-measure-stale-css', anchorFixture({ view: [12.5, 130], width: 20, height: -52, followWidth: true })],
    ['max-dom-integer', anchorFixture({ width: 2147483647, height: 2147483647 })],
];

let state = Number(seed) >>> 0;
assert(Number.isInteger(Number(seed)) && Number(seed) !== 0 && state === Number(seed));
function next() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
}
const int = (lo, hi) => lo + (next() % (hi - lo + 1));
function randomFixture() {
    const variant = int(0, 12);
    if (variant === 0) return undefined;
    const left = int(-15000, 20000) / 8;
    const top = int(-2000, 13000) / 8;
    const right = left + int(0, 6000) / 8;
    const bottom = top + int(0, 4500) / 8;
    const height = int(0, 1500);
    const viewportWidth = variant <= 3 ? int(0, 160) / 8 : int(0, 18000) / 8;
    const viewportHeight = variant <= 5 ? Math.max(0, bottom + 12 + height + int(-1, 1) / 8)
        : int(0, 12000) / 8;
    const followWidth = variant >= 9;
    return anchorFixture({ left, right, top, bottom, followWidth,
        view: variant === 8 ? null : [viewportWidth, viewportHeight],
        width: followWidth ? int(-150, 130) : int(0, 1000),
        height: followWidth ? int(-150, 130) : height });
}

assert(Number.isSafeInteger(Number(count)) && Number(count) >= 0);
const generated = Array.from({ length: Number(count) }, (_, index) => [`seed-${index}`, randomFixture()]);
const cases = [...fixed, ...generated].map(([label, fixture]) => ({ label, input: input(fixture), expected: observe(fixture) }));
const witness = label => cases.find(row => row.label === label).expected;
assert.deepEqual(witness('reset'), ['set:position=', 'set:top=', 'set:left=', 'set:right=', 'set:width=', 'style:,,,,']);
assert(witness('inclusive-fit').includes('set:top=124px') && witness('inclusive-fit').includes('set:left=12px'));
assert(witness('just-over-fit').includes('set:top=27px'));
assert(witness('negative-tie').includes('set:width=-2px') && witness('negative-tie').at(-1).endsWith(',77px'));
assert(witness('negative-zero').includes('set:width=0px') && witness('negative-zero').includes('width-bits:8000000000000000'));
assert(witness('dynamic-offsets').includes('get:offsetWidth=113') && witness('dynamic-offsets').includes('get:offsetHeight=69'));
process.stdout.write(JSON.stringify(cases));

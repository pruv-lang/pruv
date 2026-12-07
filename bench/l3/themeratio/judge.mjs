import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [oracleFile, seed, randomCount] = process.argv.slice(2);
const source = stripTypeScriptTypes(readFileSync(oracleFile, 'utf8'));
const oracle = await import('data:text/javascript;base64,' + Buffer.from(source).toString('base64'));
const bits = new DataView(new ArrayBuffer(8));
const rows = [];
const token = value => {
    if (Number.isNaN(value)) return 'nan';
    bits.setFloat64(0, value);
    return bits.getBigUint64(0).toString(16).padStart(16, '0');
};
const rgba = ({ r, g, b, a }) => [r, g, b, a].map(token);
const ends = ({ lo, hi }) => [...rgba(lo), ...rgba(hi)];

function exceedsBudget(text) {
    if (!/^(?:\d+\.?\d*|\.\d+)$/.test(text)) return false;
    const [integer, fraction = ''] = text.split('.');
    return fraction.length > 22 || (integer + fraction).replace(/^0+/, '').length > 15;
}

function parse(kind, input) {
    const css = kind === 'css';
    const regex = css ? oracle.SRGB_COLOR : oracle.CANVAS_COLOR;
    const original = css ? oracle.resolveText(input) : oracle.resolveNormalized(input);
    let expected = original;
    let spec = false;
    if (/[^\S \t\n\v\f\r]/u.test(input)) {
        const ascii = new RegExp(regex.source.replaceAll('\\s', '[ \\t\\n\\v\\f\\r]'));
        const text = css ? input.replace(/^[ \t\n\v\f\r]+|[ \t\n\v\f\r]+$/g, '') : input;
        const match = ascii.exec(text);
        const scale = css ? 255 : 1;
        expected = match ? {
            r: Number(match[1]) * scale, g: Number(match[2]) * scale,
            b: Number(match[3]) * scale, a: Number(match[4] ?? 1),
        } : null;
        spec = true;
    }
    const captures = regex.exec(css ? input.trim() : input);
    if (expected && captures) {
        for (const [index, field] of ['r', 'g', 'b', 'a'].entries()) {
            if (captures[index + 1] && exceedsBudget(captures[index + 1])) {
                expected[field] = NaN;
                spec = true;
            }
        }
    }
    rows.push([kind, kind + ' x' + Buffer.from(input).toString('hex'),
        expected ? rgba(expected).join(' ') : '-', spec]);
}

for (const input of [
    '', ' \t\n\v\f\r', 'COLOR(srgb 1 0 0)', 'color(srgb0 0 0)', 'color(srgb 1 0 0)',
    '\tcolor(srgb\v.1\t2.\n0.125 / .5 )\r', 'color(srgb 1 1 1/.25)',
    'color(srgb 0 0 1 /)', 'color(srgb . 1.2.3 0 / ..)', 'color(srgb 0 0 0',
    'color(srgb 1 2/3 4)', 'color(srgb 1 2 3)/1', 'color(srgb +1 0 0)',
    'color(srgb 1e0 0 0)', 'color(srgb １ 0 0)', '\ufeffcolor(srgb 1 0 0)\u00a0',
    'color(srgb 1\u20032 3)', 'color(srgb 999999999999999 0 0)',
    'color(srgb 1000000000000000 0 0)', 'color(srgb .0000000000000000000001 0 0)',
    'color(srgb .00000000000000000000001 0 0)',
    ' '.repeat(1048557) + 'color(srgb 1 0 0)  ',
]) parse('css', input);

for (const input of [
    '', 'rgb(0, 0, 0)', 'rgb(0,1,0)', 'rgba(255,1,2)', 'rgb(255,1,2,.5)', 'rgba(1,2,3,1.)',
    'rgba(1,2,3,.)', 'rgba(1,2,3,1..2)', 'rgb(1,2,3,)', 'rgb(1,2)',
    'rgb(1,2,3', ' rgb(1,2,3)', 'rgb(1,2,3)\n', 'rgb(1.0,2,3)',
    'rgba(\v1,\t2 , \r3 )', 'rgb(\u00a01,2,3)', 'RGB(1,2,3)',
    'rgb(0000000000000000001,2,3)', 'rgb(9007199254740993,2,3)',
]) parse('canvas', input);

function surface(kind, base, image) {
    const { opacity, range, partial } = image;
    const layer = [token(opacity), partial ? '1' : '0', ...(range?.map(token) ?? ['-'])];
    const input = kind === 'over' ? ends(base) : rgba(base);
    const expected = { over: oracle.overImage, single: oracle.singleImageSurface,
        target: oracle.targetSurface }[kind](base, image);
    rows.push([kind, [kind, ...input, ...layer].join(' '), ends(expected).join(' ')]);
}

const gray = (v, a = 1) => ({ r: v, g: v, b: v, a });
const flat = lo => ({ lo, hi: lo });
for (const image of [
    { opacity: 0, partial: false },
    { opacity: 1, range: [21, 21], partial: false },
    { opacity: 1, range: [21, 21], partial: true },
    { opacity: 0.75, partial: true },
    { opacity: 0, range: [-0, -0], partial: true },
    { opacity: 1, range: [NaN, NaN], partial: true },
]) {
    surface('over', { lo: gray(-0, 0.5), hi: gray(90, 0) }, image);
    surface('single', gray(12, 0), image);
    surface('target', gray(200, 0.25), image);
}

const opaqueDefault = { opacity: 1, partial: false };
surface("over", flat(gray(0, 0)), opaqueDefault);
surface("single", gray(0, 0), opaqueDefault);
surface("target", gray(0, 0), opaqueDefault);

function contrast(kind, ink, surfaces) {
    const result = kind === 'ratio' ? oracle.worstRatio(ink, surfaces[0]) : oracle.worstOf(ink, surfaces);
    rows.push([kind, [kind, ...rgba(ink), ...surfaces.flatMap(ends)].join(' '), token(result)]);
}
contrast('ratio', gray(0), [flat(gray(255))]);
contrast('ratio', gray(255), [flat(gray(0))]);
contrast('ratio', gray(143), [{ lo: gray(0), hi: gray(255) }]);
contrast('ratio', gray(255, 0), [flat(gray(12))]);
contrast('ratio', gray(255), [flat(gray(0.03928 * 255))]);
contrast('ratio', gray(NaN), [flat(gray(0))]);
contrast('worst', gray(255), []);
contrast('worst', gray(255), [flat(gray(0)), flat(gray(100)), flat(gray(20))]);
contrast('worst', gray(255), [flat(gray(0)), flat(gray(NaN)), flat(gray(100))]);

function round(value) {
    rows.push(['round', 'round ' + token(value), token(oracle.round2(value))]);
}
for (const value of [
    0, -0, 1, -1, 0.005, -0.005, 0.015, -0.015, 0.004999999999999999,
    -0.005000000000000001, 1.005, 1.125, -1.125, 2.675, NaN, Infinity, -Infinity,
    Number.MAX_VALUE, Number.MIN_VALUE, -Number.MIN_VALUE, 45035996273704.96,
]) round(value);

let state = Number(seed) >>> 0;
function random() {
    state = (Math.imul(1664525, state) + 1013904223) >>> 0;
    return state / 4294967296;
}
const pick = n => Math.floor(random() * n);
const color = () => ({ r: random() * 255, g: random() * 255, b: random() * 255, a: random() });
function boundedSurface() {
    const lo = color();
    const hi = color();
    for (const field of ['r', 'g', 'b']) {
        if (lo[field] > hi[field]) [lo[field], hi[field]] = [hi[field], lo[field]];
    }
    return { lo, hi };
}
const decimal = () => Array.from({ length: 1 + pick(15) }, () => pick(10)).join('');
const channel = () => pick(2) ? decimal() : '.' + decimal();
for (let i = 0; i < Number(randomCount); i++) {
    const css = 'color(srgb ' + [channel(), channel(), channel()].join(pick(2) ? ' ' : '\t') +
        (pick(2) ? '/' + channel() : '') + ')';
    const canvas = (pick(2) ? 'rgba(' : 'rgb(') + [pick(256), pick(256), pick(256)].join(', ') +
        (pick(2) ? ', ' + channel() : '') + ')';
    parse('css', pick(4) ? css : css.slice(0, pick(css.length)));
    parse('canvas', pick(4) ? canvas : canvas.slice(0, pick(canvas.length)));
    const low = random() * 255;
    const image = { opacity: random(), partial: !!pick(2),
        range: pick(2) ? [low, low + random() * (255 - low)] : undefined };
    surface('over', boundedSurface(), image);
    surface('single', color(), image);
    surface('target', color(), image);
    contrast('ratio', color(), [pick(2) ? boundedSurface() : flat(color())]);
    contrast('worst', color(), Array.from({ length: 1 + pick(4) }, () => pick(2) ? boundedSurface() : flat(color())));
    round((random() - 0.5) * 50);
}

for (const row of rows) console.log(JSON.stringify(row));

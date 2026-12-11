import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const pin = 'f6ea7f964f9a016a39715027a4406d667bcb9eba';
const source = 'src/renderer/sidebar.ts';
const expectedHash = '4ac1bd3a7a686c3acbbc45258e35a61bfd884ed9d893bdc9a33305bccc12ddcc';
const [copy = '', seedText = '257006', countText = '20000'] = process.argv.slice(2);
const blob = copy ? readFileSync(join(copy, source)) : execFileSync(
    'git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'), 'show', pin + ':' + source]
);
assert.equal(createHash('sha256').update(blob).digest('hex'), expectedHash);
const lines = blob.toString('utf8').split('\n');
const declarations = lines.slice(71, 75).concat(lines.slice(87, 104)).join('\n')
    .replace('export const DEFAULT_SIDEBAR_WIDTH', 'const DEFAULT_SIDEBAR_WIDTH');

function compile(text) {
    return new Function('window', 'document', 'sidebarDocks',
        stripTypeScriptTypes(text) + '\nreturn [sidebarMaxWidth, clampSidebarWidth];');
}

function evaluate(factory, name, [viewport, width, docked, panel, present = true]) {
    const reads = [];
    const [max, clamp] = factory(
        { get innerWidth() { reads.push('viewport'); return viewport; } },
        { getElementById(id) {
            assert.equal(id, 'app');
            reads.push('app');
            if (!present) return null;
            return { classList: { contains(flag) {
                assert.equal(flag, 'panel-open');
                reads.push('panel');
                return panel;
            } } };
        } },
        () => { reads.push('docks'); return docked; }
    );
    const result = [max(), clamp(width)];
    if (name === 'oracle') {
        const expected = viewport <= 640 ? ['viewport'] :
            docked ? (present ? ['viewport', 'docks', 'app', 'panel'] : ['viewport', 'docks', 'app']) :
                ['viewport', 'docks'];
        assert.deepEqual(reads, [...expected, ...expected]);
    }
    return result;
}

const cases = [];
for (const viewport of [-0, 0, 200, 376, 377, 640, 641, 999, 1000, 1200, 1360, Number.MAX_VALUE])
    for (const docked of [false, true])
        for (const panel of [false, true])
            for (const width of [-Number.MAX_VALUE, -0.5, -0, 0, 219, 250.49, 250.5, 10000, Number.MAX_VALUE])
                cases.push([viewport, width, docked, panel]);
cases.push([1000, 500, true, false, false]);
const fixed = cases.length;
let state = Number(seedText) >>> 0;
function random() {
    state = (Math.imul(1664525, state) + 1013904223) >>> 0;
    return state;
}
for (let i = 0; i < Number(countText); i++) {
    const viewport = random() % (i % 2 === 0 ? 1800 : 100000);
    const width = (random() % 200000 - 25000) / 100;
    // Use high bits so successive LCG calls do not couple the two flags.
    cases.push([viewport, width, (random() >>> 31) === 1, (random() >>> 31) === 1]);
}
const oracle = compile(declarations);
const expected = cases.map(test => evaluate(oracle, 'oracle', test));
assert.deepEqual(evaluate(oracle, 'oracle', [1000, 500, true, true]), [320, 320]);
assert.deepEqual(evaluate(oracle, 'oracle', [1000, 500, false, true]), [500, 500]);
for (const [name, before, after] of [
    ['missing panel reservation', 'vw - 360 - panel', 'vw - 360'],
    ['exclusive narrow threshold', 'vw <= 640', 'vw < 640'],
    ['truncation', 'Math.round(width)', 'Math.trunc(width)'],
]) {
    assert.equal(declarations.split(before).length, 2);
    const mutant = compile(declarations.replace(before, after));
    const witness = cases.findIndex((test, i) =>
        evaluate(mutant, name, test).some((value, j) => !Object.is(value, expected[i][j])));
    assert.ok(witness >= 0, name);
    console.error(`mutant killed: ${name} at row ${witness} ${JSON.stringify(cases[witness])}`);
}
const bits = Buffer.alloc(8);
function hex(value) {
    bits.writeDoubleBE(value);
    return bits.toString('hex');
}
function number(value) {
    return Object.is(value, -0) ? '-0' : String(value);
}
console.error(`pin: ${pin} ${source} ${expectedHash}; ${copy ? 'copy' : 'Git'}; seed ${seedText}; ${fixed} fixed + ${countText} seeded`);
for (const [i, [viewport, width, docked, panel]] of cases.entries()) {
    console.log(`${number(viewport)} ${number(width)} ${+docked} ${+panel}\t${expected[i].map(hex).join(' ')}`);
}

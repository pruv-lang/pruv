import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { runInNewContext } from "node:vm";

const require = createRequire(import.meta.url);
const ts = require(process.env.GROK_TS_TRANSPILER || "typescript");
const source = readFileSync(process.argv[2], "utf8");
const load = (declaration) =>
    runInNewContext(ts.transpileModule(declaration, {}).outputText + "\nvisibleColumns");

const fixed = [
    ["empty", 0, 0, []],
    ["all-visible", 0, 20, [[0, 5], [5, 14], [14, 20]]],
    ["right-margin", 0, 10, [[0, 12]]],
    ["left-margin", 0, 10, [[-2, 4]]],
    ["clipped-right", 0, 10, [[0, 13]]],
    ["clipped-left", 0, 10, [[-3, 4]]],
    ["right-inside", 0.125, 10, [[0, 12]]],
    ["right-outside", -0.125, 10, [[0, 12]]],
    ["left-inside", -0.125, 10, [[-2, 4]]],
    ["left-outside", 0.125, 10, [[-2, 4]]],
    ["rtl-zero-width", -9.25, 0, [[-9, -9], [-7, -7], [-10, -10]]],
    ["non-monotonic", 10, 10, [[16, 17], [7, 12], [9, 14], [19, 23], [8, 22]]],
    ["css-int-extremes", -2147483648, 2147483647, [[-2147483648, -1], [0, 1], [2147483647, 2147483647]]],
    ["wide-right-offset", 2147483647.5, 2147483647, [[2147483647, 4294967294]]],
];
const seed = 0x41474d01;
let state = seed;
function next() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
}

function call(oracle, [label, scroll, width, columns]) {
    const edges = { lefts: columns.map(([left]) => left), rights: columns.map(([, right]) => right) };
    const result = oracle(edges, scroll, width);
    return { label, scroll, width, columns, result };
}

const oracle = load(source);
for (const [name, old, replacement] of [
    ["right-exclusive", " <= ", " < "],
    ["left-exclusive", " >= ", " > "],
    ["right-margin-removed", " + 2", " + 0"],
    ["left-margin-removed", " - 2", " - 0"],
]) {
    assert.equal(source.split(old).length, 2, name);
    const mutant = load(source.replace(old, replacement));
    const killed = fixed.find(test => call(oracle, test).result !== call(mutant, test).result);
    assert.ok(killed, `surviving mutant ${name}`);
    console.error(`mutant ${name}: killed by ${killed[0]}`);
}

const seeded = Array.from({ length: 20000 }, () => {
    const scroll = (Number(next() % 1024) - 512) / 8;
    const width = next() % 96;
    const columns = Array.from({ length: next() % 49 }, () => {
        const left = Number(next() % 192) - 96;
        return [left, left + next() % 30];
    });
    return ["seeded", scroll, width, columns];
});

for (const test of [...fixed, ...seeded]) {
    const { label, scroll, width, columns, result } = call(oracle, test);
    assert.ok(Number.isInteger(result) && result >= 0 && result <= columns.length, label);
    const singletonSum = columns.reduce((sum, [left, right]) => {
        const single = oracle({ lefts: [left], rights: [right] }, scroll, width);
        assert.equal(single, Number(right <= scroll + width + 2 && left >= scroll - 2), label);
        return sum + single;
    }, 0);
    assert.equal(result, singletonSum, label);
    console.log(`${label}\t${[scroll, width, columns.length, ...columns.flat()].join(" ")}\t${result}`);
}
console.error(`seed=0x${seed.toString(16)} fixed=${fixed.length} seeded=${seeded.length}`);

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { runInNewContext } from "node:vm";

const require = createRequire(import.meta.url);
const ts = require(process.env.GROK_TS_TRANSPILER || "typescript");
const source = readFileSync(process.argv[2], "utf8");
function load(declaration) {
    const js = ts.transpileModule(declaration, {}).outputText;
    return runInNewContext(`(roomElement, getComputedStyle) => { ${js}\nreturn contentEnd; }`);
}

function fakeDom(test) {
    const events = [];
    const read = (name, value) => {
        events.push(name);
        return value;
    };
    let next = null;
    for (let at = test.heights.length - 1; at >= 0; at--) {
        const sibling = next;
        next = {
            get nextElementSibling() { return read(`next:${at}`, sibling); },
            getBoundingClientRect() {
                return { height: read(`height:${at}`, test.heights[at]) };
            },
        };
    }
    const first = next;
    const element = {
        get nextElementSibling() { return read("next:room", first); },
        getBoundingClientRect() { return { top: read("elementTop", test.elementTop) }; },
    };
    const pane = { get sentRoom() { return read("sentRoom", test.sentRoom); } };
    const scroller = {
        get scrollHeight() { return read("scrollHeight", test.scrollHeight); },
        get scrollTop() { return read("scrollTop", test.scrollTop); },
        getBoundingClientRect() { return { top: read("scrollerTop", test.scrollerTop) }; },
    };
    return {
        pane, scroller, events,
        roomElement: target => {
            assert.equal(target, pane);
            return read("roomElement", test.measured ? element : null);
        },
        getComputedStyle: target => {
            assert.equal(target, scroller);
            return {
                get paddingBottom() { return read("paddingBottom", test.cssPadding); },
            };
        },
    };
}

function decode({ pane, scroller, roomElement, getComputedStyle }) {
    const element = roomElement(pane);
    if (element === null) return ["fallback", scroller.scrollHeight, pane.sentRoom];
    const scrollTop = scroller.scrollTop;
    const elementTop = element.getBoundingClientRect().top;
    const scrollerTop = scroller.getBoundingClientRect().top;
    const heights = [];
    for (let next = element.nextElementSibling; next; next = next.nextElementSibling) {
        heights.push(next.getBoundingClientRect().height);
    }
    const padding = parseFloat(getComputedStyle(scroller).paddingBottom) || 0;
    return ["measured", scrollTop, elementTop, scrollerTop, padding, heights.length, ...heights];
}

function run(instantiate, test) {
    const dom = fakeDom(test);
    const result = instantiate(dom.roomElement, dom.getComputedStyle)(dom.pane, dom.scroller);
    return [result, dom.events];
}

const fallback = (label, scrollHeight, sentRoom) =>
    ({ label, measured: false, scrollHeight, sentRoom, heights: [123] });
const measured = (label, scrollTop, elementTop, scrollerTop, heights, cssPadding) =>
    ({ label, measured: true, scrollTop, elementTop, scrollerTop, heights, cssPadding });
const large = 2 ** 53;
const fixed = [
    fallback("fallback-positive", 250, 19.25),
    fallback("fallback-negative", 7, 12.75),
    fallback("fallback-equal", 5, 5),
    fallback("fallback-negative-zero", -0, 0),
    measured("empty-zero-padding", 4.25, 3.5, 2.75, [], "0px"),
    measured("empty-invalid-padding", -5, 3, 2, [], "auto"),
    measured("one-sibling", 4.25, 1.5, 3, [0.125], "1.25px"),
    measured("many-siblings", -6.5, 3.5, 2, Array.from({ length: 64 }, (_, at) => at / 8), "  .75px"),
    measured("invalid-negative-zero-padding", -0, -0, 0, [], "-0px"),
    measured("late-padding", large, 0, 0, [1], "2px"),
    measured("left-associated-coordinate", large, 1, large, [], " "),
    measured("ordered-siblings", large, 0, 0, [1, 1, 2], "0px"),
];
const seed = 0x41474e01;
let state = seed;
function next() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
}
const number = () => ((next() % 4097) - 2048) / 16;
const seeded = Array.from({ length: 20000 }, (_, at) => {
    if (at % 4 === 0) return fallback("seeded", next() % 8192, (next() % 131072) / 16);
    const heights = Array.from({ length: next() % 33 }, () => (next() % 2048) / 16);
    const padding = ["auto", "", "0px", ` ${number()}px`, `${number()}e-1px`][next() % 5];
    const scroll = at % 31 === 0 ? large : number();
    return measured("seeded", scroll, number(), number(), heights, padding);
});

const oracle = load(source);
for (const [name, old, replacement] of [
    ["omit-last-sibling", "end += next.getBoundingClientRect().height;",
        "if (next.nextElementSibling) end += next.getBoundingClientRect().height;"],
    ["wrong-sign", "- scroller.getBoundingClientRect().top", "+ scroller.getBoundingClientRect().top"],
    ["early-padding",
        /  for \(let next = ([^\n]+)\n  return end \+ \(parseFloat\(getComputedStyle\(scroller\).paddingBottom\) \|\| 0\);/,
        "  end += parseFloat(getComputedStyle(scroller).paddingBottom) || 0;\n  for (let next = $1\n  return end;"],
]) {
    const changed = source.replace(old, replacement);
    assert.notEqual(changed, source, name);
    const mutant = load(changed);
    const killed = fixed.find(test => !Object.is(run(oracle, test)[0], run(mutant, test)[0]));
    assert.ok(killed, `surviving mutant ${name}`);
    console.error(`mutant ${name}: killed by ${killed.label}`);
}

const binary64 = new DataView(new ArrayBuffer(8));
let fallbackCount = 0;
let measuredCount = 0;
for (const test of [...fixed, ...seeded]) {
    const [result, reads] = run(oracle, test);
    const dom = fakeDom(test);
    const payload = decode(dom);
    const expectedReads = test.measured
        ? ["roomElement", "scrollTop", "elementTop", "scrollerTop", "next:room",
            ...test.heights.flatMap((_, at) => [`height:${at}`, `next:${at}`]), "paddingBottom"]
        : ["roomElement", "scrollHeight", "sentRoom"];
    assert.deepEqual(reads, expectedReads, test.label);
    assert.deepEqual(dom.events, expectedReads, test.label);
    if (test.measured) {
        measuredCount++;
        if (payload[5] === 0 && payload[4] === 0) {
            const initial = (test.scrollTop + test.elementTop) - test.scrollerTop;
            assert.ok(result === initial, test.label);
        }
    } else {
        fallbackCount++;
    }
    binary64.setFloat64(0, result);
    const bits = binary64.getBigUint64(0).toString(16).padStart(16, "0");
    const wire = payload.map(x => Object.is(x, -0) ? "-0" : String(x)).join(" ");
    console.log(`${test.label}\t${wire}\t${bits}`);
}
console.error(`seed=0x${seed.toString(16)} fixed=${fixed.length} seeded=${seeded.length} fallback=${fallbackCount} measured=${measuredCount}; ordered reads agree`);

import { readFileSync } from "node:fs";

const original = readFileSync(process.argv[2], "utf8");
const mode = process.argv[3] ?? "original";
const edits = {
  strict: ["> 1 &&", ">= 1 &&"],
  axis: ["> 1 &&", "> 1 ||"],
  eager: [
    "if (rect.width < 1 || rect.height < 1) return null;\n  const style = (element.ownerDocument.defaultView ?? window).getComputedStyle(element);",
    "const style = (element.ownerDocument.defaultView ?? window).getComputedStyle(element);\n  if (rect.width < 1 || rect.height < 1) return null;",
  ],
};
let code = original;
if (mode !== "original") {
  const [before, after] = edits[mode];
  if (code.split(before).length !== 2) throw new Error(`unexpected mutant match: ${mode}`);
  code = code.replace(before, after);
}

// Remove only type syntax from the three pinned declarations.
const covered = new Function("window", code
  .replace("element: Element): DOMRect | null", "element)")
  .replace("export function covered(doc: Document, stage: DOMRect): boolean", "function covered(doc, stage)")
  + "\nreturn covered;");

function rect([left, top, right, bottom, width, height]) {
  return { left, top, right, bottom, width, height };
}

function judge(stage, rows) {
  const trace = [];
  function view(lane) {
    return {
      getComputedStyle({ index, row }) {
        trace.push(`${lane}:${index}`);
        return {
          get display() { trace.push(`display:${index}`); return row[6]; },
          get visibility() { trace.push(`visibility:${index}`); return row[7]; },
          get opacity() { trace.push(`opacity:${index}`); return row[8]; },
        };
      },
    };
  }
  const owner = view("owner");
  const elements = rows.map((row, index) => ({
    index, row,
    getBoundingClientRect() {
      trace.push(`rect:${index}`);
      return rect(row);
    },
    get ownerDocument() {
      trace.push(`owner-document:${index}`);
      return {
        get defaultView() {
          trace.push(`default-view:${index}`);
          return row[9] ? null : owner;
        },
      };
    },
  }));
  const document = {
    querySelectorAll(selector) { trace.push(`query:${selector}`); return elements; },
  };
  const hit = covered(view("fallback"))(document, rect(stage));
  return `${hit}\t${trace.join("|")}`;
}

function box(left, top, right, bottom) {
  return [left, top, right, bottom, right - left, bottom - top];
}
function candidate(bounds, display = "block", visibility = "visible", opacity = "1", detached = 0) {
  return [...bounds, display, visibility, opacity, detached];
}
const origin = box(0, 0, 4, 4);
const hit = candidate(box(0, 0, 2, 2));
const miss = candidate(box(-4, -4, -2, -2));
const ulpAboveOne = 1 + Number.EPSILON;
const fixed = [
  ["empty", origin, []],
  ["width-below-one", origin, [candidate(box(0, 0, 0.5, 2))]],
  ["height-below-one", origin, [candidate(box(0, 0, 2, 0.5))]],
  ["width-one", origin, [candidate(box(0, 0, 1, 2))]],
  ["height-one", origin, [candidate(box(0, 0, 2, 1))]],
  ["display-none", origin, [candidate(hit.slice(0, 6), "none")]],
  ["visibility-hidden", origin, [candidate(hit.slice(0, 6), "block", "hidden")]],
  ["zero-opacity", origin, [candidate(hit.slice(0, 6), "block", "visible", "-0")]],
  ["collapse-nonzero", origin, [candidate(hit.slice(0, 6), "block", "collapse", "0.25")]],
  ["fallback", origin, [candidate(hit.slice(0, 6), "block", "visible", "1", 1)]],
  ["negative-origins", box(-5, -5, -1, -1), [miss]],
  ["overlap-one", origin, [candidate(box(-1, 0, 1, 2))]],
  ["overlap-ulp", origin, [candidate(box(-1, 0, ulpAboveOne, 2))]],
  ["first-hit", origin, [hit, miss]],
  ["last-hit", origin, [miss, hit]],
  ["no-hit", origin, [miss, miss]],
];

let state = 0xa67c0e11;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
function seeded() {
  const count = next() % 17;
  const position = next() % (count + 1);
  const x = next() % 41 - 20;
  const y = next() % 41 - 20;
  const stage = box(x, y, x + 10, y + 10);
  const overlaps = box(x + 1, y + 1, x + 3, y + 3);
  const rows = Array.from({ length: count }, (_, index) => {
    const detached = next() % 2;
    if (index === position) return candidate(overlaps, "block", "collapse", "0.25", detached);
    switch (next() % 6) {
      case 0: return candidate(overlaps, "none", "visible", "1", detached);
      case 1: return candidate(overlaps, "block", "hidden", "1", detached);
      case 2: return candidate(overlaps, "block", "visible", "0.0", detached);
      case 3: return candidate(box(x, y, x + 0.5, y + 2), "block", "visible", "1", detached);
      case 4: return candidate(box(x, y, x + 2, y + 1), "block", "visible", "1", detached);
      default: return candidate(box(x - 4, y - 4, x - 2, y - 2), "block", "visible", "1", detached);
    }
  });
  return ["seeded", stage, rows];
}

const cases = mode === "original"
  ? fixed.concat(Array.from({ length: 20000 }, seeded))
  : fixed;
const output = cases.map(([label, stage, rows]) => {
  const input = [...stage, rows.length, ...rows.flat()].join(" ");
  return `${label}\t${input}\t${judge(stage, rows)}`;
});
process.stdout.write(output.join("\n") + "\n");

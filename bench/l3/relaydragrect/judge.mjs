import { readFileSync } from "node:fs";

const source = readFileSync(process.argv[2], "utf8");
const signature = "(start: { x: number; y: number }, end: { x: number; y: number }): RemoteBrowserRect";
if (!source.includes(signature)) throw new Error("Missing pinned dragRect declaration");
const dragRect = new Function(source.replace(signature, "(start, end)") + "\nreturn dragRect;")();

const view = new DataView(new ArrayBuffer(8));
function number(bits) {
  view.setBigUint64(0, bits);
  return view.getFloat64(0);
}
function bits(value) {
  if (Object.is(value, -0)) return "8000000000000000";
  if (Object.is(value, 0)) return "0000000000000000";
  view.setFloat64(0, value);
  return view.getBigUint64(0).toString(16).padStart(16, "0");
}
const nearOne = number(0x3fefffffffffffffn);
const nearHalf = number(0x3fe0000000000001n);
const tiny = Number.MIN_VALUE;
const fixed = [
  ["positive-zero", [0, 0, 0, 0]],
  ["signed-zero-start", [-0, 0, 0, -0]],
  ["signed-zero-end", [0, -0, -0, 0]],
  ["both-negative-zero", [-0, -0, -0, -0]],
  ["negative-zero-and-positive", [0.25, -0, -0, 0.5]],
  ["identical-interior", [0.25, 0.75, 0.25, 0.75]],
  ["opposite-corners", [0, 0, 1, 1]],
  ["reverse-both", [1, 1, 0, 0]],
  ["reverse-x", [1, 0.25, 0, 0.75]],
  ["reverse-y", [0.25, 1, 0.75, 0]],
  ["horizontal", [0.75, 0.5, 0.25, 0.5]],
  ["vertical", [0.5, 0.25, 0.5, 0.75]],
  ["near-zero", [tiny, -0, 0, tiny]],
  ["adjacent", [nearOne, nearHalf, 1, 0.5]],
  ["axis-swap", [0.75, 0.875, 0.25, 0.75]],
];
let state = 0x5f16a8cd;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
function coordinate() {
  switch (next() % 8) {
    case 0: return -0;
    case 1: return 0;
    case 2: return 1;
    case 3: return (next() % 65537) / 65536;
    default: {
      const exponent = BigInt(next() % 1023);
      const mantissa = (BigInt(next() & 0xfffff) << 32n) | BigInt(next());
      return number((exponent << 52n) | mantissa);
    }
  }
}

const cases = fixed.concat(Array.from({ length: 20000 },
  () => ["seeded", Array.from({ length: 4 }, coordinate)]));
process.stdout.write(cases.map(([label, input]) => {
  const [sx, sy, ex, ey] = input;
  const { x, y, width, height } = dragRect({x: sx, y: sy}, {x: ex, y: ey});
  return [label, input.map(bits).join(" "), [x, y, width, height].map(bits).join(" ")].join("\t");
}).join("\n") + "\n");

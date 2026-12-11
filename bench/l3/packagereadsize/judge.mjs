import { readFileSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { join } from "node:path";

const [packagePath, catalogPath, output] = process.argv.slice(2);
const source = readFileSync(packagePath, "utf8");
const catalog = readFileSync(catalogPath, "utf8");
const expression = catalog.match(/\bchunkBytes: (MiB)\b/)[1];
const units = catalog.match(/^const MiB = (.*);$/m)[1];
const chunkBytes = Function("MiB", "return " + expression)(Function("return " + units)());
const packageConfig = { chunkBytes };
const range = source.match(/^async function readRange\(.*?^}/ms)[0];
// Model the TS parameter property used by the pinned error constructor.
class PackageError extends Error {
  constructor(code) { super(code); this.code = code; }
}
const readRange = Function("THEME_PACKAGE", "Buffer", "PackageError",
  stripTypeScriptTypes(range) + "\nreturn readRange")(packageConfig, Buffer, PackageError);
// Judge scalar cases with the original call argument, without making a file that large.
const countArg = range.match(/file\.read\(out, done, (.*), offset \+ done\)/)[1];
const count = Function("THEME_PACKAGE", "length", "done", "return " + countArg);

const scalar = [
  [0, 0], [1, 0], [1, 1], [chunkBytes - 1, 0], [chunkBytes, 0],
  [chunkBytes + 1, 0], [chunkBytes + 1, 1], [chunkBytes + 1, 2],
  [3 * chunkBytes, chunkBytes], [Number.MAX_SAFE_INTEGER, 0],
  [Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER - 1],
  [Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER],
];
const seed = 28301;
let state = seed;
function random() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return state;
}
for (let i = 0; i < 20_000; i++) {
  const length = random() * 2 ** 21 + (random() >>> 11);
  const remaining = Math.min(length, random() % (2 * chunkBytes + 1));
  scalar.push([length, length - remaining]);
}

const scripted = [
  [0, 0, []],
  [47, 0, []],
  [0, 1, [1]],
  [47, chunkBytes - 1, [40, 1, chunkBytes]],
  [5, chunkBytes, [chunkBytes, 1]],
  [17, chunkBytes + 1, [30, 1, 37, chunkBytes]],
  [83, 2 * chunkBytes + 7, [chunkBytes - 2, 600, chunkBytes - 600, 1, 31]],
  [84, 20, [5, 0, 3]],
  [85, 1, [0, 1]],
];

const inputs = scalar.map(([length, done]) => `size ${length} ${done}`);
const expected = scalar.map(([length, done]) => String(count(packageConfig, length, done)));
for (const [origin, length, reads] of scripted) {
  inputs.push(["read", origin, length, ...reads].join(" "));
  let step = 0;
  const trace = [];
  const reader = {
    async read(buffer, dest, requested, absolute) {
      if (step === reads.length) throw new Error("unexpected additional read");
      const actual = Math.min(requested, reads[step++]);
      trace.push([dest, absolute, requested, actual].join(","));
      for (let i = 0; i < actual; i++) buffer[dest + i] = (absolute + i) % 251;
      return { bytesRead: actual };
    },
  };
  let result;
  try {
    result = (await readRange(reader, origin, length)).toString("hex");
  } catch (error) {
    if (error.code !== "bad-zip") throw error;
    result = error.code;
  }
  expected.push(trace.join(";") + "|" + result);
}
writeFileSync(join(output, "input.txt"), inputs.join("\n") + "\n");
writeFileSync(join(output, "expected.txt"), expected.join("\n") + "\n");
console.log(`Oracle: seed ${seed}; ${scalar.length} scalar cases and ${scripted.length} scripted full traces`);

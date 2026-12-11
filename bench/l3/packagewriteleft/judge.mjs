import assert from "node:assert/strict";
import { isDeepStrictEqual } from "node:util";
import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { dirname, join } from "node:path";

const [sourcePath, output, ...runners] = process.argv.slice(2);
const source = readFileSync(sourcePath, "utf8");
const declaration = source.match(/^export async function copyPackageFile\(.*?^}/ms)[0]
  .replace(/^export /, "");
const chunkExpression = source.match(/^const COPY_CHUNK = (.*);$/m)[1];
const chunk = Function("return " + chunkExpression)();
const writeCall = declaration.match(/out\.write\(chunk, written, ([^)]+)\)/)[0];
const expression = writeCall.slice("out.write(chunk, written, ".length, -1);
const jsCount = Function("bytesRead", "written", "return " + expression);
const body = stripTypeScriptTypes(declaration);
const port = body.replace(expression, "count(bytesRead, written)");
assert.notEqual(port, body);

const fixtures = [
  { label: "empty", size: 0 },
  { label: "one", size: 1 },
  { label: "chunk-minus-one", size: chunk - 1 },
  { label: "chunk", size: chunk },
  { label: "chunk-plus-one", size: chunk + 1 },
  { label: "short-reads-and-writes", size: 17, reads: [9, 8], writes: [2, 1, 6, 3, 5] },
  { label: "zero-then-success", size: 7, writes: [2, 0, 5] },
  { label: "zero-then-rejection", size: 7, writes: [2, 0, "write-rejected"] },
  { label: "read-rejection", size: 7, reads: [4, "read-rejected"] },
  { label: "write-rejection", size: 7, writes: [3, "write-rejected"] },
];

async function trace(code, fixture, count) {
  const { size, reads = [], writes = [] } = fixture;
  const events = [];
  const pieces = [];
  let readIndex = 0;
  let writeIndex = 0;
  let closes = 0;
  let loopBudget = 32;
  const reader = {
    async read(buffer, offset, length, position) {
      assert.ok(loopBudget-- > 0, "read did not advance");
      const scripted = reads[readIndex++];
      const actual = typeof scripted === "string" ? scripted
        : Math.min(length, Math.max(0, size - position), scripted ?? length);
      events.push(["read", position, offset, length, actual]);
      if (typeof actual === "string") throw new Error(actual);
      for (let i = 0; i < actual; i++) buffer[offset + i] = (position + i) % 251;
      return { bytesRead: actual };
    },
  };
  const writer = {
    async write(buffer, offset, length) {
      assert.ok(loopBudget-- > 0, "write did not advance");
      const scripted = writes[writeIndex++];
      const actual = typeof scripted === "string" ? scripted : Math.min(length, scripted ?? length);
      events.push(["write", offset, length, actual]);
      if (typeof actual === "string") throw new Error(actual);
      pieces.push(Buffer.from(buffer.subarray(offset, offset + actual)));
      return { bytesWritten: actual };
    },
    async close() {
      closes++;
      events.push(["close"]);
    },
  };
  const environment = {
    COPY_CHUNK: chunk,
    Buffer: { allocUnsafe: size => Buffer.alloc(size) },
    dirname,
    checkDirectories: async (path, create) => {
      events.push(["check", path, create]);
      return [path];
    },
    recheckDirectories: async paths => events.push(["recheck", ...paths]),
    open: async (...args) => {
      events.push(["open", ...args]);
      return writer;
    },
    count,
  };
  const copy = Function(...Object.keys(environment), code + "\nreturn copyPackageFile")(
    ...Object.values(environment),
  );
  let error = null;
  try {
    await copy(reader, "test/destination");
  } catch (failure) {
    if (failure instanceof assert.AssertionError) throw failure;
    error = failure.message;
  }
  return { events, error, closes, bytes: Buffer.concat(pieces) };
}

const seed = 0x414b5101;
let state = seed;
function random() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return state;
}
const pairs = [[1, 0], [chunk - 1, 0], [chunk, 0], [chunk, chunk - 1]];
for (let i = 0; i < 20_000; i++) {
  const read = 1 + (random() >>> 12);
  pairs.push([read, random() % read]);
}

const originals = [];
for (const fixture of fixtures) {
  const original = await trace(body, fixture);
  assert.equal(original.closes, 1);
  const lengths = { "zero-then-rejection": 2, "read-rejection": 4, "write-rejection": 3 };
  assert.equal(original.bytes.length, lengths[fixture.label] ?? fixture.size);
  for (const [index, byte] of original.bytes.entries()) assert.equal(byte, index % 251);
  if (fixture.label.startsWith("zero-then-")) {
    const writes = original.events.filter(([kind]) => kind === "write");
    assert.deepEqual(writes[1].slice(1, 3), writes[2].slice(1, 3));
    assert.equal(writes[1][3], 0);
  }
  let read = 0;
  for (const event of original.events) {
    if (event[0] === "read") read = event[4];
    if (event[0] === "write") pairs.push([read, event[1]]);
  }
  originals.push(original);
}

const mutants = [
  ["capacity-tail", body.replace(expression, "COPY_CHUNK - written")],
  ["requested-advance", body.replace(writeCall, writeCall + ".then(() => ({ bytesWritten: bytesRead - written }))")],
  ["carry-written", body.replace("for (let position", "let written = 0;\n    for (let position")
    .replace("for (let written = 0;", "for (;")],
];
for (const [name, mutant] of mutants) {
  assert.notEqual(mutant, body);
  let witness;
  for (const [index, fixture] of fixtures.entries()) {
    const actual = await trace(mutant, fixture);
    if (!isDeepStrictEqual(actual, originals[index])) {
      witness = fixture.label;
      break;
    }
  }
  assert.ok(witness, `mutant survived: ${name}`);
  console.log(`MUTANT ${name}: ${witness}`);
}

const input = pairs.map(pair => pair.join(" ")).join("\n") + "\n";
const expected = pairs.map(pair => jsCount(...pair));
const preparedCount = 20_004;
writeFileSync(join(output, "smoke.txt"), input.split("\n").slice(0, preparedCount).join("\n") + "\n");
writeFileSync(join(output, "sum.txt"), String(expected.slice(0, preparedCount).reduce((a, b) => a + b, 0)));
console.log(`ORACLE seed ${seed}; ${preparedCount} scalar cases, ${pairs.length - preparedCount} caller queries; ${fixtures.map(f => f.label).join(", ")}`);

for (const runner of runners) {
  const result = spawnSync(runner, { input, encoding: "utf8", timeout: 20_000 });
  assert.equal(result.status, 0, result.error ?? result.stderr);
  const actual = result.stdout.trim().split("\n").map(Number);
  assert.deepEqual(actual, expected);
  const counts = new Map(pairs.map((pair, i) => [pair.join(" "), actual[i]]));
  for (const [index, fixture] of fixtures.entries()) {
    const replay = await trace(port, fixture, (...pair) => {
      const value = counts.get(pair.join(" "));
      assert.notEqual(value, undefined, `unjudged write call ${pair}`);
      return value;
    });
    assert.deepEqual(replay, originals[index], fixture.label);
  }
  console.log(`PASS ${runner}: ${pairs.length} scalar results and ${fixtures.length} complete host traces`);
}

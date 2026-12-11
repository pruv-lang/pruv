import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { join } from "node:path";
import { isDeepStrictEqual } from "node:util";

const [bridgePath, typesPath, output, ...runners] = process.argv.slice(2);
const bridge = readFileSync(bridgePath, "utf8");
const types = readFileSync(typesPath, "utf8");
const kit = bridge.match(/^function boardUploadKit\(.*?^}/ms)[0];
const image = bridge.match(/^async function uploadBoardImage\(.*?^}/ms)[0];
const sourceList = types.match(/^export const BOARD_WEB_UPLOAD_SOURCES = (\[.*?\])/m)[1];
const allowedSources = Function("return " + sourceList)();
const chunkExpression = kit.match(/const chunk = (.+);/)[1];
const conversion = chunkExpression.match(/Number\(started\.chunkSize\) \|\| \d+ \* \d+/)[0];
const clampExpression = chunkExpression.replace(conversion, "requested");
const endExpression = kit.match(/blob\.slice\(offset, ([^)]+)\)/)[1];
const jsChunk = Function("requested", "return " + clampExpression);
const jsEnd = Function("offset", "chunk", "return " + endExpression);
const body = stripTypeScriptTypes(kit + "\n" + image);
const port = body.replace(chunkExpression, `chunkBytes(${conversion})`)
  .replace(endExpression, "sliceEnd(offset, chunk)");
assert.ok(port.includes("chunkBytes(") && port.includes("sliceEnd("));

const floor = 65_536;
const ceiling = 8_388_608;
const maxSafe = Number.MAX_SAFE_INTEGER;
const seed = 0x414b5201;
let state = seed;
function random() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return state;
}

const chunkCases = [1, floor - 1, floor, floor + 1, ceiling - 1, ceiling, ceiling + 1, maxSafe]
  .map(n => ["chunk", n]);
const endCases = [[0, 0], [0, floor], [1, ceiling], [maxSafe - floor, floor], [maxSafe, 0]]
  .map(pair => ["end", ...pair]);
for (let i = 0; i < 20_000; i++) {
  const wide = random() * 2 ** 21 + (random() >>> 11);
  const requested = i % 4 === 0 ? 1 + wide : 1 + random() % (2 * ceiling);
  chunkCases.push(["chunk", requested]);
  const chunk = jsChunk(requested);
  const offset = i % 5 === 0 ? maxSafe - chunk - (random() >>> 20) : wide % (maxSafe - chunk);
  endCases.push(["end", offset, chunk]);
}

const fixtures = [
  { label: "empty", size: 0 },
  { label: "one", size: 1 },
  { label: "exact-multiple", size: 2 * floor, chunk: floor, originalAsBlob: true },
  { label: "short-tail", size: floor + 3, chunk: floor },
  { label: "zero", size: 1, chunk: 0 },
  { label: "negative", size: 1, chunk: -13 },
  { label: "fraction", size: floor + 3, chunk: floor + 0.5 },
  { label: "numeric-string", size: 1, chunk: "131073" },
  { label: "nan-default", size: 1, chunk: "invalid" },
  { label: "infinite", size: 1, chunk: "Infinity" },
  { label: "partial-first-ack", size: floor + 2, chunk: floor, firstAck: floor / 2 },
  { label: "fractional-ack", size: floor + 2, chunk: floor, firstAck: 1.5 },
  { label: "negative-ack", size: floor + 2, chunk: floor, firstAck: -1 },
  { label: "inexact-sum", size: maxSafe, virtual: true, chunk: floor, firstAck: maxSafe - 1 },
  { label: "thumb-original", size: floor + 3, chunk: floor, thumb: 3 },
  { label: "rejected-start", size: 1, rejectStart: true },
  { label: "second-put-fails", size: floor + 3, chunk: floor, failPut: 2, thumb: 3 },
];
for (const bound of [floor, ceiling]) {
  for (const delta of [-1, 0, 1]) {
    const requested = bound + delta;
    fixtures.push({ label: `bound-${requested}`, chunk: requested, size: bound + 3, virtual: true });
  }
}
const fixedCount = fixtures.length;
for (let i = 0; i < 128; i++) {
  const requested = 1 + random() % (2 * ceiling);
  const window = jsChunk(requested);
  const size = 1 + random() % (3 * window);
  const firstAck = i % 7 === 0 && size > 1 ? Math.max(1, Math.floor(Math.min(size, window) / 2)) : undefined;
  fixtures.push({ label: `seeded-${i}`, chunk: requested, size, firstAck, virtual: true });
}

function bytes(size) {
  return Uint8Array.from({ length: size }, (_, offset) => offset % 251);
}

function blobRelative(value, size) {
  const integer = Math.trunc(Number(value)) || 0;
  return integer < 0 ? Math.max(size + integer, 0) : Math.min(integer, size);
}

async function trace(code, fixture, core) {
  const events = [];
  const sliceDetails = new WeakMap();
  class ObservedBlob extends Blob {
    slice(start, end) {
      const payload = super.slice(start, end);
      sliceDetails.set(payload, { start, end });
      return payload;
    }
  }
  class VirtualBlob extends ObservedBlob {
    get size() { return fixture.size; }
    slice(start, end) {
      const first = blobRelative(start, this.size);
      const last = Math.max(first, blobRelative(end, this.size));
      // This interval identifies every byte of the deterministic virtual payload
      // without materializing it. Real fixtures record the complete byte string.
      const payload = { first, last };
      sliceDetails.set(payload, { start, end });
      return payload;
    }
  }
  const response = (ok, value) => ({ ok, json: async () => value });
  const uploadParts = new Map();
  let csrfCounter = 0;
  let originalPuts = 0;
  let putBudget = 16;
  const environment = {
    BOARD_WEB_UPLOAD_SOURCES: allowedSources,
    WEB_CONTRACT: "synthetic-contract",
    Blob: ObservedBlob,
    WebUiError: class WebUiError extends Error {},
    t: key => key,
    fetchFreshCsrf: async () => {
      const token = `synthetic-csrf-${++csrfCounter}`;
      events.push(["csrf", token]);
      return token;
    },
    webFetch: async (path, { method, body, credentials, headers }) => {
      if (method === "PUT") {
        assert.ok(putBudget-- > 0, "upload did not advance");
        const url = new URL(path, "https://fixture.invalid");
        const id = url.pathname.split("/").at(-1);
        const offset = Number(url.searchParams.get("offset"));
        const { start, end } = sliceDetails.get(body);
        const virtual = !(body instanceof Blob);
        const payload = virtual ? [body.first, body.last]
          : Buffer.from(await body.arrayBuffer()).toString("hex");
        const length = virtual ? body.last - body.first : body.size;
        const original = uploadParts.get(id) === "original";
        if (original) originalPuts++;
        if (original && originalPuts === fixture.failPut) {
          events.push(["put", path, credentials, headers, offset, start, end, payload, "rejected"]);
          return response(false, { error: { message: "fixture-put" } });
        }
        const naturalAck = virtual ? body.last : Math.max(0, Math.trunc(offset)) + length;
        const received = original && originalPuts === 1 ? fixture.firstAck ?? naturalAck : naturalAck;
        events.push(["put", path, credentials, headers, offset, start, end, payload, received]);
        return response(true, { received });
      }
      const decoded = body === undefined ? null : JSON.parse(body);
      events.push([method, path, credentials, headers, decoded]);
      if (path === "/lair/web/upload") {
        if (fixture.rejectStart) return response(false, { error: { message: "fixture-start" } });
        const uploadId = `synthetic-${decoded.part}`;
        uploadParts.set(uploadId, decoded.part);
        return response(true, { uploadId, chunkSize: fixture.chunk });
      }
      return response(true, { id: "synthetic-card" });
    },
    chunkBytes: requested => {
      if (Number.isSafeInteger(requested) && requested > 0) return core("chunk", requested);
      return jsChunk(requested);
    },
    sliceEnd: (offset, chunk) => {
      if (Number.isSafeInteger(offset) && offset >= 0 && Number.isSafeInteger(chunk) && chunk >= 0 &&
          offset <= maxSafe - chunk) return core("end", offset, chunk);
      return jsEnd(offset, chunk);
    },
  };
  const upload = Function(...Object.keys(environment), code + "\nreturn uploadBoardImage")(
    ...Object.values(environment),
  );
  const original = fixture.virtual ? new VirtualBlob()
    : fixture.originalAsBlob ? new ObservedBlob([bytes(fixture.size)]) : bytes(fixture.size);
  const input = {
    original, thumb: fixture.thumb ? bytes(fixture.thumb) : undefined,
    source: "paste", pxW: 4, pxH: 3, x: 0, y: 2, w: 7, h: 8,
  };
  let card, error;
  try {
    card = await upload("synthetic-board", input);
  } catch (failure) {
    if (failure instanceof assert.AssertionError) throw failure;
    error = [failure.constructor.name, failure.message];
  }
  await new Promise(resolve => setImmediate(resolve)); // Initiated DELETEs finish through the fetch double.
  return { events, card, error };
}

const queries = [];
const oracleCore = (op, ...args) => {
  queries.push([op, ...args]);
  return op === "chunk" ? jsChunk(...args) : jsEnd(...args);
};
const originals = [];
for (const fixture of fixtures) {
  const original = await trace(body, fixture);
  const start = queries.length;
  assert.deepEqual(await trace(port, fixture, oracleCore), original, fixture.label);
  const calls = queries.slice(start);
  if (["negative", "fraction", "infinite"].includes(fixture.label)) {
    assert.ok(!calls.some(([op]) => op === "chunk"), fixture.label);
  }
  if (fixture.label === "inexact-sum") {
    assert.deepEqual(calls, [["chunk", floor], ["end", 0, floor]]);
  }
  originals.push(original);
}
for (const [label, deletes, error] of [
  ["rejected-start", [], "fixture-start"],
  ["second-put-fails", ["/lair/web/upload/synthetic-original", "/lair/web/upload/synthetic-thumb"],
    "web.files.uploadInterrupted"],
]) {
  const { events, card, error: actual } = originals[fixtures.findIndex(f => f.label === label)];
  assert.equal(card, undefined);
  assert.equal(actual[1], error);
  assert.deepEqual(events.filter(([op]) => op === "DELETE").map(event => event[1]), deletes);
}

const ackPattern = /offset = \(await put\.json\(\)\s*\)\.received;/;
for (const [name, mutant, label] of [
  ["ignore-negotiation", body.replace(chunkExpression, "1024 * 1024"), "exact-multiple"],
  ["advance-by-request", body.replace(ackPattern, "await put.json(); offset += chunk;"), "partial-first-ack"],
  ["clip-slice-end", body.replace(endExpression, `Math.min(blob.size, ${endExpression})`), "short-tail"],
]) {
  assert.notEqual(mutant, body);
  const index = fixtures.findIndex(f => f.label === label);
  assert.ok(!isDeepStrictEqual(await trace(mutant, fixtures[index]), originals[index]), `mutant survived: ${name}`);
  console.log(`MUTANT ${name}: ${label}`);
}

const cases = [...chunkCases, ...endCases, ...queries];
const key = record => record.join(" ");
const expected = cases.map(([op, ...args]) => op === "chunk" ? jsChunk(...args) : jsEnd(...args));
const input = cases.map(key).join("\n") + "\n";
for (const [op, prepared] of [["chunk", chunkCases], ["end", endCases]]) {
  writeFileSync(join(output, `smoke-${op}.txt`), prepared.map(key).join("\n") + "\n");
  const sum = prepared.reduce((total, [, ...args]) =>
    BigInt.asUintN(64, total + BigInt(op === "chunk" ? jsChunk(...args) : jsEnd(...args))), 0n);
  writeFileSync(join(output, `sum-${op}.txt`), String(sum));
}
console.log(`ORACLE seed ${seed}; ${chunkCases.length} chunk and ${endCases.length} end cases; ${queries.length} caller queries`);
console.log(`FIXED ${fixtures.slice(0, fixedCount).map(f => f.label).join(", ")}; ${fixtures.length - fixedCount} seeded virtual traces`);

for (const runner of runners) {
  const result = spawnSync(runner, { input, encoding: "utf8", timeout: 20_000, maxBuffer: 4 * 1024 * 1024 });
  assert.equal(result.status, 0, result.error ?? result.stderr);
  const actual = result.stdout.trim().split("\n").map(Number);
  assert.deepEqual(actual, expected);
  const results = new Map(cases.map((record, index) => [key(record), actual[index]]));
  for (const [index, fixture] of fixtures.entries()) {
    const replay = await trace(port, fixture, (...call) => {
      const value = results.get(key(call));
      assert.notEqual(value, undefined, `unjudged core call ${call}`);
      return value;
    });
    assert.deepEqual(replay, originals[index], fixture.label);
  }
  console.log(`PASS ${runner}: ${cases.length} scalar results and ${fixtures.length} complete host traces`);
}

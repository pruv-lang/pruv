import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";

const [sourcePath, packets, fixedPackets, seedText, countText] = process.argv.slice(2);
const blob = readFileSync(sourcePath);
const sha = "337164cd1dfe6bcae787d374ad83b92809cbf4d7e5dc473e4ef839631b0c03ef";
assert.equal(createHash("sha256").update(blob).digest("hex"), sha, "full Lair blob SHA-256");
const lines = blob.toString("utf8").split("\n");

class ImportFailure extends Error {
  constructor(code) {
    super(code);
    this.code = code;
  }
}

const findEocd = new Function(
  "ImportFailure",
  [
    lines[5],
    lines[9].replace(/\(\): ImportFailure/, "()"),
    ...lines.slice(12, 17).map(line => line.replace(/\(file: Buffer\): number/, "(file)")),
    "return findEocd;",
  ].join("\n"),
)(ImportFailure);

const signature = [0x50, 0x4b, 0x05, 0x06];
const swapped = [...signature].reverse();
const sig = at => [at, signature];

const fixed = [
  ["empty", 0, [], null],
  ["under-21", 20, [sig(0)], null],
  ["length-21", 21, [sig(0)], null],
  ["length-22-zero", 22, [sig(0)], 0],
  ["length-22-miss", 22, [], null],
  ["length-22-after-end", 22, [sig(1)], null],
  ["exact-window-start", 65557, [sig(0)], 0],
  ["exact-window-end", 65557, [sig(65535)], 65535],
  ["shifted-window-start", 65558, [sig(1)], 1],
  ["shifted-window-end", 65558, [sig(65536)], 65536],
  ["one-before-start", 65558, [sig(0)], null],
  ["one-after-end", 65558, [sig(65537)], null],
  ["duplicate-signatures", 64, [sig(1), sig(42)], 42],
  ["outside-signature-with-valid-earlier", 64, [sig(4), sig(43)], 4],
  ["swapped-order", 22, [[0, swapped]], null],
  ["invalid-record-after-signature", 22, [sig(0), [4, [255, 255, 255, 255]]], 0],
  ["long-miss", 131114, [], null],
  ["long-scan-ends-at-start", 131114, [sig(65557)], 65557],
];

let state = Number(seedText) >>> 0;
const random = max => {
  // Mulberry32. Integer operations and seeds make the sequence independent of Node's RNG.
  state = (state + 0x6d2b79f5) >>> 0;
  let bits = Math.imul(state ^ (state >>> 15), state | 1);
  bits ^= bits + Math.imul(bits ^ (bits >>> 7), bits | 61);
  return ((bits ^ (bits >>> 14)) >>> 0) % max;
};

function seeded(index) {
  const stratum = index % 8;
  const lengths = [
    () => random(22),
    () => 22 + random(3),
    () => 25 + random(104),
    () => 129 + random(3968),
    () => 4097 + random(61456),
    () => 65553 + random(10),
    () => 65563 + random(65552),
    () => 65557,
  ];
  const len = lengths[stratum]();
  const patches = [];
  const fill = random(256);
  const first = Math.max(0, len - 65557);
  const last = len - 22;
  if (len >= 4) {
    if (last < first) {
      patches.push(sig(random(len - 3)));
    } else {
      const interior = first + random(last - first + 1);
      switch (Math.floor(index / 8) % 10) {
        case 0: break;
        case 1: patches.push(sig(first)); break;
        case 2: patches.push(sig(last)); break;
        case 3: patches.push(sig(last + 1)); break;
        case 4: if (first > 0) patches.push(sig(first - 1)); break;
        case 5: patches.push(sig(interior)); break;
        case 6: patches.push(sig(first), sig(last)); break;
        case 7: patches.push([interior, swapped]); break;
        case 8: patches.push([interior, [random(256), random(256), random(256), random(256)]]); break;
        case 9: patches.push(sig(first), sig(interior), sig(last + 1)); break;
      }
    }
  }
  return frame(`seeded-${index}`, len, fill, patches);
}

function frame(name, len, fill, patches, fixedExpected) {
  const file = Buffer.alloc(len, fill);
  for (const [at, bytes] of patches) {
    assert(at >= 0 && at + 4 <= len);
    file.set(bytes, at);
  }
  let position;
  try {
    position = findEocd(file);
  } catch (error) {
    if (!(error instanceof ImportFailure) || error.code !== "bad-file") throw error;
    position = null;
  }
  if (fixedExpected !== undefined) assert.equal(position, fixedExpected, name);
  const label = Buffer.from(name);
  const packet = Buffer.alloc(1 + label.length + 6 + 8 * patches.length + 1 + (position === null ? 0 : 4));
  packet[0] = label.length;
  label.copy(packet, 1);
  let at = 1 + label.length;
  packet.writeUInt32LE(len, at);
  packet[at + 4] = fill;
  packet[at + 5] = patches.length;
  at += 6;
  for (const [offset, bytes] of patches) {
    packet.writeUInt32LE(offset, at);
    packet.set(bytes, at + 4);
    at += 8;
  }
  if (position !== null) {
    packet[at] = 1;
    packet.writeUInt32LE(position, at + 1);
  }
  return packet;
}

const count = Number(countText);
const fixedFrames = fixed.map(([name, len, patches, expected]) => frame(name, len, 0, patches, expected));
writeFileSync(fixedPackets, Buffer.concat(fixedFrames));
writeFileSync(packets, Buffer.concat(fixedFrames.concat(Array.from({ length: count }, (_, index) => seeded(index)))));
console.log(`Pinned Lair JS: ${fixed.length} fixed + ${count} seeded cases, seed ${seedText}, SHA-256 ${sha}`);

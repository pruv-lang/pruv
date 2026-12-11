import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { stripTypeScriptTypes } from "node:module";
import { compileFunction } from "node:vm";

const commit = "1f721b8cbb1aa173a92073f4153a8ff3426b502e";
const sourcePath = "src/desktop/browser/totp.ts";
const sha256 = "4cbadba68da005e5a029851782dc51f89c49693d6049536c884c5d04d215d12a";
const seed = 0x32a401de;
const randomCount = 20_000;
const minLength = 16;
const maxLength = 206;
const fixtureAlphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

console.error(`Node ${process.version}`);

function loadSource(mode, path) {
  assert.ok(mode === "git" || mode === "copy", `unknown oracle input mode ${mode}`);
  const blob = mode === "git"
    ? execFileSync("git", ["-C", path, "cat-file", "blob", `${commit}:${sourcePath}`])
    : readFileSync(join(path, sourcePath));
  assert.equal(createHash("sha256").update(blob).digest("hex"), sha256, "full source SHA-256");
  console.error(`${mode} full pin ${commit}:${sourcePath} ${sha256}`);
  const lines = blob.toString("utf8").split(/\r?\n/);
  const alphabet = lines[19];
  const declaration = lines.slice(48, 63).join("\n");
  assert.match(alphabet, /^const ALPHABET = /);
  assert.match(declaration, /^function decodeBase32\(/);
  return { alphabet, declaration };
}

function loadDecoder(alphabet, declaration) {
  const code = stripTypeScriptTypes(`${alphabet}\n${declaration}`);
  return compileFunction(`${code}\nreturn decodeBase32;`, ["Buffer"],
                         { filename: `${sourcePath}:20,49-63` })(Buffer);
}

function patterned(length, pattern) {
  return pattern.repeat(Math.ceil(length / pattern.length)).slice(0, length);
}

function fixedCases() {
  const cases = [];
  for (let length = minLength; length <= maxLength; length++) {
    cases.push({ name: `length-${length}`, spelling: patterned(length, fixtureAlphabet) });
  }
  for (const [suffix, length] of [["min", minLength], ["max", maxLength]]) {
    for (const [name, pattern] of [
      ["all-A", "A"], ["all-7", "7"], ["alternating-A7", "A7"], ["alternating-7A", "7A"],
    ]) {
      cases.push({ name: `${name}-${suffix}`, spelling: patterned(length, pattern) });
    }
  }
  for (let length = minLength + 1; length < minLength + 8; length++) {
    const discarded = (length * 5) % 8;
    const mask = (1 << discarded) - 1;
    const suffixLength = Math.ceil(discarded / 5);
    const prefix = "C".repeat(length - suffixLength);
    for (const [tag, bits] of [["zero", 0], ["ones", mask]]) {
      const suffix = (1023 & ~mask) | bits;
      const last = fixtureAlphabet[suffix & 31];
      const tail = suffixLength === 2 ? fixtureAlphabet[suffix >> 5] + last : last;
      cases.push({ name: `discarded-${discarded}-${tag}`, spelling: prefix + tail });
    }
  }
  cases.push({ name: "known-bytes", spelling: "MFRGGZDFMZTWQ2LK" });
  for (let phase = 0; phase < 8; phase++) {
    for (const symbol of fixtureAlphabet) {
      const spelling = "A".repeat(phase) + symbol + "A".repeat(15 - phase);
      cases.push({ name: `phase-${phase}-symbol-${symbol}`, spelling });
    }
  }
  return cases;
}

function seededCases() {
  let state = seed;
  function next() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
  }
  const cases = [];
  for (let trial = 0; trial < randomCount; trial++) {
    const length = minLength + (next() % (maxLength - minLength + 1));
    let spelling = "";
    for (let i = 0; i < length; i++) spelling += fixtureAlphabet[next() & 31];
    cases.push({ name: `seed-${trial}`, spelling });
  }
  return cases;
}

function checkWitnesses(cases) {
  const fixed = new Map(cases.map(({ name, expected }) => [name, expected]));
  assert.equal(fixed.get("all-A-min"), "00".repeat(10));
  assert.equal(fixed.get("all-7-min"), "ff".repeat(10));
  assert.equal(fixed.get("all-A-max"), "00".repeat(128));
  assert.equal(fixed.get("all-7-max"), "ff".repeat(128));
  assert.equal(fixed.get("known-bytes"), Buffer.from("abcdefghij").toString("hex"));
  for (let discarded = 1; discarded <= 7; discarded++) {
    assert.equal(fixed.get(`discarded-${discarded}-zero`), fixed.get(`discarded-${discarded}-ones`));
  }
}

function checkMutants(alphabet, declaration, cases) {
  const mutations = [
    {
      name: "reverse-symbol-bits",
      from: "ALPHABET.indexOf(char)",
      to: "reverse5(ALPHABET.indexOf(char))",
      helper: "function reverse5(x) { let r = 0; for (let i = 0; i < 5; i++) { r = (r << 1) | ((x >> i) & 1); } return r; }",
      witness: "known-bytes",
    },
    {
      name: "emit-after-eight",
      from: "if (bits >= 8)",
      to: "if (bits > 8)",
      witness: "all-7-min",
    },
    {
      name: "pad-final-byte",
      from: "return Buffer.from(out);",
      to: "if (bits > 0) out.push(value << (8 - bits)); return Buffer.from(out);",
      witness: "discarded-1-ones",
    },
  ];
  for (const { name, from, to, helper = "", witness } of mutations) {
    assert.equal(declaration.split(from).length, 2, `unique mutation site for ${name}`);
    const decode = loadDecoder(alphabet, `${helper}\n${declaration.replace(from, to)}`);
    const killed = cases.filter(({ spelling, expected }) => decode(spelling).toString("hex") !== expected);
    assert.ok(killed.some(test => test.name === witness), `${name} survived ${witness}`);
    console.error(`mutant ${name}: killed by ${witness} (${killed.length} differing cases)`);
  }
}

const { alphabet, declaration } = loadSource(process.argv[2], process.argv[3]);
const decode = loadDecoder(alphabet, declaration);
const fixed = fixedCases();
const cases = [...fixed, ...seededCases()].map(({ name, spelling }) => {
  assert.match(spelling, /^[A-Z2-7]{16,206}$/);
  const result = decode(spelling);
  assert.equal(result.length, Math.floor(spelling.length * 5 / 8), name);
  return { name, spelling, expected: result.toString("hex") };
});
assert.equal(fixed.length, 470);
assert.equal(cases.length, 470 + randomCount);
checkWitnesses(cases.slice(0, fixed.length));
checkMutants(alphabet, declaration, cases);
console.error(`oracle: ${fixed.length} fixed + ${randomCount} seeded, seed 0x${seed.toString(16)}`);
process.stdout.write(JSON.stringify(cases));

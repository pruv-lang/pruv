import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const source = readFileSync(process.argv[2], "utf8");
const declarations = source.match(/^const docOf = \(url: string\): string => .+;$/gm);
assert.equal(declarations?.length, 1, "expected one pinned docOf declaration");
const declaration = declarations[0].replace("(url: string): string", "(url)");
const docOf = Function(`"use strict"; ${declaration} return docOf;`)();

const fixed = [
  ["empty", "", ""],
  ["no fragment", "https://example.invalid/A", "https://example.invalid/A"],
  ["fragment only", "#a", ""],
  ["bare delimiter", "#", ""],
  ["repeated delimiters", "base#one#two", "base"],
  ["trailing delimiter", "base#", "base"],
  ["encoded delimiter", "base%23kept#discard", "base%23kept"],
  ["encoded delimiter without fragment", "base%23kept", "base%23kept"],
  ["query before fragment", "?search=ABC%20D#result", "?search=ABC%20D"],
  ["query after fragment", "page#fragment?discard=1", "page"],
  ["whitespace and case", "  HtTp://EXAMPLE.INVALID/PaTh\r\n#tail", "  HtTp://EXAMPLE.INVALID/PaTh\r\n"],
  ["Unicode adjacent to delimiter", "é🙂#漢字", "é🙂"],
  ["combining marks", "e\u0301#\u0301", "e\u0301"],
  ["fullwidth delimiter", "Ａ＃Ｂ#C", "Ａ＃Ｂ"],
  ["embedded NUL", "a\0b#\0c", "a\0b"],
  ["long miss", "é🙂a".repeat(8192), "é🙂a".repeat(8192)],
  ["long early match", "é#" + "🙂a".repeat(8192), "é"],
];

for (const [label, url, expected] of fixed) {
  assert.equal(docOf(url), expected, label);
}

const mutants = [
  ["last delimiter", url => url.slice(0, url.lastIndexOf("#") === -1 ? url.length : url.lastIndexOf("#"))],
  ["strip query", url => url.split(/[?#]/, 1)[0]],
  ["percent decode", url => decodeURIComponent(url.split("#", 1)[0])],
  ["empty on miss", url => url.includes("#") ? url.split("#", 1)[0] : ""],
];
for (const [name, mutate] of mutants) {
  const witness = fixed.find(([, url, expected]) => mutate(url) !== expected);
  assert.ok(witness, `surviving mutant: ${name}`);
  console.error(`mutant killed: ${name} (${witness[0]})`);
}

const seed = 0xa1f44b6e;
let state = seed;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}

const tokens = ["a", "Z", "0", "é", "ñ", "穴", "🙂", "🪄", "\u0301", "＃", "#",
  "%23", "%", ":", "?", "&", "=", "/", " ", "\t", "\r", "\n", "\0", "中"];
const generated = 20_000;
const urls = fixed.map(([, url]) => url);
for (let index = 0; index < generated; index += 1) {
  const length = (index < 32) ? (index * 997) : (next() % 100);
  let url = "";
  for (let token = 0; token < length; token += 1) {
    let piece = tokens[next() % tokens.length];
    if ((index % 8 === 0 || index % 8 === 1) && piece === "#") piece = "%23";
    url += piece;
  }
  if (index % 8 === 1) url = "#" + url;
  urls.push(url);
}

console.error(`JS oracle: ${fixed.length} fixed + ${generated} seeded, seed 0x${seed.toString(16)}`);
const hex = value => Buffer.from(value, "utf8").toString("hex");
process.stdout.write(urls.map(url => `${hex(url)}\t${hex(docOf(url))}\n`).join(""));

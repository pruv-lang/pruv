// Checks host.rs's results against Node's JSON: node compare.mjs cases results numbers number-results
import { readFileSync } from "node:fs";
import { isUtf8 } from "node:buffer";

function cases(path) {
  const bytes = readFileSync(path);
  const out = [];
  for (let at = 0; at < bytes.length; ) {
    const size = bytes.readUInt32LE(at);
    out.push(bytes.subarray(at + 4, at + 4 + size));
    at += 4 + size;
  }
  return out;
}

function fail(message, data) {
  console.error(`${message}: ${JSON.stringify(data.toString("latin1").slice(0, 400))}`);
  process.exit(1);
}

const [casesPath, resultsPath, numbersPath, numberResultsPath] = process.argv.slice(2);
const inputs = cases(casesPath);
const results = cases(resultsPath);
if (inputs.length !== results.length) throw new Error("case count");
let accepted = 0;
let rejected = 0;
let canonical = 0;
inputs.forEach((input, i) => {
  const ok = results[i][0] === 1;
  const output = results[i].subarray(1);
  if (!isUtf8(input)) {
    if (ok || !output.toString().startsWith("4 ")) fail(`invalid UTF-8 gave ${ok ? "a document" : output}`, input);
    rejected++;
    return;
  }
  const text = input.toString("utf8");
  let expected;
  try {
    expected = JSON.stringify(JSON.parse(text));
  } catch (error) {
    if (!(error instanceof SyntaxError)) throw error;
    if (ok) fail("accepted what JSON.parse rejects", input);
    rejected++;
    return;
  }
  if (!ok) fail(`rejected (${output}) what JSON.parse accepts`, input);
  accepted++;
  if (JSON.stringify(JSON.parse(output.toString("utf8"))) !== expected) fail(`wrong document ${output}`, input);
  // An input that already is JSON.stringify's text must come back byte for byte.
  if (text === expected) {
    if (!output.equals(input)) fail(`not byte for byte ${output}`, input);
    canonical++;
  }
});

const numbers = cases(numbersPath);
const written = cases(numberResultsPath);
numbers.forEach((bytes, i) => {
  const x = bytes.readDoubleLE(0);
  const text = written[i].subarray(1).toString();
  if (text !== JSON.stringify(x)) fail(`push_number(${x}) wrote ${text}`, bytes);
});

// The corpus must keep exercising all three sides.
if (accepted < 3000 || rejected < 3000 || canonical < 1000) {
  throw new Error(`thin corpus: ${accepted} accepted, ${rejected} rejected, ${canonical} canonical`);
}
console.log(`Node agrees: ${accepted} accepted (${canonical} byte for byte), ${rejected} rejected, ${numbers.length} numbers`);

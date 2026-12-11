import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { join } from "node:path";
import { runInNewContext } from "node:vm";

const [sourceRoot, out, ...runners] = process.argv.slice(2);
const read = path => readFileSync(join(sourceRoot, path), "utf8");
function extract(source, regex) {
  assert.ok(source.match(regex), String(regex));
  return source.match(regex)[0];
}
function replaceOnce(source, before, after) {
  assert.equal(source.split(before).length, 2, before);
  return source.replace(before, after);
}
function declaration(source, name) {
  return extract(source, new RegExp(`^(?:export )?const ${name} = .*;$`, "m"))
    .replace(/^export /, "");
}

const theme = read("src/renderer/theme-commands.ts");
const values = read("src/logic/theme-values.ts");
const result = read("src/renderer/screen-ai-result.ts");
const wire = read("src/shared/app-action-wire.ts");
const contrast = read("src/renderer/theme-contrast.ts");
const withoutExports = source => source.replace(/^export /gm, "");
const catalog = Function(stripTypeScriptTypes([
  withoutExports(read("src/shared/conversation-color.ts")),
  withoutExports(read("src/shared/theme-catalog.ts").replace(/^import .*;$/m, "")),
].join("\n")) + "\nreturn { THEME_TOKENS, THEME_FONT_LICENSES, THEME_LIMITS, THEME_FILE_MAP_LIMITS };")();

const helpers = [
  declaration(theme, "NAMES_MAX"),
  declaration(wire, "SCREEN_COMMAND_DATA_MAX_BYTES"),
  declaration(wire, "SCREEN_CUT_MARK"),
  declaration(contrast, "CONTRAST_REJECT"),
  declaration(values, "TOKENS"),
  declaration(values, "themeToken"),
  declaration(result, "bytes"),
  declaration(result, "shown"),
  extract(theme, /^function acceptedOf\(.*?^}/ms),
  "const limit = SCREEN_COMMAND_DATA_MAX_BYTES;",
].join("\n");
const build = (...resultNames) => Function(
  ...Object.keys(catalog), stripTypeScriptTypes(helpers) + `\nreturn { ${resultNames.join(", ")} };`,
)(...Object.values(catalog));
const { bytes, limit, shown, NAMES_MAX: cap } = build("bytes", "limit", "shown", "NAMES_MAX");
const host = extract(theme, /^function refusalData\(.*?^}/ms);
const capped = "Math.min(rejected.length, NAMES_MAX)";
const halved = "Math.floor(take / 2)";
const trace = (source) => replaceOnce(source, "    const data:", "    attempts.push(take);\n    if (attempts.length > 6) throw new Error('attempt limit');\n    const data:");
function compile(source) {
  return Function(...Object.keys(catalog), "attempts", "measure", "initial", "retry",
    stripTypeScriptTypes(helpers + "\n" + trace(replaceOnce(source, "bytes(data)", "measure(bytes(data))"))) +
    "\nreturn refusalData;",
  );
}

const original = compile(host);
const substituted = compile(replaceOnce(replaceOnce(host, capped, "initial(rejected.length)"), halved, "retry(take)"));
function evaluate(fn, input, initial, retry, timeout = false) {
  const attempts = [];
  const measured = [];
  const data = fn(...Object.values(catalog), attempts, n => (measured.push(n), n), initial, retry);
  const value = timeout
    ? runInNewContext("data(...input)", { data, input }, { timeout: 250 })
    : data(...input);
  return { attempts, measured, value };
}

const keys = [...catalog.THEME_TOKENS.map(row => row.key), 'quote"\\é雪🙂'.repeat(8), "unknown"];
function rejection(key, code = "invalid") {
  return { key, code, limit: "theme", note: "note\n雪🙂".repeat(10) };
}
function fixture(length, applied = [], warnings = [], detail = i => rejection(keys[i % keys.length])) {
  return [Array.from({ length }, (_, i) => detail(i)), applied, {
    warnings, code: "timed-out", limit: "theme", result: { revision: 0, created: "synthetic-theme" },
  }];
}
function atSize(size) {
  const input = fixture(1, [], [""], () => rejection(keys.at(-2)));
  const first = evaluate(original, input).measured[0];
  input[2].warnings[0] = "x".repeat(size - first);
  assert.equal(evaluate(original, input).measured[0], size);
  return input;
}

const fixed = new Map([
  ...[0, 1, 29, 30, 31].map(length => [`length-${length}`, fixture(length)]),
  ["escaped-multibyte", fixture(1, [], [], () => rejection(keys.at(-2)))],
  ["oversized-applied", fixture(31, Array.from({ length: 44 }, () => "🧪".repeat(100)))],
  ["omitted-unknown-key", fixture(31, [], [], i => i === 30 ? rejection("unknown", "unknown-key") : rejection("surface.paper"))],
  ["exact-fit", atSize(limit)],
  ["one-byte-over", atSize(limit + 1)],
  ["oversized-warning", fixture(30, [], ["a".repeat(limit + 1)])],
  ["zero-oversized", fixture(0, [], ["a".repeat(limit + 1)])],
]);
const resultOf = name => evaluate(original, fixed.get(name));
assert.deepEqual(resultOf("oversized-warning").attempts, [30, 15, 7, 3, 1, 0]);
assert.equal(resultOf("oversized-warning").measured.length, 5);
assert.equal(resultOf("zero-oversized").measured.length, 0);
assert.ok(bytes(resultOf("zero-oversized").value) > limit);
assert.deepEqual(resultOf("exact-fit").attempts, [1]);
assert.deepEqual(resultOf("one-byte-over").attempts, [1, 0]);
assert.equal(resultOf("omitted-unknown-key").value.lookupAction, "screen.theme-read");
assert.ok(!resultOf("omitted-unknown-key").value.rejected.some(item => item.code === "unknown-key"));
assert.equal(resultOf("oversized-applied").value.appliedTotal, 44);
assert.equal(resultOf("escaped-multibyte").value.rejected[0].key, shown(keys.at(-2), 40));
assert.ok(resultOf("escaped-multibyte").measured[0] > JSON.stringify(resultOf("escaped-multibyte").value).length);

const prepareOnly = runners[0] === "--prepare";
const cases = [...fixed];
const seed = 27971;
let state = seed;
function random(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
for (let index = 0; index < 20_000; index++) {
  const applied = Array.from({ length: random(45) }, () => keys[random(keys.length)]);
  const warnings = random(3) === 0 ? ["雪\"".repeat(random(930))] : [];
  cases.push([`seeded-${index}`, fixture(random(65), applied, warnings, () => {
    const key = keys[random(keys.length)];
    return rejection(key, key === "unknown" ? "unknown-key" : random(2) ? "invalid" : "contrast-low");
  })]);
}

// Use a native result for each initial call and each possible retry argument.
// The table is a test transport only; the pinned host still chooses when to retry.
const inputs = cases.map(([, input], index) => [input[0].length, index % cap + 1]);
const packet = inputs.map(row => row.join(" ")).join("\n") + "\n";
const originalInitial = Function("length", "NAMES_MAX", "return " + capped.replace("rejected.length", "length"));
const originalRetry = Function("take", "return " + halved);
const scalarOracle = inputs.map(([length, take]) => [originalInitial(length, cap), originalRetry(take)]);
writeFileSync(join(out, "input.txt"), packet);
writeFileSync(join(out, "checksum.txt"), String(4096 * scalarOracle.flat().reduce((a, b) => a + b, 0)));
if (prepareOnly) process.exit(0);
const results = cases.map(([, input]) => evaluate(original, input));
console.log(`ORACLE seed=${seed} cases=${cases.length}; scalar calls in host=${results.reduce((n, r) => n + r.attempts.length, 0)}; byte measurements=${results.reduce((n, r) => n + r.measured.length, 0)}`);

for (const runner of runners) {
  const native = spawnSync(runner, [], { input: packet, encoding: "utf8", timeout: 15000, maxBuffer: 4 << 20 });
  assert.equal(native.status, 0, native.error?.message || native.stderr);
  const rows = native.stdout.trimEnd().split("\n").map(line => line.split(" ").map(Number));
  assert.deepEqual(rows, scalarOracle, runner);
  const retry = take => rows[take - 1][1];
  for (const [index, [name, input]] of cases.entries()) {
    assert.deepEqual(evaluate(substituted, input, () => rows[index][0], retry), results[index], name);
  }
  console.log(`PASS ${runner.split("/").at(-1)}: ${cases.length} full objects, attempt and byte traces; ${rows.length} scalar pairs`);
}

const mutants = [
  ["round-up-odd", replaceOnce(host, halved, "Math.ceil(take / 2)"), "oversized-warning"],
  ["reject-exact-fit", replaceOnce(host, "<= SCREEN_COMMAND_DATA_MAX_BYTES", "< SCREEN_COMMAND_DATA_MAX_BYTES"), "exact-fit"],
  ["prefix-only-lookup", replaceOnce(host, "rejected.some", "rejected.slice(0, take).some"), "omitted-unknown-key"],
];
for (const [name, source, witness] of mutants) {
  let observed;
  try {
    observed = evaluate(compile(source), fixed.get(witness), undefined, undefined, name === "round-up-odd");
  } catch (error) {
    if (name !== "round-up-odd" || error.code !== "ERR_SCRIPT_EXECUTION_TIMEOUT" && error.message !== "attempt limit") throw error;
    console.log(`MUTANT ${name} killed by bounded judge on ${witness}`);
    continue;
  }
  assert.notDeepEqual(observed, resultOf(witness), name);
  console.log(`MUTANT ${name} killed on ${witness}`);
}

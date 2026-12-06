// Run the pinned TypeScript readers with their host imports stubbed.
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { isDeepStrictEqual } from "node:util";
import assert from "node:assert/strict";

const [copy, fixture, ...args] = process.argv.slice(2);
const read = path => readFileSync(resolve(copy, path), "utf8");
const shared = read("src/shared/requests/project-groups.ts");
const common = read("src/backend/inputs/common.ts");
const requestCommon = read("src/backend/requests/common.ts");
function line(source, prefix) {
  const found = source.split("\n").filter(text => text.startsWith(prefix));
  if (found.length !== 1) throw new Error("Expected one pinned line for " + prefix);
  return found[0];
}
const definitions = [
  ...["PROJECT_GROUP_NAME_MAX", "PROJECT_FILTER_STATES", "PROJECT_FILTER_ACTIVITIES",
      "PROJECT_GROUP_NONE"].map(key => line(shared, "export const " + key + " =")),
  line(requestCommon, "export const identifier ="),
  line(common, "export const CONTROL_CHARS ="),
  line(common, "export const idSchema ="),
  common.match(/^export function fits\([^\n]+\n[^\n]+\n\}/m)[0],
].join("\n").replaceAll(" as const", "")
  .replace("schema: v.GenericSchema, value: unknown): boolean", "schema, value)");

const body = read("src/backend/inputs/project-groups.ts").split("\n").slice(9).join("\n")
  .replace(/\(value: string\): string/, "(value)")
  .replace(/\(rule: ProjectFilterRule\): ProjectFilterRule/, "(rule)")
  .replace(/ as (?:string \| null|-1 \| 1|ProjectFilterRule|string)/g, "")
  .replace(" satisfies InputReaders<ProjectGroupsInputKind>", "");
const valibot = pathToFileURL(resolve(copy, "valibot/index.mjs")).href;
const source = 'import * as v from ' + JSON.stringify(valibot) + ';\n'
  + 'class WireError extends Error {} const wire = key => key;\n'
  + definitions + "\n" + body;
const lair = await import("data:text/javascript;base64," + Buffer.from(source).toString("base64"));
const kinds = Object.keys(lair.PROJECT_GROUPS_INPUTS);
const fixtures = JSON.parse(readFileSync(fixture, "utf8"));

// Lone UTF-16 surrogates have no representation in the UTF-8 port (LMAPKJ-C1).
// Keep these witnesses in Node and check the original reader at the name cap.
for (const surrogate of ["\ud800", "\udc00"]) {
  const create = lair.PROJECT_GROUPS_INPUTS["create-project-group"];
  const name = surrogate.repeat(lair.PROJECT_GROUP_NAME_MAX);
  assert.equal(create({ name: " " + name + " " }).name, name);
  assert.throws(() => create({ name: name + surrogate }),
    { message: "wireWork.request.projectGroupName" });
  assert.notEqual(Buffer.from(name).toString("utf8"), name);
}

const type = value => value === undefined ? 0 : value === null ? 1 : typeof value === "string" ? 2 : 3;
function hex(value) {
  if (typeof value !== "string" || value.length === 0) return "-";
  const bytes = Buffer.from(value);
  assert.equal(bytes.toString("utf8"), value, "Fixture string must round-trip through UTF-8");
  return bytes.toString("hex");
}
const field = value => [type(value), hex(value)];
const array = value => Array.isArray(value) ? [1, value.length, ...value.flatMap(field)]
  : [value === undefined ? 0 : -1, 0];
const object = value => value !== null && typeof value === "object" && !!value;
const move = value => value === undefined ? 0 : value === -1 || value === 1 ? value : 2;

function wire(r) {
  if (Object.hasOwn(r, "probe")) return [8, ...field(r.probe)].join(" ");
  const rule = r.rule;
  return [kinds.indexOf(r.kind) + 1, ...field(r.name), ...field(r.projectId),
    ...field(r.groupId), Number("groupId" in r), ...field(r.filterId), move(r.move),
    Number(rule !== undefined), Number(object(rule)), ...array(rule?.states),
    ...field(rule?.activity), ...array(rule?.groupIds)].join(" ");
}

function bounds(raw) {
  const lo = Buffer.byteLength(raw) - Buffer.byteLength(raw.trimStart());
  return [lo, lo + Buffer.byteLength(raw.trim())];
}

function expected(r) {
  const probe = Object.hasOwn(r, "probe");
  const kind = probe ? "create-project-group" : r.kind;
  const raw = probe ? r.probe : r.name;
  const readInput = Object.hasOwn(lair.PROJECT_GROUPS_INPUTS, kind) ? lair.PROJECT_GROUPS_INPUTS[kind] : undefined;
  let result;
  let code;
  try {
    result = typeof readInput === "function" ? readInput(probe ? {name: raw} : r) : undefined;
    code = result ? 1 : 0;
  } catch (error) {
    if (error.constructor.name !== "WireError") throw error;
    code = ({
      "wireWork.request.projectGroupName": 2,
      "wireWork.request.projectGroupChange": 3,
      "wireWork.request.projectFilterChange": 4,
    })[error.message];
    if (!code) throw error;
  }
  const out = [code];
  if (probe) return out.concat(bounds(raw), Number(lair.CONTROL_CHARS.test(raw)));
  if (!result) return out;
  if (result.name !== undefined) {
    const [lo] = bounds(raw);
    out.push(lo, lo + Buffer.byteLength(result.name));
  }
  if (kind === "create-project-group") out.push(Number("projectId" in result));
  if (kind === "update-project-group") out.push(move(result.move));
  if (kind === "set-project-group") out.push(result.groupId === null ? 1 : 2);
  if (result.rule !== undefined) {
    const { states, activity, groupIds } = result.rule;
    out.push(states?.length ?? -1, ...(states ?? []).map(s => lair.PROJECT_FILTER_STATES.indexOf(s) + 1),
      activity === undefined ? 0 : lair.PROJECT_FILTER_ACTIVITIES.indexOf(activity) + 1,
      groupIds?.length ?? -1, ...(groupIds ?? []).map(id => r.rule.groupIds.indexOf(id)));
  }
  return out;
}

if (args[0] === "--wire") {
  writeFileSync(args[1], fixtures.map(wire).join("\n") + "\n");
} else {
  const oracle = fixtures.map(expected);
  const reports = args.map(path => {
    const actual = readFileSync(path, "utf8").trim().split("\n").map(JSON.parse);
    if (actual.length !== oracle.length) throw new Error("Unexpected output count from " + path);
    const examples = [];
    let differences = 0;
    for (const [i, want] of oracle.entries()) {
      if (isDeepStrictEqual(want, actual[i])) continue;
      differences++;
      if (examples.length < 8) examples.push({ input: fixtures[i], want, got: actual[i] });
    }
    return { differences, examples };
  });
  console.log(JSON.stringify(reports));
}

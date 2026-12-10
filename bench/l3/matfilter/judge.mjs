import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

const [copy, fixture, ...outputs] = process.argv.slice(2);
const renderer = "src/renderer/work-materials.ts";
const fileTypes = "src/shared/file-types.ts";

// run.py cuts the judged line ranges (by number, sha256 checked) into `copy`.
function pinnedSource(file) {
  return fs.readFileSync(path.join(copy, file), "utf8");
}

const types = pinnedSource(fileTypes)
  .replace(": Record<string, string>", "")
  .replaceAll("export function", "function")
  .replaceAll(": string", "")
  .replaceAll(": boolean", "");
const materials = pinnedSource(renderer)
  .replace(": { folder: string; rel: string; key: string } | undefined", "")
  .replaceAll(/: (?:SessionFileItem\[\]|SessionFileItem|SessionData|SessionFileFilter\['source'\]|SessionFileFilter|Group\[\]|Problem|string|boolean)/g, "")
  .replaceAll("new Map<string, Group>", "new Map")
  .replaceAll("items[0]!", "items[0]");

const keyExpression = materials.match(/key: (\[folder, rel, item\.turnId\]\.join\('\s*\\n'\))/)[1];
const exports = `return {state, fileKind, fileExt, baseFilter, searchFilter, kindMatches, filtering, searchKey, visibleItems,
  buildGroups, problemOf, relativeIn, versionInfo, versionKey: (folder, rel, item) => ${keyExpression}};`;
const asciiTrim = value => value.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+$/g, "");
const asciiLower = value => value.replace(/[A-Z]/g, ch => String.fromCharCode(ch.charCodeAt(0) + 32));
const active = status => status === "active";
const identity = value => value;

function instantiate(spec) {
  const source = spec ? types
    .replace("(name || '').split('.').pop()?.toLowerCase() || ''",
      "asciiLower((name || '').split('.').pop() || '')")
    .replace("KIND_BY_EXT[fileExt(name)] || 'other'",
      "Object.hasOwn(KIND_BY_EXT, fileExt(name)) ? KIND_BY_EXT[fileExt(name)] : 'other'")
    .replace("value.normalize('NFC').toLowerCase()", "asciiLower(value.normalize('NFC'))") : types;
  const body = spec ? materials.replaceAll("state.query.trim()", "asciiTrim(state.query)") : materials;
  return new Function("asciiTrim", "asciiLower", "active", "sessionRoot", "itemKey",
    `const state = {};\n${source}\n${body}\n${exports}`)
    (asciiTrim, asciiLower, active, identity, item => item.name);
}

const original = instantiate(false);
const spec = instantiate(true);
const kinds = ["", "attachment", "result", "image"];
const problems = ["", "preparing", "denied", "missing", "unsupported"];
const buckets = ["pending", "queue", "turn", "file"];
const vias = [undefined, "pending", "queue", "steer", "generated"];
const encode = value => Buffer.from(value, "utf8").toString("hex");
const item = ([name, kind]) => ({name, kind: kinds[kind + 1], path: name});
const bool = value => Number(value);
const codes = filter => [kinds.indexOf(filter.source), kinds.indexOf(filter.kind), filter.hideBroken];

function queryState(core, query, kind) {
  Object.assign(core.state, {query, kind: kinds[kind]});
}

function result(core, [op, ...args]) {
  switch (op) {
    case "filter": {
      const [query, kind] = args;
      queryState(core, query, kind);
      return [codes(core.baseFilter()), codes(core.searchFilter(query)),
        core.filtering(), encode(core.searchKey())];
    }
    case "types": {
      const [name] = args;
      const kind = core.fileKind(name);
      return [encode(core.fileExt(name)), encode(typeof kind === "string" ? kind : "<inherited>")];
    }
    case "kind": {
      const [kind, itemKind, name] = args;
      queryState(core, "", kind);
      return core.kindMatches(item([name, itemKind]));
    }
    case "visible": {
      const [query, kind, mode, base, found] = args;
      queryState(core, query, kind);
      const items = base.map(item);
      const foundItems = found.map(item);
      const data = {items};
      if (mode) data.found = {key: mode === 1 ? core.searchKey() : "stale", items: foundItems};
      const selected = core.filtering() && mode === 1 ? foundItems : items;
      return core.visibleItems(data).map(value => selected.indexOf(value));
    }
    case "bucket": {
      const [via, byFile] = args;
      queryState(core, "", 0);
      core.state.group = byFile ? "file" : "turn";
      return buckets.indexOf(core.buildGroups({}, [{name: "a", path: "a", via: vias[via]}])[0].kind);
    }
    case "last": {
      const [hasLast, filtering, hasGroup, lastActive] = args;
      queryState(core, filtering ? "x" : "", 0);
      core.state.group = "turn";
      const lastTurn = hasLast ? {id: "last", status: lastActive ? "active" : "done", prompt: "last fields"} : undefined;
      const items = hasGroup ? [{turnId: "last"}] : [];
      const group = core.buildGroups({lastTurn}, items)[0];
      return [Boolean(group && group.items.length === 0), group?.prompt === "last fields"];
    }
    case "shown": {
      // Isolate the exact ordered-turn predicate. buildGroups can synthesize only one empty turn.
      const [index, count] = args;
      const predicate = materials.match(/if \((index === 0 \|\| group\.items\.length)\) out\.push\(group\)/)[1];
      return Boolean(new Function("index", "group", `return ${predicate}`)(index, {items: {length: count}}));
    }
    case "problem": {
      const [code, available, note, kind, hasStatus, turnActive, name, size] = args;
      return problems.indexOf(core.problemOf({problem: [undefined, "denied", "missing"][code],
        available, note, kind: kinds[kind + 1], name, size,
        turnStatus: hasStatus ? (turnActive ? "active" : "done") : undefined}));
    }
    case "relative":
      return encode(core.relativeIn(...args));
    case "version": {
      const [kind, via, turnId, available, change] = args;
      return Boolean(core.versionInfo({kind: kinds[kind + 1], via: vias[via],
        turnId, available, change: [undefined, "added", "modified"][change], sessionId: "/r", path: "/r/a"}));
    }
    case "version_key":
      return encode(core.versionKey(args[0], args[1], {turnId: args[2]}));
    default:
      throw new Error(`Unknown operation ${op}`);
  }
}

function wire([op, ...args]) {
  switch (op) {
    case "visible": {
      const [query, kind, mode, base, found] = args;
      const current = (asciiTrim(query) !== "" || kind !== 0) && mode === 1;
      const items = current ? found : base;
      return [op, query.normalize("NFC"), kind, current, items.length,
        ...items.map(([name]) => name.normalize("NFC")), ...items.map(([, code]) => code)];
    }
    case "problem": {
      const [code, available, note, kind, hasStatus, turnActive, name, size] = args;
      return [op, code, available, Boolean(note), kind, hasStatus, turnActive, name, size !== null, size ?? 0];
    }
    case "version":
      return [op, args[0], args[1], Boolean(args[2]), args[3], args[4]];
    default:
      return [op, ...args];
  }
}

const fixtures = JSON.parse(fs.readFileSync(fixture, "utf8"));
const equal = (a, b) => JSON.stringify(a) === JSON.stringify(b);
if (outputs[0] === "--wire") {
  const lines = fixtures.map(row => wire(row).map((value, index) => {
    if (index === 0) return value;
    if (typeof value === "string") return encode(value) || "-";
    return typeof value === "boolean" ? bool(value) : value;
  }).join(" "));
  fs.writeFileSync(outputs[1], lines.join("\n") + "\n");
} else {
  const expected = fixtures.map(row => result(spec, row));
  const observed = fixtures.map(row => result(original, row));
  const known = expected.filter((value, index) => !equal(value, observed[index])).length;
  console.log(JSON.stringify(outputs.map(file => {
    const values = fs.readFileSync(file, "utf8").trimEnd().split("\n").map(JSON.parse);
    assert.equal(values.length, fixtures.length);
    const misses = values.flatMap((value, index) => equal(value, expected[index]) ? [] :
      [{fixture: fixtures[index], expected: expected[index], original: observed[index], got: value}]);
    return {differences: misses.length, known, examples: misses.slice(0, 8)};
  })));
}

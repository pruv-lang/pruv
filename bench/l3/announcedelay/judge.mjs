import { readFileSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { join } from "node:path";

const [sourcePath, output, ...results] = process.argv.slice(2);
const source = readFileSync(sourcePath, "utf8");
const constants = source.match(/^const (?:QUIET_MS|GAP_MS) = .*;$/gm);
const pinned = stripTypeScriptTypes(source.match(/^function announce\(.*?^}/ms)[0]);
const due = pinned.match(/^  const due = (.*);$/m)[1];
const floor = pinned.match(/^  current.timer = setTimeout\(flush, (.*)\);$/m)[1];
const clockDelay = Function("now", "firstAt", "wroteAt", `
  ${constants.join("\n")}
  const current = { firstAt, wroteAt };
  const due = ${due};
  return ${floor};
`);

const scenarios = [
  ["initial", [[10000, "say", "a"], [11000, "fire"]]],
  ["replacement", [[10000, "say", "a"], [14001, "say", "b"], [15000, "fire"]]],
  ["duplicate", [[10000, "say", "a"], [10600, "say", "a"], [11000, "fire"]]],
  ["reversion", [[10000, "say", "a"], [10600, "say", "shown"], [12000, "say", "b"]]],
  ["urgent", [[10000, "say", "a"], [10100, "urgent", "b"], [10200, "say", "c"],
    [15100, "fire"]]],
  ["turn", [[10000, "say", "a", "new-turn"], [10100, "say", "b", "new-turn"]]],
  ["disconnected", [[10000, "say", "a"], [11000, "disconnect"], [11000, "fire"],
    [12000, "connect"], [12000, "say", "b"]]],
  ["burst already expired", [[10000, "say", "a"], [15001, "say", "b"], [15001, "fire"]]],
  ["write after burst cap", [[20000, "urgent", "written"], [19000, "say", "a"],
    [23100, "say", "b"], [25000, "fire"]]],
  ["rollback", [[10000, "say", "a"], [9500, "say", "b"], [10500, "fire"]]],
];

function replay(body, externalDelay) {
  const triples = [];
  const traces = [];
  for (const [name, steps] of scenarios) {
    let now;
    let nextId = 1;
    const announcers = new Map();
    const timers = new Map();
    const trace = [];
    let text = "shown";
    const sr = {
      isConnected: true,
      get textContent() { return text; },
      set textContent(value) { trace.push(["write", now, value]); text = value; },
    };
    const announce = Function("announcers", "Date", "setTimeout", "clearTimeout", "externalDelay",
      constants.join("\n") + "\n" + body + "\nreturn announce")(
      announcers,
      { now: () => now },
      (callback, delay) => {
        const id = nextId++;
        const { firstAt, wroteAt } = announcers.get(name);
        triples.push([now, firstAt, wroteAt]);
        trace.push(["set", id, delay]);
        timers.set(id, callback);
        return id;
      },
      id => {
        if (!timers.delete(id)) throw new Error(`unknown timer ${id}`);
        trace.push(["clear", id]);
      },
      externalDelay,
    );
    for (const [at, action, value, turn] of steps) {
      now = at;
      if (action === "fire") {
        if (timers.size !== 1) throw new Error(`${name}: expected exactly one timer`);
        const [[id, callback]] = timers;
        timers.delete(id);
        callback();
      } else if (action === "connect" || action === "disconnect") {
        sr.isConnected = action === "connect";
      } else {
        announce(name, sr, value, action === "urgent", turn);
      }
      const entry = announcers.get(name);
      trace.push(["state", text, entry ? [entry.shown, entry.pending, entry.firstAt, entry.wroteAt] : null]);
    }
    traces.push([name, trace]);
  }
  return { triples, traces };
}

const oracle = replay(pinned);
const scenariosByName = new Map(oracle.traces);
function witness(name, event) {
  if (!scenariosByName.get(name).some(item => JSON.stringify(item) === JSON.stringify(event))) {
    throw new Error(`missing ${name} witness: ${event}`);
  }
}
witness("replacement", ["set", 2, 999]);
witness("replacement", ["clear", 1]);
witness("replacement", ["write", 15000, "b"]);
witness("duplicate", ["write", 11000, "a"]);
witness("reversion", ["clear", 1]);
witness("urgent", ["write", 10100, "b"]);
witness("disconnected", ["state", "shown", null]);
witness("burst already expired", ["set", 2, 0]);
witness("write after burst cap", ["set", 2, 1900]);
witness("rollback", ["set", 2, 1000]);

const limit = 10 ** 15;
const fixed = [
  [0, 0, 0], [10000, 10000, 0], [16000, 10000, 0],
  [limit, limit, limit], [-limit, -limit, -limit],
  [limit, -limit, -limit], [-limit, limit, limit],
];
for (const change of [-1, 0, 1]) {
  fixed.push([10000 + change, 6000, 0]);      // quiet vs. burst
  fixed.push([10000, 10000, 6000 + change]); // quiet vs. previous write
  fixed.push([13000, 9000, 9000 + change]);  // coincident quiet and burst vs. previous write
  fixed.push([14000, 9000, 9000 + change]);  // due vs. the zero floor
}
const seed = 28302;
let randomState = seed;
function random() {
  randomState ^= randomState << 13;
  randomState ^= randomState >>> 17;
  randomState ^= randomState << 5;
  return randomState >>> 0;
}
function timestamp() {
  return ((random() & 0xfffff) * 2 ** 32 + random()) % (2 * limit + 1) - limit;
}
const scalars = [...fixed, ...oracle.triples];
for (let i = 0; i < 20_000; i++) {
  const now = i % 2 ? timestamp() : random() % 100_000;
  const bounded = value => Math.max(-limit, Math.min(limit, value));
  const near = () => bounded(now + (random() % 18001) - 9000);
  scalars.push([now, i % 3 ? near() : timestamp(), i % 5 ? near() : timestamp()]);
}
const expected = scalars.map(row => clockDelay(...row));

if (!results.length) {
  writeFileSync(join(output, "input.txt"), scalars.map(row => row.join(" ")).join("\n") + "\n");
  writeFileSync(join(output, "expected.txt"), expected.join("\n") + "\n");
  const reset = pinned.replace("if (!current.timer) current.firstAt = now;", "current.firstAt = now;");
  const changed = replay(reset).traces;
  if (JSON.stringify(changed) === JSON.stringify(oracle.traces)) throw new Error("reset mutant survived");
  console.log(`Oracle: seed ${seed}; ${fixed.length} fixed, ${oracle.triples.length} host triples, 20000 generated, ${scenarios.length} full traces`);
  console.log("MUTANT reset-first killed: replacement timer and firstAt");
} else {
  const values = readFileSync(results[0], "utf8").trim().split("\n").map(Number);
  if (values.length !== expected.length) throw new Error("lane result count mismatch");
  let index = 0;
  const lane = pinned.replace(/^  const due = .*;\n/m, "")
    .replace(floor, "externalDelay(now, current.firstAt, current.wroteAt)");
  const actual = replay(lane, (...triple) => {
    if (triple.some((word, field) => word !== oracle.triples[index][field])) {
      throw new Error(`adapter called with different inputs at index ${index}`);
    }
    return values[fixed.length + index++];
  });
  if (index !== oracle.triples.length || JSON.stringify(actual) !== JSON.stringify(oracle)) {
    throw new Error("lane replay differs from the full pinned host trace");
  }
  console.log(`PASS host replay: ${scenarios.length} complete traces, ${index} delay calls`);
}

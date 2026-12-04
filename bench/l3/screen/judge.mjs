// LMAP-I output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one expected line per case on stdout.
// web/session-history.ts runs as written: run.py swaps only its import line for stubs of renderer/session-history
// (navCursor/navBase/navEnd/onNavPush/seekTo/setSeekDriver) and this file fakes window/history/location.
// screen/capture.ts is a DOM/WebCodecs window body with module state, so its decision lines are transcribed here
// with line citations (657ef63e) and use the TS number semantics (-Infinity for "never").
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);

// ---------------------------------------------------------------- web/session-history.ts (real code)
const nav = { cursor: 0, base: 0, end: 0, applied: 0, after: 0, seeks: [], driver: null };
globalThis.__lairNavStub = {
  navCursor: () => nav.cursor,
  navBase: () => nav.base,
  navEnd: () => nav.end,
  onNavPush: () => () => {},
  seekTo: target => { nav.seeks.push(target); nav.cursor = nav.after; return nav.applied; },
  setSeekDriver: d => { nav.driver = d; },
};
const listeners = new Map();
const calls = [];
globalThis.window = {
  addEventListener: (t, f) => listeners.set(t, f),
  removeEventListener: t => listeners.delete(t),
};
globalThis.location = { href: 'http://x/' };
let historyState = null;
globalThis.history = {
  get state() { return historyState; },
  replaceState: s => { historyState = s; calls.push('replace'); },
  pushState: s => { historyState = s; calls.push('push'); },
  go: d => calls.push(`go${d}`),
};
const { wireWebSessionHistory } = await import(pathToFileURL(join(lair, 'src/web/session-history.ts')).href);

function jsValue(v, mine) {
  switch (v.t) {
    case 'num': return v.v;
    case 'nan': return NaN;
    case 'inf': return v.neg ? -Infinity : Infinity;
    case 'neg0': return -0;
    case 'str': return v.v;
    case 'mine': return mine;
    case 'null': return null;
    case 'undef': return undefined;
    case 'bool': return v.v;
    case 'arr': return [];
    case 'obj': {
      const o = {};
      for (const [k, x] of Object.entries(v.f)) if (x.t !== 'absent') o[k] = jsValue(x, mine);
      return o;
    }
    default: throw new Error(`bad value ${JSON.stringify(v)}`);
  }
}

function history(c) {
  Object.assign(nav, { cursor: c.from, base: c.base, end: c.end, applied: c.applied, after: c.cursor, seeks: [], driver: null });
  calls.length = 0;
  historyState = { other: 1 };
  const release = wireWebSessionHistory();
  const mine = historyState.lairNav.epoch; // stampCurrent wrote this document's epoch
  calls.length = 0;
  let out;
  if (c.p === 'N') {
    listeners.get('popstate')({ state: jsValue(c.state, mine) });
    const seek = nav.seeks.length ? `seek=${nav.seeks[0]}` : 'seek=none';
    const act = calls.includes('replace') ? 'restamp' : calls.includes('go-1') ? 'back' : calls.includes('go1') ? 'forward' : 'stay';
    out = `${seek} ${act}`;
  } else {
    nav.driver(c.target);
    const go = calls.find(x => x.startsWith('go'));
    out = go ? go.slice(2) : '0';
  }
  release();
  return out;
}

// ---------------------------------------------------------------- screen/capture.ts (transcribed)
function capture(c) {
  const s = c.state;
  let credits = s[0], forceKey = !!s[1], needConfig = !!s[2], keyWait = !!s[3], lastKeyAt = s[4];
  let lastInputTs = s[5] ? s[6] : Number.NEGATIVE_INFINITY; // :121
  let shownTs = s[6]; // the int the port keeps in last_input_ts while has_input is false
  let lastStarved = s[7] ? s[8] : -Infinity; // :77
  let droppedDeltas = s[9], dropped = s[10];
  let codes = '';
  for (const op of c.ops) {
    if (op.op === 'K') {
      // onDoor 'keyframe' :241-252 (gen/epoch bookkeeping and tag reclaim are outside this decision)
      if (op.gen !== op.prev) lastInputTs = Number.NEGATIVE_INFINITY;
      credits = Math.max(0, op.credits);
      forceKey = true;
      if (op.config) needConfig = true;
      codes += 'K';
    } else if (op.op === 'R') {
      credits += Math.max(0, op.n); // :254
      codes += 'R';
    } else if (op.op === 'F') {
      // onFrame :496-545 with the encoder configured; now = performance.now()
      const { port, gen, tags, flushing, queue, ts, now } = op;
      if (!port || gen === 0 || credits - tags <= 0) {
        if (gen !== 0) lastStarved = now; // :512
        codes += 'n'; continue;
      }
      if (flushing) { codes += 'f'; continue; } // :521
      if (queue > 2) { codes += 'q'; continue; } // :522
      if (!(ts > lastInputTs)) { codes += 't'; continue; } // :525
      const interval = now - lastStarved < 5000 ? 10_000 : 2000; // :540
      const key = forceKey || now - lastKeyAt >= interval; // :541
      if (key) { forceKey = false; lastKeyAt = now; } // :542
      lastInputTs = ts; shownTs = ts; // :545
      codes += key ? 'k' : 'd';
    } else if (op.op === 'E') {
      // onEncoded :349-371; live = tag matches gen/epoch && port && gen !== 0 (:349)
      const { live, key, decoder } = op;
      if (!live) { codes += 'x'; continue; }
      if (keyWait && !key) { droppedDeltas++; codes += 'w'; continue; } // :352
      if (credits <= 0) { dropped++; forceKey = true; codes += 'c'; continue; } // :354
      let sent = 's';
      if (needConfig) { // :355-361
        if (!key || !decoder) { forceKey = true; codes += 'g'; continue; }
        needConfig = false;
        sent = 'S';
      }
      credits--; // :364
      codes += sent;
    } else {
      // :370-371 and onChunkSent :175
      if (op.sent) { if (op.key) keyWait = false; } else if (op.key) forceKey = true;
      codes += 'P';
    }
  }
  const b = x => (x ? 1 : 0);
  const hasInput = lastInputTs !== Number.NEGATIVE_INFINITY;
  const starved = lastStarved !== -Infinity;
  return `${codes} ${credits} ${b(forceKey)} ${b(needConfig)} ${b(keyWait)} ${lastKeyAt} ${b(hasInput)} ${hasInput ? lastInputTs : shownTs} `
    + `${b(starved)} ${starved ? lastStarved : s[8]} ${droppedDeltas} ${dropped}`;
}

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  if (c.p === 'C') out.push(capture(c));
  else if (c.p === 'N' || c.p === 'S') out.push(history(c));
  else throw new Error(`bad case ${c.p}`);
}
process.stdout.write(out.join('\n') + '\n');

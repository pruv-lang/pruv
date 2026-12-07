import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [pinPath, copy, casesPath] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(pinPath, 'utf8'));
for (const [path, ranges] of Object.entries(pin)) {
  const actual = readFileSync(join(copy, path), 'utf8').split(/\r?\n/);
  for (const [range, lines] of Object.entries(ranges)) {
    const [first, last] = range.split(':').map(Number);
    assert.equal(lines.length, last - first + 1);
    lines.forEach((line, offset) =>
      assert.equal(actual[first + offset - 1], line, `${path}:${first + offset}`));
  }
}

// The pinned TS lines run as they are (RATE_LIMIT, isStorableOrigin, and the closure functions from
// login-capture.ts); Electron, the vault and the other imports of the files are not loaded.
const capture = pin['src/desktop/browser/login-capture.ts'];
const vault = pin['src/desktop/browser/vault.ts'];
const strip = lines => lines.join('\n').replace(/^export /gm, '');
const clock = { now: 0 };
function build(UrlImpl) {
  return runInNewContext(stripTypeScriptTypes(`
  (() => {
    const deps = { changed() {} };
    ${strip(capture['18:18'])}
    ${strip(vault['98:106'])}
    ${strip(capture['207:243'])}
    return {concrete, ownOrigin, originsIn, syncOrigins, allowedRate, isStorableOrigin};
  })()
`), { URL: UrlImpl, Date: { now: () => clock.now }, Set, Map });
}
const oracle = build(URL);
// A host that says the reparse is (or is not) the same origin whatever the text: this reaches the
// empty / 'null' guards of concrete, which a real URL parse never lets through ('' and 'null' throw).
const forced = {
  1: build(class { constructor(text) { this.origin = text; } }),
  0: build(class { constructor() { throw new TypeError('Invalid URL'); } }),
};

// Host side: the one fact the port cannot compute, `new URL(origin).origin === origin`.
function sameOrigin(text) {
  try { return new URL(text).origin === text; } catch { return false; }
}

// A tab state whose contexts and frames carry the raw origin texts, one context per frame.
function stateOf(texts) {
  const contexts = new Map(texts.map((_, i) => [i, { frameId: 'f' + i }]));
  const frames = new Map(texts.map((text, i) => ['f' + i, { origin: text }]));
  return { contexts, frames, originsKey: '\u0000none', origins: [] };
}

// JS sort() compares UTF-16 units, the port compares bytes: for an ASCII origin they are the same order.
// Every storable origin comes out of URL.origin, so it is ASCII; this is asserted on every result.
function checkByteOrder(origins) {
  for (const origin of origins) assert.ok(/^[\x20-\x7e]*$/.test(origin), `non-ASCII origin ${origin}`);
  const byBytes = [...origins].sort((a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b)));
  assert.equal(JSON.stringify(origins), JSON.stringify(byBytes));
}

function judge({ op, args }) {
  switch (op) {
    case 'C': {
      const host = args.force === undefined ? oracle : forced[args.force];
      return { out: host.concrete(args.text) ? 1 : 0, same: args.force ?? sameOrigin(args.text) };
    }
    case 'W': {
      const host = args.force === undefined ? oracle : forced[args.force];
      return { out: host.ownOrigin(stateOf([args.text]), 'f0'), same: args.force ?? sameOrigin(args.text) };
    }
    case 'O': {
      const state = stateOf(args.texts);
      const origins = oracle.originsIn(state);
      checkByteOrder(origins);
      return { out: origins.join('|'), same: args.texts.map(sameOrigin) };
    }
    case 'S': {
      const state = stateOf(args.texts);
      oracle.syncOrigins('tab', state);
      // syncOrigins stores the key it built; an empty list gives the empty key.
      return { out: state.originsKey, same: args.texts.map(sameOrigin) };
    }
    case 'R': {
      const state = { rate: { at: args.at, count: args.count } };
      clock.now = args.now;
      const allowed = oracle.allowedRate(state);
      return { out: `${allowed ? 1 : 0},${state.rate.at},${state.rate.count}` };
    }
    default: throw new Error(op);
  }
}

for (const item of JSON.parse(readFileSync(casesPath, 'utf8'))) console.log(JSON.stringify(judge(item)));

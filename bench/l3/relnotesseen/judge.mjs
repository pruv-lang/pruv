// LMAP-CN output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>` line per case on stdout.
// run.py's lair copy holds lair.ts, the whole src/backend/release-notes-state.ts at f5eacd9d (asserted equal to the file;
// its `import type` line is erased by Node's type stripping, so nothing else is loaded).
// Encodings (harness.rs prints the same): text is hex (`-` for ''); `P` -> `1` / `0` for RELEASE_VERSION_PATTERN.test;
// `R` -> `<kind>|<seen hex>` (kind 0 `{}`, 1 seen only, 2 off only, 3 both; the judge rebuilds the object from the pair and
// asserts it equals readReleaseNotesSetting's result); `V` / `W` -> `N` or `S<seen hex>`, then `|` and 1 / 0 for showAfterUpdate.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hex = s => s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex');

// a stored value as run.py describes it: `t` its kind, for records the `seen` / `show` field descriptors
function field(d) {
  switch (d[0]) {
    case 'str': return unhex(d[1]);
    case 'num': return d[1];
    case 'bool': return d[1];
    case 'null': return null;
    case 'arr': return [];
    case 'obj': return {};
    case 'undef': return undefined;
    default: throw new Error('bad field ' + d);
  }
}
function value(v) {
  switch (v.t) {
    case 'undef': return undefined;
    case 'null': return null;
    case 'arr': return [v.seen ? field(v.seen) : 1];
    case 'str': return 'releaseNotes';
    case 'num': return 7;
    case 'bool': return false;
    case 'rec': {
      const r = {};
      if (v.seen) r.seen = field(v.seen);
      if (v.show) r.showAfterUpdate = field(v.show);
      if (v.extra) r.other = 1;
      return r;
    }
    default: throw new Error('bad value ' + v.t);
  }
}

function one(c) {
  switch (c.p) {
    case 'P': return m.RELEASE_VERSION_PATTERN.test(unhex(c.s)) ? '1' : '0';
    case 'R': {
      const r = m.readReleaseNotesSetting(value(c.v));
      const rn = r.releaseNotes;
      const kind = rn === undefined ? 0 : (rn.seen !== undefined ? 1 : 0) + (rn.showAfterUpdate === false ? 2 : 0);
      const seen = rn?.seen ?? '';
      const back = kind === 0 ? {} : { releaseNotes: { ...(kind & 1 ? { seen } : {}), ...(kind & 2 ? { showAfterUpdate: false } : {}) } };
      if (JSON.stringify(back) !== JSON.stringify(r)) throw new Error('result not a kind/seen pair: ' + JSON.stringify(r));
      return `${kind}|${hex(seen)}`;
    }
    case 'V': case 'W': {
      let v;
      if (c.has_value) {
        v = {};
        if (c.has_seen) v.seen = unhex(c.seen);
        if (c.set) v.showAfterUpdate = !!c.show;
      }
      const r = m.releaseNotesView(v);
      return `${r.seen === null ? 'N' : 'S' + hex(r.seen)}|${r.showAfterUpdate ? 1 : 0}`;
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(c)}\n`);

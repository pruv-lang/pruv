// LMAP-FK output judge. Usage: node judge.mjs <lair copy dir> <cases.txt> -> one `<ts>|<spec>` line per case.
// run.py's lair copy `lair.ts` holds a stub (not Lair lines: `type X = any` for the imported types and a fake
// `createHash` whose digest is the `sig` field of the hashed JSON when it has one, `O` + the ids joined by `/` for an
// array (the session order) and `X` otherwise), then the exact Lair lines (asserted against d4ba65e3, README "Pieces"):
// src/shared/turn-diff.ts l7, l9, l11, l17, l36, l39, l41 and src/backend/turn-diff.ts l9-202. Node strips the types and
// runs the lines as written. A case line is `<kind> <hex of a JSON text> <harness tokens..>`; the judge reads only the
// JSON (JSON.parse, as the wire does: a `__proto__` key is an own key).
// `K`                       -> the constants: known max, text max, sig length, record max, the snapshot field names,
//                              sessions max, known text max
// `D {state, known?, records?}` -> applyKnownDiff(state, known, records): `same` when the state comes back as is, else
//                              `t=<indexes of the turns sent>` then `/r-` (no recordDiff) or `/d<col>/c<col>` with
//                              <col> `*` (the array is the input one: not diffed) or `=<indexes sent>`
// `S {snap, known?}`        -> diffSnapshot(snap, known): `same`, else `s=<sessions sent>/om=<omitted field numbers
//                              0 engines 1 engine 2 worktrees>/so=<1 sessionOrder sent, 0 not>/` then `t-` (no turn
//                              diff) or the `D` text of the turn / record part
// Indexes are positions in the input array (`-` none). The spec column reruns the case with every `__proto__` written
// `__proto_x` (same length): checkedKnown's `table[key] = value` sets the prototype for that key instead of an entry, so
// TS always sends the turn with id `__proto__` (KD-1, README "Known differences"); the spec compares it like any key.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);
const FIELDS = ['engines', 'engine', 'worktrees'];

const idx = (arr, orig) => arr.map(x => orig.indexOf(x)).join(',') || '-';
const col = (order, arr, orig) => (order === undefined ? (arr === orig ? '*' : 'BAD') : '=' + idx(arr, orig));

function part(r, s0) {
  let o = `t=${idx(r.session.turns, s0.turns)}`;
  if (r.recordDiff === undefined) return o + '/r-';
  o += '/d' + col(r.recordDiff.delegationOrder, r.session.delegations, s0.delegations);
  o += '/c' + col(r.recordDiff.compactionOrder, r.session.compactions, s0.compactions);
  return o;
}

function one(kind, json) {
  if (kind === 'K') {
    return [m.TURN_DIFF_KNOWN_MAX, m.TURN_DIFF_TEXT_MAX, m.TURN_DIFF_SIG_LENGTH, m.RECORD_DIFF_KNOWN_MAX,
      m.SNAPSHOT_DIFF_FIELDS.join(','), m.SNAPSHOT_KNOWN_SESSIONS_MAX, m.SNAPSHOT_KNOWN_TEXT_MAX].join(';');
  }
  const c = JSON.parse(json);
  if (kind === 'D') {
    const r = m.applyKnownDiff(c.state, c.known, c.records);
    if (r === c.state) return 'same';
    return part(r, c.state.session);
  }
  if (kind === 'S') {
    const r = m.diffSnapshot(c.snap, c.known);
    if (r === c.snap) return 'same';
    const d = r.snapshotDiff;
    let o = `s=${idx(r.sessions, c.snap.sessions)}/om=${d.omitted.map(n => FIELDS.indexOf(n)).join(',') || '-'}`;
    o += `/so=${'sessionOrder' in d ? 1 : 0}/`;
    for (const n of FIELDS) {
      if ((n in r) === d.omitted.includes(n) && c.snap[n] !== undefined) return 'BAD field ' + n;
    }
    return o + (r.turnOrder === undefined ? 't-' : part(r, c.snap.session));
  }
  throw new Error('bad case ' + kind);
}

const cases = readFileSync(casesPath, 'utf8').split('\n').filter(Boolean);
const out = [];
for (const line of cases) {
  const [kind, hex] = line.split(' ');
  const json = hex === undefined ? '' : Buffer.from(hex, 'hex').toString('utf8');
  out.push(`${one(kind, json)}|${one(kind, json.replaceAll('__proto__', '__proto_x'))}`);
}
process.stdout.write(out.join('\n') + '\n');

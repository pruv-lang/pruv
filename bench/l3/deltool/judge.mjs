// LMAP-FM output judge. Usage: TZ=UTC node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds lair.ts: the exact source lines at d4ba65e3, asserted line by line (src/shared/contracts.ts
// 1085-1087, src/shared/delegation-write-limits.ts 4, src/backend/delegation/tool.ts 37-79) after a stub prelude for the
// two text imports `delegationMinutes` reads (`engineText` / `ENGINE_TEXT`: the message is the host's, the port gives a
// code). spec.ts is lair.ts with the port's rule (README KD-1): every `Date.parse` is `isoParse`, Date.parse only on the
// ISO forms of R-6k-1 and NaN on any other text. Node strips the types and runs the lines as written.
// `Date.now` is pinned to the case's `now`; `deadlineGuard` runs with a recording `setTimeout` (the delay it asks for is
// the decision; the timer itself is host plumbing).
// Encodings (harness.rs prints the same): C -> the four constants comma-joined; W -> minutes; Q -> the keep mask
// `target,role,mode code or -1,folder,timeoutMinutes` (the judge throws if a kept value is not the input); M -> ms or N
// (NaN); G -> the delay or -1 (no timer); D -> `minutes,error` (error 1 when the union has `error`).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const MODES = ['research', 'generate', 'write', 'check'];
const realNow = Date.now;
const realSetTimeout = globalThis.setTimeout;

// tagged JSON values (cases.json cannot hold undefined / NaN / Infinity / -0)
function val(t) {
  switch (t.t) {
    case 'u': return undefined;
    case 'n': return t.v === 'NaN' ? NaN : t.v === 'Inf' ? Infinity : t.v === '-Inf' ? -Infinity : t.v === '-0' ? -0 : t.v;
    case 'x': return t.v;
    default: throw new Error('bad value ' + JSON.stringify(t));
  }
}
// an object from tagged fields, absent keys left out
const obj = o => Object.fromEntries(Object.entries(o).filter(([, t]) => t.t !== 'u').map(([k, t]) => [k, val(t)]));

function one(m, c) {
  Date.now = () => c.now;
  try {
    switch (c.p) {
      case 'C': return [m.DELEGATION_TIMEOUT_DEFAULT, m.CHECK_TIMEOUT_DEFAULT, m.DELEGATION_TIMEOUT_MAX, m.WRITE_TIMEOUT_DEFAULT].join(',');
      case 'W': return String(m.workerMinutes(obj(c.item)));
      case 'Q': {
        const args = obj(c.args), given = obj(c.given);
        const r = m.requestedInput(args, given);
        const keys = Object.keys(r);
        for (const k of keys) if (!['target', 'role', 'mode', 'folder', 'timeoutMinutes'].includes(k)) throw new Error('key ' + k);
        if ('target' in r && r.target !== given.target) throw new Error('target value');
        if ('role' in r && r.role !== given.role) throw new Error('role value');
        if ('mode' in r && r.mode !== args.mode) throw new Error('mode value');
        if ('folder' in r && r.folder !== args.directory) throw new Error('folder value');
        if ('timeoutMinutes' in r && !Object.is(r.timeoutMinutes, args.timeoutMinutes)) throw new Error('timeout value');
        return ['target' in r ? 1 : 0, 'role' in r ? 1 : 0, 'mode' in r ? MODES.indexOf(r.mode) : -1, 'folder' in r ? 1 : 0,
          'timeoutMinutes' in r ? 1 : 0].join(',');
      }
      case 'M': {
        const v = m.remainingMs(obj(c.item));
        return Number.isNaN(v) ? 'N' : String(v);
      }
      case 'G': {
        let delay = -1;
        globalThis.setTimeout = (_f, ms) => { delay = ms; return { unref() {} }; };
        try { m.deadlineGuard(val(c.at)); } finally { globalThis.setTimeout = realSetTimeout; }
        return String(delay);
      }
      case 'D': {
        const r = m.delegationMinutes(c.mode, val(c.value), 'en');
        return `${r.minutes},${'error' in r ? 1 : 0}`;
      }
      default: throw new Error('bad case ' + c.p);
    }
  } finally { Date.now = realNow; }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${one(ts, c)}\t${one(spec, c)}\n`);
process.stdout.write(out.join(''));

// LMAP-BJ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>` line per case.
// run.py's lair copy holds lair.ts: the exact source lines at a82308fe (asserted line by line) of
// src/shared/delegation-types.ts (REPORT_MARKER, REPORT_VERSION, REPORT_END, REPORT_LIMITS) and
// src/backend/delegation/contract.ts (REPORT_OUTCOMES, MISSING_INVALID_CHARS, clip, stripFence, parseReport, runEndOf,
// judgeRun), plus a glue tail: `reportFrame` = parseReport's own lines 152..164 (the frame up to JSON.parse) closed
// by a return of the parse fields, and an export line. spec.ts = lair.ts with the port's rules (README KD-1: `trim()`
// is ASCII 9..13 and 32; KD-2: a clip that cuts a surrogate pair drops the high half). Node strips the types and runs
// the lines as written; node:crypto and the rest of the file are never loaded.
// Every P case also runs the whole parseReport and asserts the frame agrees with it (state, body; on parse the body
// is `kept` when the JSON is accepted and `whole` when it is not), so the frame cannot drift from the source.
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes (`-` when empty); a bool is 0 / 1.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hx = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const STATUS = ['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown'];
const ENDS = ['ok', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown', 'reap-failed'];
const STATES = ['structured', 'unstructured', 'empty', 'legacy'];
const OUTCOMES = [undefined, 'done', 'partial', 'blocked', 'empty', 'unstructured'];
const FRAME = { parse: 0, unstructured: 1, empty: 2 };

const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));

function one(m, c) {
  const w = c.split(' ');
  let bad = false;
  const well = s => { if (!s.isWellFormed()) bad = true; return s; };
  let out;
  switch (w[0]) {
    case 'P': { // the frame of parseReport(text, runId)
      const text = unhex(w[1]);
      const runId = unhex(w[2]);
      const f = m.reportFrame(text, runId);
      const state = FRAME[f.reportState];
      const pr = m.parseReport(text, runId);
      if (state !== 0) {
        if (pr.reportState !== f.reportState || pr.body !== f.body) throw new Error('frame != parseReport ' + c.slice(0, 80));
        out = [state, hx(well(f.body)), '-', '-', '-', '-'].join('|');
      } else {
        const want = pr.reportState === 'unstructured' ? f.body : f.kept;
        if (pr.body !== want) throw new Error('frame body != parseReport ' + c.slice(0, 80));
        out = [state, hx(well(f.body)), hx(well(f.json)), hx(well(f.before)), hx(well(f.tail)), hx(well(f.kept))].join('|');
      }
      break;
    }
    case 'S': out = hx(well(m.stripFence(unhex(w[1])))); break;
    case 'K': { // clip(value, max)
      const r = m.clip(unhex(w[1]), Number(w[2]));
      out = hx(well(r.text)) + '|' + (r.cut ? 1 : 0);
      break;
    }
    case 'O': { // REPORT_OUTCOMES.includes(s), as its index
      const s = unhex(w[1]);
      out = String(m.REPORT_OUTCOMES.includes(s) ? m.REPORT_OUTCOMES.indexOf(s) : -1);
      break;
    }
    case 'E': out = String(ENDS.indexOf(m.runEndOf(STATUS[Number(w[1])]))); break;
    case 'J': { // judgeRun(end, { reportState, report? })
      const [end, rs, has, ro, mc] = w.slice(1).map(Number);
      const parsed = { reportState: STATES[rs] };
      if (has) parsed.report = { outcome: ['done', 'partial', 'blocked'][ro], summary: '', missing: Array(mc).fill({ item: 'x', reason: '' }), evidence: [] };
      const r = m.judgeRun(ENDS[end], parsed);
      out = OUTCOMES.indexOf(r.outcome) + '|' + (r.contractMet ? 1 : 0);
      break;
    }
    case 'C': {
      const l = m.REPORT_LIMITS;
      out = [hx(m.REPORT_MARKER), hx(m.REPORT_VERSION), hx(m.REPORT_END), l.block, l.raw, l.summary, l.missingItems,
        l.missingChars, l.evidenceItems, l.evidenceChars].join('|');
      break;
    }
    default: throw new Error('bad case ' + w[0]);
  }
  return [out, bad];
}

const lines = cases.map(c => {
  const [a, badA] = one(ts, c);
  const [b, badB] = one(spec, c);
  // KD-2: clip cases whose TS and spec columns differ (a cut pair); KD-1: other differing cases (Unicode trim);
  // LS: a result holds a lone surrogate without a differing spec (no case should)
  const kd = a !== b ? (c[0] === 'K' ? 'KD2' : 'KD1') : (badA || badB) ? 'LS' : '-';
  return `${a}\t${b}\t${kd}`;
});
process.stdout.write(lines.join('\n') + '\n');

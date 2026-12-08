// LMAP-UH output judge. Usage: node judge.mjs <lair copy dir> <cases.json>  ->  one `<lair answer>` line per case.
// run.py's lair copy holds blocks_ts.ts = a stub preamble (wire, WireError, BOM) followed by the exact functions of Lair 18e452470
// src/backend/git-changes.ts (commitFailure, pushFailure, stripUserInfo, remoteFailureCode, gitFailure, gitProblem, chunked,
// chunkedPaths, decode, encodeLike, splitFields) and the exact lines of the readRepo quick check, the target checks, the glance head
// pick and the countOne line count inside small wrappers. The only edit is KD-2 below, applied to the answers.
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { readFileSync } from 'node:fs';

const [lair, casesPath] = process.argv.slice(2);
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const list = a => (a.length ? a.map(hx).join(',') : '_');
const m = await import(pathToFileURL(join(lair, 'blocks_ts.ts')).href);
// KD-2: a UTF-16 cut (`slice(-2000)`, `slice(0, 300)`) that splits a surrogate pair keeps the lone half in Lair (sent as U+FFFD);
// the port drops the half, so the judge drops it too.
const noLeadLow = s => s.replace(/^[\uDC00-\uDFFF]/, '');
const noTailHigh = s => s.replace(/[\uD800-\uDBFF]$/, '');
const tail = k => k.split('.').pop();
const ends = parts => { let at = 0; const e = parts.map(p => (at += p.length)); return e.length ? e.join(',') : '_'; };
const cap = s => s[0].toUpperCase() + s.slice(1);

function runCase(c) {
  const res = (t, e) => ({ code: 1, stdout: Buffer.alloc(0), stderr: e, overflow: false, timedOut: t });
  switch (c.k) {
    case 'C': { const r = m.commitFailure(res(c.t, c.e)); const w = tail(r.reasonI18n.key); return `C:${w === 'indexLock' ? 'IndexLock' : cap(w)}:${hx(r.output)}`; }
    case 'P': { const r = m.pushFailure(res(c.t, c.e), c.c); return `P:${cap(tail(r.reasonI18n.key))}:${hx(r.output)}:${hx(r.terminalCommand)}`; }
    case 'R': return m.remoteFailureCode(res(c.t, c.e));
    case 'F': { const r = m.gitFailure(c.code, c.e).gitFailure; return `F:${r.code}:${hx(noLeadLow(r.output))}`; }
    case 'G': {
      const e = m.gitProblem({ code: c.code, stdout: Buffer.alloc(0), stderr: c.e, overflow: false }, c.a, { detail: 'D', code: 'N' });
      const k = e.i18n.key;
      if (k === 'wireWork.git.indexLock') return 'I';
      if (k === 'wireWork.git.dubiousOwner') return 'D';
      if (k === 'D') return `T:${hx(noTailHigh(e.i18n.args.detail))}:${hx(noTailHigh(e.message))}`;
      return `N:${hx(e.message)}`;
    }
    case 'K': {
      const items = c.w.map((_, i) => i);
      return ends(m.chunked(items, c.size, i => c.w[i], c.max === 'inf' ? Infinity : c.max));
    }
    case 'H': return ends(m.chunkedPaths(c.p));
    case 'D': { const d = m.decode(Buffer.from(c.b, 'hex')); return d === undefined ? 'X' : d.eol; }
    case 'L': { const n = m.countOne(Buffer.from(c.b, 'hex')); return n === null ? 'X' : String(n); }
    case 'E': return 'x' + m.encodeLike(Buffer.from(c.b, 'hex'), c.t).toString('hex');
    case 'S': return list(m.splitFields(c.l, c.c));
    case 'Q': {
      const q = m.quickRepo({ code: c.code, stdout: Buffer.from(c.o, 'utf8'), stderr: '', overflow: false });
      return q === null ? 'X' : `Q:${hx(q.top)}:${hx(q.oid)}:${q.branch === null ? '-' : hx(q.branch)}`;
    }
    case 'T': return m.target({ top: '/top', head: true, folderRel: c.f }, c.p);
    case 'B': { const h = m.glance(Buffer.from(c.r, 'utf8')); return h === null ? '-' : hx(h); }
  }
  throw new Error('kind ' + c.k);
}

process.stdout.write(cases.map(runCase).join('\n') + '\n');

// LMAP-NT / LMAP-AAQ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds lair.ts and spec.ts: a small host prelude (posix isAbsolute / relative / sep, a settable
// process.platform), then the judged lines of src/backend/path-compare.ts (comparableForm, insideKey, withinPath) and
// src/backend/participant-view.ts (participantRelative, participantTurn, participantState), each range asserted by
// sha256 at the pinned Lair commit. spec.ts is lair.ts with the port's rules (README KD rows). Node strips the types and
// runs the lines as written. Output forms: harness.rs `case!`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hexList = h => h === '-' ? [] : h.split(',').map(k => unhex(k.length === 1 ? '-' : k.slice(1)));
// hex up to 64 UTF-8 bytes, else `#<bytes>:<FNV-1a 32 hex>` (harness.rs dig).
function dig(s) {
  const b = Buffer.from(s, 'utf8');
  if (b.length <= 64) return b.toString('hex');
  let h = 0x811c9dc5;
  for (const c of b) { h ^= c; h = Math.imul(h, 0x01000193) >>> 0; }
  return `#${b.length}:${h.toString(16).padStart(8, '0')}`;
}
const list = xs => xs.map(x => 'k' + dig(x)).join(',') || '-';

function one(m, c) {
  switch (c.p) {
    case 'R': {
      const r = m.participantRelative(hexList(c.roots), unhex(c.path));
      return r === undefined ? 'N' : 'S' + dig(r);
    }
    case 'K': {
      const paths = hexList(c.paths);
      const turn = { id: 't', prompt: '', status: 'done', reply: '', createdAt: 'c', resultFiles: paths.map(path => ({ path, source: 'x' })),
        changes: paths.map(path => ({ path, kind: 'edit' })) };
      const r = m.participantTurn(turn, hexList(c.roots));
      return list((r.resultFiles ?? []).map(f => f.path)) + '|' + list((r.changes ?? []).map(f => f.path));
    }
    case 'C': {
      const turns = Array.from({ length: c.n }, (_, i) => ({ id: 't' + i, prompt: '', status: 'done', reply: '', createdAt: 'c' }));
      const chosen = { id: 's', title: 'T', projectId: 'p', model: 'm', createdAt: 'c', updatedAt: 'u', turns };
      const r = m.participantState(chosen, c.limit, { projects: [{ id: 'p', path: '/w', realPath: '/w' }] });
      return r.session.turns.map(t => t.id).join(',') + '|' + (r.olderTurns ? r.olderTurns.ids.join(',') : '');
    }
    case 'E': {
      const chosen = c.chosen ? { id: 's', title: 'T', projectId: 'p', model: 'm', createdAt: 'c', updatedAt: 'u', turns: [] } : undefined;
      const projects = c.project ? [{ id: 'p', path: '/w', realPath: '/w' }] : [];
      return m.participantState(chosen, 5, { projects }).session === null ? 'E' : 'V';
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${one(ts, c)}\t${one(spec, c)}\n`);
process.stdout.write(out.join(''));

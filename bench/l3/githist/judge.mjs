// LMAP-AT / LMAP-ACK output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds lair.ts (the judged line ranges of src/backend/git-history.ts at dc75b4738, cut by number
// and asserted by sha256, after a two-line prelude for the WireError / wire imports the copy does not load, plus one
// export line) and spec.ts, which is lair.ts with the port's rules (README KD-1..KD-4 and LMAPAT-G1). Node strips the
// types and runs the lines as written.
// Encodings (harness.rs prints the same): text is hex UTF-8; a list is items joined by `,`.
//   N out cut   parseNameStatus -> P<paths>|O<oldPath ?? ''>|H<has oldPath 0/1>|K<kind codes>
//   R text      parseRefs       -> N<names>|K<kind codes>|H<head 0/1>
//   C text      records         -> C<pieces>
//   G text      configKey       -> G<hex>
//   T text      trackCounts     -> A<ahead>|B<behind>
//   U text      unquote         -> U<hex>, or `wait` (spec only: the bytes are not UTF-8, LMAPAT-G1)
//   F text      firstLine       -> F<hex>
//   P text      checkedPath     -> P<1 ok / 0 throws>
//   O text      checkedOid      -> O<1 ok / 0 throws>|<OID.test 1/0>
//   K -         the constants   -> FILES_MAX|OUTPUT_LIMIT|FS code|RS code
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const hx = s => Buffer.from(s, 'utf8').toString('hex');
const KINDS = ['modified', 'added', 'deleted', 'renamed'];
const REFS = ['branch', 'head', 'tag', 'remote'];
const code = (all, k) => { const i = all.indexOf(k); if (i < 0) throw new Error('kind ' + k); return i; };
const ok = f => { try { f(); return 1; } catch (e) { if (!(e instanceof Error)) throw e; return 0; } };

function one(m, c) {
  const t = c.t === undefined ? undefined : unhex(c.t);
  switch (c.p) {
    case 'N': {
      const r = m.parseNameStatus(t, c.cut);
      for (const f of r) {
        const keys = Object.keys(f).join();
        if (keys !== 'path,kind' && keys !== 'path,oldPath,kind') throw new Error('fields ' + keys);
        if (typeof f.path !== 'string' || (keys !== 'path,kind' && typeof f.oldPath !== 'string')) throw new Error('undefined field');
      }
      return `P${r.map(f => hx(f.path)).join(',')}|O${r.map(f => hx(f.oldPath ?? '')).join(',')}`
        + `|H${r.map(f => 'oldPath' in f ? 1 : 0).join(',')}|K${r.map(f => code(KINDS, f.kind)).join(',')}`;
    }
    case 'R': {
      const r = m.parseRefs(t);
      for (const x of r) {
        const keys = Object.keys(x).join();
        if (keys !== 'name,kind' && keys !== 'name,kind,head') throw new Error('fields ' + keys);
        if ('head' in x && x.head !== true) throw new Error('head');
      }
      return `N${r.map(x => hx(x.name)).join(',')}|K${r.map(x => code(REFS, x.kind)).join(',')}|H${r.map(x => x.head ? 1 : 0).join(',')}`;
    }
    case 'C': return 'C' + m.records(t).map(hx).join(',');
    case 'G': return 'G' + hx(m.configKey(t));
    case 'T': { const r = m.trackCounts(t); return `A${r.ahead}|B${r.behind}`; }
    case 'U': { const r = m.unquote(t); return r === m.WAIT ? 'wait' : 'U' + hx(r); }
    case 'F': return 'F' + hx(m.firstLine(t));
    case 'P': return 'P' + ok(() => { if (m.checkedPath(t) !== t) throw new Error('changed'); });
    case 'O': return 'O' + ok(() => { if (m.checkedOid(t) !== t) throw new Error('changed'); }) + '|' + (m.OID.test(t) ? 1 : 0);
    case 'K': return `${m.FILES_MAX}|${m.OUTPUT_LIMIT}|${m.FS.charCodeAt(0)}|${m.RS.charCodeAt(0)}|${m.FS.length}${m.RS.length}`;
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => `${one(ts, c)}\t${one(spec, c)}`);
process.stdout.write(lines.join('\n') + '\n');

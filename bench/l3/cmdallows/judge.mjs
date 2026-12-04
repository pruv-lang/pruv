// LMAP-AM output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts (the exact source lines at 657ef63e, asserted line by line: the three limits and the
// CommandAllow / CommandAllowList types of src/shared/requests/command-allows.ts, then src/backend/command-allows.ts
// lines 8-58 without the imports) and spec.ts, which is lair.ts with the port's rule (README KD-1: addCommandAllow's
// oldest `at` by UTF-8 bytes). Node strips the types and runs the lines as written.
// Encodings (harness.rs prints the same): text is hex; a list is `L` + items `;`-joined, an item `.id.engine.tool.
// command.cwd.at` (hex) + `:from` (0 absent, 1 'local', 2 'device'); findCommandAllow -> the item's index or -1;
// removeCommandAllow -> `<items>|<removed>`; commandAllowPage -> `<items>|<total>|<nextOffset or ->`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const hx = s => Buffer.from(s, 'utf8').toString('hex');
const FROM = [undefined, 'local', 'device'];
const code = f => f === undefined ? 0 : FROM.indexOf(f);

function allow(f) {
  const a = { id: unhex(f[0]), engine: unhex(f[1]), tool: unhex(f[2]), command: unhex(f[3]), cwd: unhex(f[4]), at: unhex(f[5]) };
  if (f[6]) a.from = FROM[f[6]];
  return a;
}
const key = k => ({ engine: unhex(k[0]), tool: unhex(k[1]), command: unhex(k[2]), cwd: unhex(k[3]) });
const show = l => 'L' + l.map(a => `.${hx(a.id)}.${hx(a.engine)}.${hx(a.tool)}.${hx(a.command)}.${hx(a.cwd)}.${hx(a.at)}:${code(a.from)}`).join(';');

// `offset: unknown` as the case wrote it: `u` undefined, `null`, `s:<text>` a string, `b:<bool>`, `n:<Number(text)>`.
function offset(o) {
  if (o === 'u') return undefined;
  if (o === 'null') return null;
  if (o.startsWith('s:')) return o.slice(2);
  if (o.startsWith('b:')) return o === 'b:true';
  return Number(o.slice(2));
}

function one(m, c) {
  const list = c.undef ? undefined : (c.list ?? []).map(allow);
  const before = JSON.stringify(list);
  let out;
  switch (c.p) {
    case 'K': out = String(m.sameCommandAllowKey(key(c.a), key(c.b))); break;
    case 'R': out = String(m.repeatableCommand(unhex(c.s), unhex(c.o))); break;
    case 'F': { const f = m.findCommandAllow(list, key(c.k)); out = String(f === undefined ? -1 : list.indexOf(f)); break; }
    case 'A': out = show(m.addCommandAllow(list, allow(c.next))); break;
    case 'X': { const r = m.removeCommandAllow(list, unhex(c.id)); out = `${show(r.items)}|${r.removed}`; break; }
    case 'G': {
      const r = m.commandAllowPage(list, offset(c.off));
      out = `${show(r.items)}|${r.total}|${'nextOffset' in r ? r.nextOffset : '-'}`;
      break;
    }
    default: throw new Error('bad case ' + c.p);
  }
  // every function leaves its argument list as it was (the port takes it borrowed)
  if (JSON.stringify(list) !== before) throw new Error('argument list changed: ' + JSON.stringify(c));
  return out;
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => `${one(ts, c)}\t${one(spec, c)}`);
process.stdout.write(lines.join('\n') + '\n');

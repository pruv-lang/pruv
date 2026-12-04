// LMAP-BB output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts (the exact source lines at 5a1b2e62 of src/backend/system-resources/processes.ts,
// asserted line by line, plus one appended line exporting MONTHS and TICKS_AT_EPOCH) and spec.ts, which is lair.ts with
// the port's rules (README KD-1 / KD-3 / KD-4 / KD-5). Node strips the types and runs the lines as written.
// Encodings (harness.rs prints the same): texts are hex; numbers print exactly (BigInt); cpu prints `NaN` or the f64
// bits in hex; `-` is null. `M` -> months `,` | ticks; `N` -> hex; `S` -> pid|ppid|pgid|cpu|memory|startText;
// `W` -> pid|ppid|cpu|memory|start (pgid 0 and startText '' asserted); `T` -> `-` or start,ticks; `I` -> keys|ends|rows;
// `U` -> row indices.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const textOf = t => t === '-' ? '' : t.split(',').map(c => { const [h, k] = c.split('*'); return unhex(h).repeat(Number(k)); }).join('');
const int = x => Number.isInteger(x) ? BigInt(x).toString() : 'X' + String(x);
const ints = v => v.map(int).join(',');
const bits = x => { if (Number.isNaN(x)) return 'NaN'; const b = Buffer.alloc(8); b.writeDoubleBE(x); return b.toString('hex'); };

function one(m, c) {
  switch (c.p) {
    case 'M': return `${m.MONTHS.join(',')}|${int(m.TICKS_AT_EPOCH)}`;
    case 'N': return hex(m.normalizeStart(textOf(c.text)));
    case 'S': {
      const r = m.parsePs(textOf(c.text));
      return [ints(r.map(x => x.pid)), ints(r.map(x => x.ppid)), ints(r.map(x => x.pgid)), r.map(x => bits(x.cpu)).join(','),
        ints(r.map(x => x.memory)), r.map(x => hex(x.startText)).join(',')].join('|');
    }
    case 'W': {
      const r = m.parseWindowsProcesses(textOf(c.text));
      if (r.some(x => x.pgid !== 0 || x.startText !== '')) throw new Error('windows row pgid/startText');
      return [ints(r.map(x => x.pid)), ints(r.map(x => x.ppid)), r.map(x => x.cpu === null ? '-' : int(x.cpu)).join(','),
        ints(r.map(x => x.memory)), r.map(x => x.start === null ? '-' : int(x.start)).join(',')].join('|');
    }
    case 'T': {
      const r = m.parseProcStat(textOf(c.text));
      return r === null ? '-' : `${int(r.start)},${int(r.ticks)}`;
    }
    case 'I': {
      const rows = c.pids.map((pid, i) => ({ pid, ppid: c.ppids[i], i }));
      const index = m.childIndex(rows);
      const keys = [...index.keys()];
      const ends = [];
      const flat = [];
      for (const list of index.values()) { for (const row of list) flat.push(row.i); ends.push(flat.length); }
      return `${ints(keys)}|${ints(ends)}|${ints(flat)}`;
    }
    case 'U': {
      const rows = c.pids.map((pid, i) => ({ pid, ppid: c.ppids[i], start: c.has[i] ? c.starts[i] : null, i }));
      const byPid = new Map(rows.map(row => [row.pid, row]));
      return ints(m.subtreeOf(c.root, byPid, m.childIndex(rows)).map(row => row.i));
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(ts, c)}\t${one(spec, c)}\n`);

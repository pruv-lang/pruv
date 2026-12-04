// LMAP-BA output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one line per case on stdout:
// `<lair>\t<kd1>\t<kd2>\t<kd3>\t<spec>`. run.py's lair copy holds lair.ts (the exact source lines at 5a1b2e62, asserted
// line by line: gpu-nvidia.ts 5, 10-57, gpu-mac.ts 5-18, gpu-amd.ts 40-62, plus one appended export line for the
// private pieces) and one copy per known difference: kd1.ts (ASCII `trim()` / `\s`), kd2.ts (own UNIT keys only),
// kd3.ts (`Number(\d+)` saturating at 2^53), spec.ts (all three, what the port must print). Node strips the types and
// runs the lines as written.
// Encodings (harness.rs prints the same): text is hex, `-` is null. `G` / `I` -> rows `;`-joined, a row
// `<name hex>|<busy>|<used>|<total>` (vendor, unified and the ioreg memoryTotal are asserted here, not printed);
// `A` -> rows `<pid>|<name hex>|<memory>`; `F` -> `-` or `<key hex>|<vram>`; `X` -> xmlText hex; `M` -> mib;
// `S` -> sizeOf; `P` -> clampPercent; `C` -> MIB and the UNIT own values of fixed keys (0 when not an own key).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [await load('lair.ts'), await load('kd1.ts'), await load('kd2.ts'), await load('kd3.ts'), await load('spec.ts')];

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const num = v => v === null ? '-' : String(v);
export const UNIT_KEYS = ['', 'B', 'KiB', 'MiB', 'GiB', 'b', 'kib', 'KB', 'TiB', 'constructor', 'toString', '__proto__'];

function gpus(rows, vendor, unified, ioreg) {
  return rows.map(r => {
    if (r.vendor !== vendor || r.unified !== unified || (ioreg && r.memoryTotal !== null)) throw new Error('fixed field ' + JSON.stringify(r));
    return `${hex(r.name)}|${num(r.busyPercent)}|${num(r.memoryUsed)}|${num(r.memoryTotal)}`;
  }).join(';');
}

function one(m, c) {
  switch (c.p) {
    case 'G': return gpus(m.parseNvidiaGpus(unhex(c.t)), 'nvidia', false, false);
    case 'I': return gpus(m.parseIoreg(unhex(c.t)), 'apple', true, true);
    case 'A': return m.parseNvidiaApps(unhex(c.t)).map(a => `${a.pid}|${hex(a.name)}|${num(a.memory)}`).join(';');
    case 'F': { const r = m.parseFdinfo(unhex(c.t)); return r === null ? '-' : `${hex(r.key)}|${r.vram}`; }
    case 'X': return hex(m.xmlText(unhex(c.t)));
    case 'M': return num(m.mib(unhex(c.t)));
    case 'S': return num(m.sizeOf(c.has ? unhex(c.t) : undefined));
    case 'P': return String(m.clampPercent(c.v));
    case 'C': return [m.MIB, ...UNIT_KEYS.map(k => Object.hasOwn(m.UNIT, k) ? m.UNIT[k] : 0)].join(',');
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(mods.map(m => one(m, c)).join('\t') + '\n');

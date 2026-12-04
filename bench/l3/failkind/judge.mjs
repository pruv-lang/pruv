// LMAP-BK output judge. Usage: node judge.mjs <lair copy dir> <cases.txt> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds grok.ts, agy.ts, claude.ts (the exact source lines at a82308fe, asserted line by line by
// number and hash: src/backend/grok-acp.ts 59-61, 65-66, 68-71, 82-88, 90-93, 118-130; agy-engine.ts 25, 27, 29, 34-43,
// 55-64, 66-76, 78-83; claude-cli.ts 194-204, 206-209) plus one export line each, and the *.spec.ts copies with the
// port's rules (README KD-1..KD-3). failureOf / causeOf live in two files, so each file is its own module.
// Node strips the types and runs the lines as written. Case lines and output forms: harness.rs `case`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = { grok: await load('grok.mts'), agy: await load('agy.mts'), claude: await load('claude.mts') };
const spec = { grok: await load('grok.spec.mts'), agy: await load('agy.spec.mts'), claude: await load('claude.spec.mts') };

const FAIL = { 'usage-limit': 0, 'context-window': 1, 'retry-later': 2, auth: 3, other: 6 };
const KIND = { reasoning: 1, plan: 2, command: 3, 'file-change': 4, tool: 5, 'web-search': 6, image: 7, agent: 8 };
const ACT = { read: 0, search: 1, list: 2 };
const STATE = { 'login-required': 0, unknown: 1, ready: 2 };
const code = (table, v) => { if (!Object.hasOwn(table, v)) throw new Error('unmapped ' + v); return String(table[v]); };
const cause = v => v === undefined ? '-1' : v === 'overloaded' ? '0' : (() => { throw new Error('cause ' + v); })();
const unhex = h => Buffer.from(h, 'hex').toString('utf8');
// runs `<hex>*<count>` joined by `+`, `-` for empty (harness.rs text_of)
const textOf = t => t === '-' ? '' : t.split('+').map(c => { const [h, k] = c.split('*'); return unhex(h).repeat(Number(k)); }).join('');
const ints = w => w === '-' ? [] : w.split(',').map(Number);
// hex up to 64 UTF-8 bytes, else `#<bytes>:<FNV-1a 32 hex>` (harness.rs dig). A lone surrogate encodes as EF BF BD.
function dig(s) {
  const b = Buffer.from(s, 'utf8');
  if (b.length <= 64) return b.toString('hex');
  let h = 0x811c9dc5;
  for (const c of b) { h ^= c; h = Math.imul(h, 0x01000193) >>> 0; }
  return `#${b.length}:${h.toString(16).padStart(8, '0')}`;
}
const b = x => x ? '1' : '0';
const big = n => BigInt(n).toString();   // a TS number past 2^53 as its exact value (KD-3)

function one(m, w) {
  const t = i => textOf(w[i]);
  switch (w[0]) {
    case 'CL': { const r = m.grok.clip(t(1), Number(w[2])); return `${b(r.truncated)}|${dig(r.value)}`; }
    case 'LN': return String(m.grok.lines(t(1)));
    case 'PT': { const r = m.grok.plainTitle(w[1] === '1' ? t(2) : undefined); return r === undefined ? 'N' : `S${dig(r)}`; }
    case 'GF': return code(FAIL, m.grok.failureOf(t(1)));
    case 'GC': return cause(m.grok.causeOf(t(1)));
    case 'AK': {
      const r = m.grok.activityKind(w[1] === '1' ? t(2) : undefined, w[3] === '1' ? t(4) : undefined, w[5] === '1');
      return `${code(KIND, r.kind)}|${r.action === undefined ? '-1' : code(ACT, r.action)}`;
    }
    case 'MO': return b(m.agy.MODEL.test(t(1)));
    case 'NS': return b(m.agy.NOT_SIGNED_IN.test(t(1)));
    case 'LC': return b(m.agy.LOST_CONVERSATION.test(t(1)));
    case 'AF': return code(FAIL, m.agy.failureOf(t(1)));
    case 'AC': return cause(m.agy.causeOf(t(1)));
    case 'PV': { const r = m.agy.parseVersion(t(1)); return r ? `1|${r.map(big).join('|')}` : '0|0|0|0'; }
    case 'OL': return b(m.agy.older(ints(w[1]), ints(w[2])));
    case 'PM': {
      const r = m.agy.parseModels(t(1));
      return `${r.map(x => dig(x.id)).join(',')}|${r.map(x => dig(x.label)).join(',')}`;
    }
    case 'MS': {
      const r = m.agy.agyModelsVerdict({ code: w[1] === '1' ? Number(w[2]) : null, stdout: t(3), stderr: t(4) });
      return code(STATE, r.state);
    }
    case 'CK': return code(FAIL, m.claude.failureKind(w[1] === '1' ? t(2) : undefined, t(3), w[4] === '1'));
    case 'CC': return cause(m.claude.failureCause(w[1] === '1' ? t(2) : undefined, t(3)));
    default: throw new Error('bad case ' + w[0]);
  }
}

const out = [];
for (const line of readFileSync(casesPath, 'utf8').split('\n')) {
  if (!line) continue;
  const w = line.split(' ');
  out.push(`${one(ts, w)}\t${one(spec, w)}\n`);
}
process.stdout.write(out.join(''));

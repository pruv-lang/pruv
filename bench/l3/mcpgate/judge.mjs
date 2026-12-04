// LMAP-AU output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts (the exact source lines at b90b6c53, asserted line by line: src/shared/mcp-mention.ts
// lines 6-12 and src/backend/mcp-gateway.ts lines 12-67 and 155-159, plus one appended line exporting firstLineOf) and
// spec.ts, which is lair.ts with the port's rules (README KD-1 ASCII `trim()`, KD-2 ASCII `toLowerCase()`, KD-3 a cut
// surrogate pair is left out). Node strips the types and runs the lines as written.
// Encodings (harness.rs prints the same): text is hex (`-` empty); `C` -> the three constants `,`-joined; `P` ->
// `<count>|<ids ,-joined>`; `M` -> the matched candidate's index or -1; `G` -> reason code (-1 undefined, then the
// GatewayReason order disabled 0, engine-off 1, chat-off 2, out-of-scope 3, not-found 4); `F` -> the line as UTF-8 hex
// (a lone surrogate becomes EF BF BD).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
// chunks `<hex>*<count>` joined by `,` (harness.rs text_of)
const textOf = t => t === '-' ? '' : t.split(',').map(c => { const [h, k] = c.split('*'); return unhex(h).repeat(Number(k)); }).join('');
// McpEngineSet keys by engine code (ENGINE_IDS order without agy)
const ENGINES = ['codex', 'claude', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];
const REASONS = ['disabled', 'engine-off', 'chat-off', 'out-of-scope', 'not-found'];

function one(m, c) {
  switch (c.p) {
    case 'C': return [m.GATEWAY_NAME_LIMIT, m.GATEWAY_DESCRIPTION_CHARS, m.GATEWAY_TOOL_LIMIT].join(',');
    case 'P': {
      const r = m.pinnedServerIds(textOf(c.prompt));
      return `${r.length}|${r.join(',')}`;
    }
    case 'M': {
      const cands = c.cands.map(([id, label]) => ({ id: unhex(id), label: unhex(label), slug: '' }));
      const all = c.all.map(([id, label, slug]) => ({ id: unhex(id), label: unhex(label), slug: unhex(slug) }));
      const r = m.matchServer(unhex(c.ref), cands, all);
      return String(r === undefined ? -1 : cands.indexOf(r));
    }
    case 'G': {
      const server = !c.has ? undefined : {
        id: unhex(c.id), enabled: !!c.enabled, engines: Object.fromEntries(ENGINES.map((e, k) => [e, !!c.engines[k]])),
        scope: c.scope ? { kind: 'project', projectId: unhex(c.sp) } : { kind: 'all' },
      };
      const where = { engine: ENGINES[c.engine], mcpOff: c.off.map(unhex), projectId: c.hasProject ? unhex(c.project) : undefined };
      const r = m.gatewayReason(server, where);
      return String(r === undefined ? -1 : REASONS.indexOf(r));
    }
    case 'F': return hex(m.firstLineOf(textOf(c.text)));
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(ts, c)}\t${one(spec, c)}\n`);

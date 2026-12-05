// LMAP-EZ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds mcp.ts: Lair 67a8cfa4 src/backend/transfer/mcp.ts with its import lines replaced (README.md
// "Judge copy": `import type` lines dropped, MCP_ENGINE_IDS / copyTitle / projectOfScope written in from their Lair
// sources, readMcpServers = identity over already-read rows) and one export line for hasSecretArg / sameKey /
// definitionOf. spec.ts is the same text with the KD-1..4 rules swapped in (README.md "Intent / bug / accident").
// Texts go out as `x` + UTF-8 hex, lists as `_` (empty) or comma-joined.
//
//   C copyTitle                       -> hex
//   T copyServerLabel                 -> hex
//   H hasSecretArg                    -> 1 / 0
//   M commandFound: every probed path with isExecutable always false, then commandFound with isExecutable = exists
//                                     -> `<probed paths>|<1/0>`
//   D definitionOf(...).engines       -> mask (bit k = MCP_ENGINE_IDS[k] is true)
//   P collectMcp                      -> `<kept labels>|<excluded labels>|<needsValue lines>` or `e1` / `e2`
//   V validateMcp                     -> 1 ok / 0 thrown
//   K sameKey(a, scope a) === sameKey(b, scope b) -> 1 / 0
//   X previewMcp                      -> per item `<state 0 new / 1 identical / 2 same-name>:<copyTitle hex>:<warning 1/0>`
//   A applyMcp (mcpSave throws for the `fail` items) -> `<counts create,copy,skip,overwrite,append>|<per item n/i/e>`
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [await load('mcp.ts'), await load('spec.ts')];
const hex = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const lst = v => v.length ? v.join(',') : '_';
const STATE = { new: 0, identical: 1, 'same-name': 2 };
const CHOICE = [undefined, 'create', 'copy', 'skip', 'overwrite', 'append', 'other'];
const lang = en => en ? 'en' : 'ko';

// one server row (README.md "Entries"): stdio or http, engines object, env / header names
function config(s, i) {
  return {
    id: s.id ?? `id${i}`, label: s.label, slug: s.slug,
    transport: s.http ? { kind: 'http', url: s.target } : { kind: 'stdio', command: s.target, args: s.args },
    engines: s.engines, defaultPolicy: s.policy, ...(s.cw === undefined ? {} : { confirmWrites: s.cw }),
    scope: s.project === undefined ? { kind: 'all' } : { kind: 'project', projectId: s.project },
    env: s.env.map(name => ({ name, secret: true })), headers: s.head.map(name => ({ name, secret: true })),
  };
}
function manifestRow(s) {
  return {
    label: s.label, slug: s.slug,
    transport: s.http ? { kind: 'http', url: s.target } : { kind: 'stdio', command: s.target, args: s.args },
    engines: s.engines, defaultPolicy: s.policy, ...(s.cw === undefined ? {} : { confirmWrites: s.cw }),
    ...(s.projectName === undefined ? {} : { projectName: s.projectName }), env: s.env, headers: s.head,
  };
}
const probe = c => ({ platform: c.win ? 'win32' : 'linux', path: c.path, pathext: c.pathext, isExecutable: p => c.exists.includes(p) });

function run(m, c) {
  if (c.p === 'C') return hex(m.copyTitle(c.title, c.computer, lang(c.en)));
  if (c.p === 'T') return hex(m.copyServerLabel(c.label, c.computer, lang(c.en), new Set(c.taken)));
  if (c.p === 'H') return m.hasSecretArg(c.args) ? '1' : '0';
  if (c.p === 'M') {
    const seen = [];
    m.commandFound(c.command, { ...probe(c), isExecutable: p => { seen.push(p); return false; } });
    return lst(seen.map(hex)) + '|' + (m.commandFound(c.command, probe(c)) ? '1' : '0');
  }
  if (c.p === 'D') {
    const e = m.definitionOf(config({ label: 'l', slug: 's', http: true, target: 'u', engines: c.engines, policy: 'ask', env: [], head: [] }, 0), undefined).engines;
    return String(m.MCP_ENGINE_IDS.reduce((a, k, i) => a + (e[k] === true ? 1 << i : 0), 0));
  }
  if (c.p === 'P') {
    try {
      const r = m.collectMcp({ servers: () => c.servers.map(config), projects: () => c.projects }, { kind: 'mcp', ids: c.sel });
      return [lst(r.servers.map(s => hex(s.label))), lst(r.excluded.map(x => hex(x.path))), lst(r.needsValue.map(hex))].join('|');
    } catch (e) {
      if (e.message === 'transfer-missing-server') return 'e1';
      if (e.message === 'transfer-invalid-mcp') return 'e2';
      throw e;
    }
  }
  if (c.p === 'V') {
    try { m.validateMcp(c.labels.map((label, i) => ({ label, slug: c.slugs[i] }))); return '1'; } catch (e) {
      if (e.message !== 'transfer-invalid-mcp') throw e;
      return '0';
    }
  }
  if (c.p === 'K') return m.sameKey(manifestRow(c.a), c.sa) === m.sameKey(manifestRow(c.b), c.sb) ? '1' : '0';
  if (c.p === 'X') {
    const manifest = { source: { computerName: c.computer, sentAt: 0 }, mcp: c.manifest.map(manifestRow) };
    const items = m.previewMcp({ servers: () => c.local.map(config), projects: () => c.projects }, manifest, lang(c.en), probe(c));
    return lst(items.map(x => `${STATE[x.state]}:${hex(x.copyTitle)}:${x.warning === 'command-missing' ? 1 : 0}`));
  }
  if (c.p === 'A') {
    const mcp = c.def.map((_, i) => manifestRow({ label: `s${i}`, slug: `s${i}`, http: true, target: 'u', engines: {}, policy: 'ask', env: [], head: [] }));
    const items = c.def.map((d, i) => ({ key: `mcp:${i}`, defaultChoice: CHOICE[d], copyTitle: `c${i}` }));
    const selected = new Map();
    c.sel.forEach((s, i) => { if (s) selected.set(`mcp:${i}`, CHOICE[s]); });
    let at = -1;
    const mcpSave = save => { at = Number(save.label.slice(1)); if (c.fail[at]) throw new Error('save'); };
    const r = m.applyMcp({ manifest: { mcp }, items, selected, deps: { projects: () => [], mcp: { mcpSave } } });
    const k = r.counts;
    return [k.create, k.copy, k.skip, k.overwrite, k.append].join(',') + '|' +
      (r.items.map(x => x.errorCode ? 'e' : x.localId ? 'i' : 'n').join('') || '_');
  }
  throw new Error('bad case ' + c.p);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => mods.map(m => run(m, c)).join('\t')).join('\n') + '\n');

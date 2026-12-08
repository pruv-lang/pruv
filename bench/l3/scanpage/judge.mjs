// LMAP-UI output judge. Usage: node judge.mjs <lair copy dir> <cases.json>  ->  one `<lair answer>` line per case.
// run.py's lair copy holds blocks_ts.ts = a stub preamble (posix path, stat / readGitInfo / homedir / importSources stand-ins, type
// stubs) followed by the exact lines of Lair 18e452470: isRecord / keyOf (checkup-io.ts), MCP_SOURCES (mcp-types.ts), the codex
// files line of ENGINE_RULE_FILES, and from work-scan.ts / work-checkup.ts the functions named in run.py. The only edit is the
// ScanBudget constructor (TS parameter properties spelled out; Node strips types only). Answers use harness.rs's text forms.
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { readFileSync } from 'node:fs';

const [lair, casesPath] = process.argv.slice(2);
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const hexlist = a => (a.length ? a.map(hx).join(',') : '_');
const nums = a => (a.length ? a.join(',') : '_');
const b = x => (x ? '1' : '0');
const m = await import(pathToFileURL(join(lair, 'blocks_ts.ts')).href);
const OTHERS = ['temporary', 'missing', 'automated', 'unknown'];
const ENGINES = ['claude', 'codex', 'grok', 'opencode', 'qwen'];
const STATES = ['reads', 'default', 'shadowed', 'unknown', 'unread'];
const WALKS = ['root', 'git', 'folder'];
const PROBS = ['broken', 'too-large'];
const g = globalThis;
const tick = () => new Promise(done => setImmediate(done));
const line = o => ({ id: '1', folder: '/a', engines: new Map(), lair: 1, human: 1, ...o });

// a ScanBudget with the case's left / timeUp / gate; the fake gate records whether open() woke a waiter
function budget(c, log) {
  const sb = new m.ScanBudget(new AbortController().signal, () => log.paused++, () => log.resumed++);
  sb.left = c.left;
  sb.timeUp = c.t;
  if (c.g) sb.gate = { promise: new Promise(() => {}), open: () => log.woke++ };
  return sb;
}

async function runCase(c) {
  switch (c.k) {
    case 'B': {
      const log = { paused: 0, resumed: 0, woke: 0 };
      const sb = budget(c, log);
      let settled = false;
      sb.spend(c.count).then(() => { settled = true; }, () => { settled = true; });
      await tick();
      return `S:${sb.left}:${b(sb.timeUp)}:${b(sb.gate)}:${b(!settled)}:${b(log.paused > 0)}`;
    }
    case 'N': case 'E': {
      const log = { paused: 0, resumed: 0, woke: 0 };
      const sb = budget(c, log);
      if (c.k === 'N') sb.renew(); else sb.release();
      const out = `O:${sb.left}:${b(sb.timeUp)}:${b(sb.gate)}:${b(log.woke > 0)}`;
      sb.disarm();
      return out;
    }
    case 'I': return b(m.insideRoot(c.root, c.path));
    case 'T': { g.__present = true; const r = await m.inspectFolder(c.path, c.roots); return b(r.other === 'temporary'); }
    case 'O': { g.__present = c.p; const r = await m.inspectFolder(c.a ? '/x/y' : 'x/y', c.t ? ['/x'] : []); return r.other ?? '-'; }
    case 'W': return m.toRow(line({ other: c.o === null ? undefined : OTHERS[c.o], lair: c.lair, human: c.human })).other ?? '-';
    case 'M': return hx(m.toRow(line({ folder: c.f })).name);
    case 'A': {
      const l = { engines: new Map(c.slots.map(([e, count, approx]) => [ENGINES[e], { count, approx }])), lair: c.lair, human: c.human, lastMs: c.last ?? undefined };
      const e = c.e;
      m.addLines(l, { engine: ENGINES[e.engine], count: e.count, approx: e.approx, lair: e.lair, human: e.human, lastMs: e.last ?? undefined });
      const sl = [...l.engines].map(([eng, s]) => `${eng}/${s.count}/${b(s.approx)}`);
      return `L:${sl.length ? sl.join(',') : '_'}:${l.lair}:${l.human}:${l.lastMs ?? '-'}`;
    }
    case 'P': {
      let remember = false;
      const ctx = { consumed: c.c, log: [], remember() { remember = true; } };
      m.publishLines.call(ctx, line({ other: c.o === null ? undefined : OTHERS[c.o], broad: c.broad, logAt: c.at ?? undefined }));
      return `${b(remember)}:${b(ctx.log.length > 0)}`;
    }
    case 'G': {
      const ids = Array.from({ length: c.n }, (_, i) => String(i + 1));
      const ctx = { log: ids, byId: new Map(ids.map(id => [id, line({ id })])), consumed: c.c, view: (rows, end, more) => ({ rows, end, more }) };
      const v = m.methods.page.call(ctx, c.off);
      return `${v.end - v.rows.length}:${v.end}:${b(v.more)}:${ctx.consumed}`;
    }
    case 'X': case 'K': {
      const keys = c.k === 'X' ? Array.from({ length: c.n }, (_, i) => [i + 1, null, true, false]) : c.keys;
      const byId = new Map(keys.map(([id, last, inspected, other]) => [String(id), line({ id: String(id), lastMs: last ?? undefined, inspected, other: other ? 'missing' : undefined })]));
      const ctx = { id: 's', state: 'done', byId, conversations: 0, guides: new Set() };
      if (c.k === 'X') { const v = m.methods.mainPage.call(ctx, c.off); return `${v.nextOffset - v.rows.length}:${v.nextOffset}:${b(v.more)}`; }
      const order = [];
      let v = { nextOffset: 0, more: true };
      while (v.more) { v = m.methods.mainPage.call(ctx, v.nextOffset); for (const row of v.rows) order.push(keys.findIndex(k => String(k[0]) === row.id)); }
      return `${nums(order)}|${v.folded}`;
    }
    case 'D': { const map = new Map([['d', [...c.lst]]]); m.addTo(map, 'd', c.items); return hexlist(map.get('d')); }
    case 'J': {
      const entries = [];
      for (const o of c.ops) {
        const f = o.found;
        m.mergeEntry(entries, { dir: o.dir, ...(o.folder !== null ? { folder: o.folder } : {}) }, o.rel, o.path,
          { link: f.link, ...(f.size !== null ? { size: f.size } : {}), ...(f.problem !== null ? { problem: PROBS[f.problem] } : {}), ...(f.id !== null ? { id: f.id } : {}) });
      }
      if (!entries.length) return '_';
      return entries.map(e => [hx(e.dir), e.folder === undefined ? '-' : hx(e.folder), e.id === undefined ? '-' : hx(e.id), hexlist(e.rels), hx(e.path), b(e.link),
        e.size ?? '-', e.problem ?? '-'].join('|')).join(' ');
    }
    case 'V': return m.verdictOf(c.st.map(([e, s]) => ({ engine: ENGINES[e], state: STATES[s] })));
    case 'S': return String(m.scopeDirs({ walk: WALKS[c.w] }, Array.from({ length: c.chain }, (_, i) => `/c${i}`), c.git ?? -1).length);
    case 'L': {
      const mk = (ids, tag) => ids.map((id, i) => ({ scope: tag, dir: '/d', rels: ['AGENTS.md'], path: `/d/${i}`, link: false, ...(id !== null ? { id } : {}) }));
      const project = mk(c.p, 'project');
      return nums(m.listed(project, mk(c.u, 'user')).filter(e => e.scope === 'project').map(e => project.indexOf(e)));
    }
    case 'C': return m.claudeRulesMode(c.st === 0 ? { state: 'missing' } : c.st === 1 ? { state: 'failed' } : { state: 'ok', json: c.json });
    case 'Y': {
      g.__fail = c.failed;
      g.__sources = [...ENGINES.map(engine => ({ engine })), ...c.withs.map(e => ({ engine: ENGINES[e], accountName: 'a' }))];
      const r = m.extraAccounts(c.line.map(e => ENGINES[e]));
      return r.length ? r.join(',') : '_';
    }
    case 'Q': {
      g.__home = c.home;
      const v = m.fileView({ scope: c.user ? 'user' : 'project', path: c.path, dir: '/d', rels: ['AGENTS.md'], link: false }, [], c.folder);
      return `${hx(v.display)}:${b(v.above)}`;
    }
    case 'H': case 'R': {
      const files = c.files.map(([kind, problem, count], i) => ({
        kind: c.kinds[kind], path: `/f${i}`, ...(problem ? { problem: 'broken' } : {}),
        entries: c.k === 'H' ? c.entries.filter(e => e[0] === i).map(([, name, , raw]) => ({ name, raw })) : Array.from({ length: count }, (_, k) => ({ name: `n${k}`, raw: {} })),
      }));
      if (c.k === 'H') { const r = m.opencodeMcp(files); return `${r.verdict}:${r.servers ?? 0}`; }
      g.__home = '/home/me';
      return nums(m.mcpOtherView(files, '/w').map(l => Number(l.path.slice(2))));
    }
    case 'F': {
      const project = c.entries.map(e => ({ scope: 'project', dir: e.dir, ...(e.folder !== null ? { folder: e.folder } : {}), ...(e.id !== null ? { id: e.id } : {}),
        rels: e.rels, path: e.path, link: e.link, ...(e.size !== null ? { size: e.size } : {}), ...(e.problem !== null ? { problem: PROBS[e.problem] } : {}) }));
      const engines = [...(c.codex ? ['codex'] : []), ...(c.opencode ? ['opencode'] : [])];
      const collected = { project, user: [], dirsOf: new Map([['codex', c.cd], ['opencode', c.od]]) };
      const judged = { states: new Map(project.map((e, i) => [e, new Map([['claude', `S${i}`]])])), claudeMode: 'default', linked: false, engines: [] };
      const r = m.factsOf({ folder: c.folder }, engines, collected, judged);
      const h = r.has;
      return `F:${[h.agents, h.override, h.claude, h.claudeNested, h.claudeLocal, h.qwen].map(b).join('')}:${h.opencodeAbove ?? '-'}:${b(r.claudeAbove)}:${r.codexAbove}:${r.agentsClaude ? r.agentsClaude.slice(1) : '-'}`;
    }
  }
  throw new Error('kind ' + c.k);
}

const out = [];
for (const c of cases) out.push(await runCase(c));
process.stdout.write(out.join('\n') + '\n');

// LMAP-DX output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one line per case:
// `<origin hex>\t<scheme>\t<ts>\t<spec1>\t<spec>`.
// run.py's lair copy holds guard.ts: ALL_SITES_ORIGIN (browser-origins.ts:60), isFileUrl (local-file.ts:7),
// originAllowedIn (browser-origin-allow.ts:8-13) and originOf + createNavGuard (nav-guard.ts:33-139) of Lair b64726c5,
// the exact source lines asserted once each; the return object of createNavGuard also hands out navigationPasses and
// restricted (the imports are not copied). Node strips the types and runs the lines as written. spec_1.ts is guard.ts
// with KD-1 edited in, spec.ts with KD-1 and KD-2 (README.md "Intent / bug / accident").
// The first two columns are the host parse the port takes as input: `new URL(url).origin` as hex ('' when it throws) and
// the scheme code (-1 throw, 1 http:, 2 https:, 0 other).
//
//   O case: originAllowedIn(new Set(origins), url) -> 1 / 0
//   G case: one tab, one URL, the deps answering from the case's flags ->
//           `hc,restricted,agentUses,agentBusy,findBlocked,humanDownloads,mark,navPasses,framePasses,originAllowed,
//            callAllows,isFile,verdict,view` (mark = who + 2 * sid source; verdict = 0 refused / 1 pass / 2 blocked /
//            3 counted, `3:<hex of the pushed text>` when the tab has a run; view = recordBlocked's tab.info.blocked)
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [await load('guard.ts'), await load('spec_1.ts'), await load('spec.ts')];
const hex = s => Buffer.from(s, 'utf8').toString('hex');

function parse(url) {
  try {
    const u = new URL(url);
    return [u.origin, u.protocol === 'http:' ? 1 : u.protocol === 'https:' ? 2 : 0];
  } catch { return ['', -1]; }
}

function tabOf(c) {
  const info = { folder: '/f' };
  if ('owner' in c) info.ownerSessionId = c.owner;
  if ('shared' in c) info.sharedSessionId = c.shared;
  if (c.takeover) info.takeover = { state: 'held' };
  const tab = { run: c.run ? { blockedUrls: [] } : null, guard: c.guard ? { key: 'k', origins: new Set(c.origins) } : null,
                blocked: 0, lastBlock: c.last ? { url: c.last.url, at: c.last.at } : null, userTurn: c.userTurn, info };
  if ('human' in c) tab.human = c.human;
  return tab;
}

function run(m, c) {
  if (c.p === 'O') return m.originAllowedIn(new Set(c.origins), c.url) ? '1' : '0';
  const live = new Set(c.live);
  const deps = { isWebUrl: () => c.web, isLocalUrl: () => c.local, fileInside: () => c.inside, hasLiveAttempt: sid => live.has(sid) };
  const g = m.createNavGuard(deps);
  const b = x => (x ? '1' : '0');
  const t = tabOf(c);
  const mk = g.markOf(t);
  const src = mk.sid === undefined ? 0 : mk.sid === t.info.ownerSessionId ? 1 : 2;
  const call = { projectOrigins: c.project, attemptOrigins: c.attempt };
  const out = [b(g.humanControl(t)), b(g.restricted(t)), b(g.agentUses(t)), b(g.agentBusy(t)), b(g.findBlocked(t)),
    b(g.humanDownloads(t)), String((mk.who === 'agent' ? 1 : 0) + 2 * src), b(g.navigationPasses(t, c.url)),
    b(g.framePasses(t, c.url)), b(g.originAllowed(t, c.url)), b(g.callAllows(call, c.url)), b(m.isFileUrl(c.url))];
  Date.now = () => c.now;
  const n = tabOf(c);
  const last = n.lastBlock;
  let verdict;
  if (g.navigationAllowed(n, c.url, c.kind)) verdict = '1';
  else if (n.lastBlock === last) verdict = '0';
  else if (n.blocked === 0) verdict = '2';
  else verdict = n.run ? '3:' + hex(n.run.blockedUrls[0]) : '3';
  if (verdict !== '0' && verdict !== '1' && (n.lastBlock.url !== c.url || n.lastBlock.at !== c.now)) verdict = 'LASTBLOCK';
  const r = tabOf(c);
  g.recordBlocked(r, c.url, c.kind);
  const v = r.info.blocked;
  const view = v.file ? (v.file === 'popup' ? 3 : 2) : v.canAllow ? 1 : 0;
  return [...out, verdict, String(view)].join(',');
}

const KINDS = ['navigate', 'redirect', 'popup'];
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => {
  if (c.p === 'G') c = { ...c, kind: KINDS[c.kind] };
  const [origin, scheme] = parse(c.url);
  return [hex(origin), scheme, ...mods.map(m => run(m, c))].join('\t');
}).join('\n') + '\n');

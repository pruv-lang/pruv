// LMAP-AEA offline output judge, pinned to Lair fc7754176. The runner extracts hash-checked ranges;
// guard.ts, spec_1.ts and spec.ts supply the raw, KD-1 and KD-1 + KD-2 decisions respectively.
// Output: parsed origin as hex (or _ on parse failure), then those three decisions, separated by tabs.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [await load('guard.ts'), await load('spec_1.ts'), await load('spec.ts')];
const hex = s => Buffer.from(s, 'utf8').toString('hex');

function parseOrigin(url) {
  try { return hex(new URL(url).origin); }
  catch { return '_'; }
}

function tabOf(c) {
  const info = { folder: '/f' };
  if ('owner' in c) info.ownerSessionId = c.owner;
  if ('shared' in c) info.sharedSessionId = c.shared;
  if (c.takeover) info.takeover = { state: 'held' };
  const guard = c.guard ? { key: 'k', origins: new Set(c.origins) } : null;
  if (guard && 'tabAuto' in c) guard.autoApproveOrigins = c.tabAuto;
  const tab = { run: c.run ? { blockedUrls: [] } : null, guard,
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
  if ('riskModes' in c) call.riskModes = c.riskModes;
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
  return [parseOrigin(c.url), ...mods.map(m => run(m, c))].join('\t');
}).join('\n') + '\n');

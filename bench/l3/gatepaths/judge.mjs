// LMAP-UP output judge. Usage: node judge.mjs <lair copy dir> <cases.json>  -> one `<expected>\t<case line>` per case on stdout
//                          node judge.mjs <lair copy dir> --tables          -> the key tables of the Lair copy as JSON
// The copy's gate.ts is built by run.py (assemble.py) from the exact lines of src/host/request-gate.ts at the pinned commit
// (LMAP-O form), plus the real shared tables it reads. The cases are abstract values (a request object, a project list);
// this judge runs the real functions on them and writes the case line the harness reads (flags such as `raised` are the real
// request-raise verdicts of the same object). A text is `x<hex of UTF-8>`, an absent option `-`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const gate = await load('gate.ts');
const { REQUEST_POLICY, REMOTE_CHANNEL_GROUPS, AI_APP_CHANNEL_GRADES, AI_APP_REMOTE_ONLY_IF, REMOTE_BROWSER_VIEW_ACTIONS } = gate;
const { HOST_ADMIN_ACTIONS } = await load('src/shared/host-admin.ts');
const { COMMENT_ACTIONS, COEDIT_ACTIONS } = await load('src/shared/requests/collab-actions.ts');
const { AI_SENDER_FIELD } = await load('src/shared/core-types.ts');
const { requestRaisedToChange, changesRaisedToChange } = await load('src/logic/request-raise.ts');

const deps = {
  remoteRefusal: (code, message) => Object.assign(new Error(message), { code }),
  assertRemoteRegistryContext: () => {},
};
const refuseParticipant = () => Object.assign(new Error('participant'), { code: 'participant' });
const g = gate.inner(deps, refuseParticipant);

if (casesPath === '--tables') {
  const sets = {};
  for (const n of ['RUN_KINDS', 'RUN_PROVIDERS', 'SESSION_READS', 'FILE_TARGET_CHANNELS', 'PROJECT_VIEW_ACTIONS', 'PROJECT_EDIT_ACTIONS', 'COLLAB_CHANNELS']) sets[n] = [...g[n]];
  process.stdout.write(JSON.stringify({
    channels: Object.keys(REMOTE_CHANNEL_GROUPS), grades: Object.keys(AI_APP_CHANNEL_GRADES), onlyIf: Object.keys(AI_APP_REMOTE_ONLY_IF),
    browser: [...REMOTE_BROWSER_VIEW_ACTIONS], viewKinds: [...gate.VIEW_KINDS], readMark: [...gate.READ_MARK_KINDS], policyKinds: Object.keys(REQUEST_POLICY),
    hostAdmin: Object.keys(HOST_ADMIN_ACTIONS), comment: Object.keys(COMMENT_ACTIONS), coedit: Object.keys(COEDIT_ACTIONS), contentKeys: [...g.CONTENT_KEYS], sets,
  }));
  process.exit(0);
}

const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const ox = s => (typeof s === 'string' ? hx(s) : '-');
const fl = b => (b ? '1' : '0');
const GROUPS = new Set(['view', 'change', 'read-mark', 'pc-look']);
const group = x => { if (x === undefined) return '-'; if (!GROUPS.has(x)) throw new Error('bad group ' + x); return x; };
const REFUSALS = new Set(['unknown-action', 'view-only', 'pc-only', 'participant']);
const project = p => ({ id: p.id, path: p.path, realPath: p.real });
const projLine = ps => `${ps.length}${ps.map(p => ` ${hx(p.id)},${hx(p.path)},${hx(p.real)}`).join('')}`;
let kd1 = 0;

// the harness walk over a value {key: text} (or the bare text at the top): the real hide / reveal functions
const walked = (fn, c) => {
  const projects = c.projs.map(project);
  if (c.key === '') return fn(c.text, projects);
  return fn({ [c.key]: c.text }, projects)[c.key];
};

function argsFacts(req) {
  const o = req ?? undefined;
  const text = v => (typeof v === 'string' ? hx(v) : '-');
  return `${text(o?.kind)} ${text(o?.action)} ${text(o?.mode)} ${fl(requestRaisedToChange(req))} ${fl(changesRaisedToChange(req))} ${fl(o?.preventSleep !== undefined)} ${fl(REMOTE_BROWSER_VIEW_ACTIONS.has(String(o?.action)))}`;
}

function one(c) {
  switch (c.k) {
    case 'K': return [group(gate.classifyAppRequestKind(c.s)), `K ${hx(c.s)}`];
    case 'A': return [Object.hasOwn(HOST_ADMIN_ACTIONS, c.s) ? HOST_ADMIN_ACTIONS[c.s] : '-', `A ${hx(c.s)}`];
    case 'R': return [group(gate.readAction({ kind: c.kind, mode: c.mode })), `R ${hx(c.kind)} ${fl(c.mode === 'preview')}`];
    case 'L': return [group(gate.channelGroup(c.channel, [c.req])), `L ${hx(c.channel)} ${argsFacts(c.req)}`];
    case 'I': return [fl(gate.isRegisteredRemoteChannel(c.channel)) === '1' ? 'T' : 'F', `I ${hx(c.channel)}`];
    case 'V': {
      const origin = c.remote
        ? { kind: 'remote', permission: c.full ? 'full' : 'view-only', participant: c.part ? { generation: 1 } : undefined, deviceKind: c.phone ? 'phone' : 'desktop', ctx: { webTrusted: c.web }, doorInstanceId: 'door' }
        : { kind: 'window' };
      let verdict = 'pass';
      try { g.assertAppActionChannel(origin, c.channel, [c.req]); } catch (e) { if (!REFUSALS.has(e.code)) throw e; verdict = e.code; }
      return [verdict, `V ${fl(c.remote)} ${fl(c.part)} ${fl(c.full)} ${fl(c.phone)} ${fl(c.web)} ${hx(c.channel)} ${argsFacts(c.req)}`];
    }
    case 'O': return [gate.outsideRecordsRefused({ permission: c.full ? 'full' : 'view-only', participant: c.part ? {} : undefined }) ? 'T' : 'F', `O ${fl(c.full)} ${fl(c.part)}`];
    case 'S': return [g[['RUN_KINDS', 'RUN_PROVIDERS', 'SESSION_READS', 'FILE_TARGET_CHANNELS', 'PROJECT_VIEW_ACTIONS', 'PROJECT_EDIT_ACTIONS', 'COLLAB_CHANNELS'][c.n]].has(c.s) ? 'T' : 'F', `S ${c.n} ${hx(c.s)}`];
    case 'Y': return [(g.CONTENT_KEYS.has(c.s) ? 'T' : 'F') + (g.PATH_KEY.test(c.s) ? 'T' : 'F'), `Y ${hx(c.s)}`];
    case 'U': return [hx(g.virtualRoot(project({ id: c.id, path: c.path, real: c.path }))), `U ${hx(c.id)} ${hx(c.path)}`];
    case 'Z': return [g.hideRoots(c.projs.map(project)).map(r => `${hx(r.root)}:${hx(r.virtual)}`).join('|'), `Z ${projLine(c.projs)}`];
    case 'H': return [hx(walked(g.hideProjectPaths, c)), `H ${hx(c.text)} ${hx(c.key)} ${projLine(c.projs)}`];
    case 'E': return [hx(walked(g.revealProjectPaths, c)), `E ${hx(c.text)} ${hx(c.key)} ${projLine(c.projs)}`];
    case 'P': return [g.isProjectRoot(c.s ?? undefined) ? 'T' : 'F', `P ${ox(c.s)}`];
    case 'T': {
      const sender = gate.takeFor(c.max)({ [AI_SENDER_FIELD]: { sessionTitle: c.title ?? undefined } });
      let title = sender?.sessionTitle;
      // KD-1: JS slice keeps a lone high surrogate when the cut splits a pair; the UTF-8 side drops the whole char
      if (title !== undefined && /[\ud800-\udbff]$/.test(title)) { title = title.slice(0, -1); kd1++; if (title === '') title = undefined; }
      return [title === undefined ? '-' : hx(title), `T ${ox(c.title)} ${c.max}`];
    }
    default: throw new Error('bad case ' + c.k);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => one(c).join('\t')).join('\n') + '\n');
if (kd1) process.stderr.write(`KD-1 ${kd1}\n`);

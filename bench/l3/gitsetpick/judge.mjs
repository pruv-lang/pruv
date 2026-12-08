// LMAP-UG output judge. Usage: node judge.mjs <lair copy dir> <cases.json>  ->  one `<lair answer>` line per case.
// run.py's lair copy holds blocks_ts.ts = a stub preamble (gitRun, findGit, execFile, sshAddPath, findProgram, xcodeSelectInstall,
// readFile, lstat, realpath, stat, homedir read the case's "world" from globalThis.__w), then the exact Lair 18e452470 lines:
// ENV_TOKEN (src/backend/github.ts) and the src/backend/git-settings.ts pieces (config .. readPublicKey) unchanged. The answers use
// the same text forms as harness.rs.
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { readFileSync } from 'node:fs';

const [lair, casesPath] = process.argv.slice(2);
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const list = a => (a.length ? a.map(hx).join(',') : '_');
const ox = s => (s === undefined || s === null ? '-' : hx(s));
const m = await import(pathToFileURL(join(lair, 'blocks_ts.ts')).href);
const LINUX = { 'sudo apt install git': 'a', 'sudo dnf install git': 'd', 'sudo pacman -S git': 'p', 'sudo zypper install git': 'z' };
const names = n => Array.from({ length: n }, (_, i) => `/p${i}`);

async function runCase(c) {
  globalThis.__w = c.world ?? {};
  switch (c.k) {
    case 'V': return ox(await m.configValue('/f', ['--get', 'x.y']));
    case 'T': { const r = await m.readHttps(); return `${r.helper}/${r.plaintext ? 1 : 0}`; }
    case 'W': return m.helperKind(c.value);
    case 'S': { const r = await m.readSsh(); return r.agent === 'keys' ? `keys/${r.keys}` : r.agent; }
    case 'R': { const r = await m.readGit(); return ox(r.version); }
    case 'U': {
      const r = await m.readAuthor('/f');
      return r.project ? `${r.project.localName ? 1 : 0}${r.project.localEmail ? 1 : 0}` : '-';
    }
    case 'H': {
      const h = m.remoteHost(c.raw);
      return h === undefined ? '-' : `${hx(h)}/${m.serviceOf(h, new Set(c.gh))}`;
    }
    case 'C': {
      const counts = await m.readRemoteHosts(names(c.n), true);
      return counts.size ? [...counts].map(([h, n]) => `${hx(h)}=${n}`).join(',') : '_';
    }
    case 'A': {
      const r = m.ghHostState(c.auth, c.host);
      if (r === undefined) return 'U';
      const state = r.state;
      return `${state}:${r.accounts.map(a => `${hx(a.user)}/${a.active ? 1 : 0}/${a.source}/${a.plaintext ? 1 : 0}`).join(';')}`;
    }
    case 'X': return `${m.isGhHelper(c.value) ? 1 : 0}${m.transportOf(c.url) === 'https' ? 'h' : 's'}${m.sameList(c.a, c.b) ? 1 : 0}`;
    case 'P': {
      const folders = names(c.n);
      const r = await m.pickRemote(folders, c.host);
      return r ? `${folders.indexOf(r.folder)}/${hx(r.remote)}/${hx(r.url)}` : '-';
    }
    case 'K': return m.classifyCheck({ code: c.code, err: c.err, timedOut: c.timedOut, overflow: c.overflow });
    case 'L': { const r = await m.linuxGitCommand(); return r === null ? '-' : (LINUX[r] ?? 'ERR ' + r); }
    case 'I': {
      Object.defineProperty(process, 'platform', { value: c.platform, configurable: true });
      const r = await m.installPlan(c.tool);
      return `${r.kind}/${hx(r.command ?? r.url ?? '')}`;
    }
    case 'Y': return list([...(await m.agentKeys())]);
    case 'B': { const r = await m.readPublicKey(c.name); return r ? hx(r.key) : '-'; }
  }
  throw new Error('kind ' + c.k);
}

const out = [];
for (const c of cases) out.push(await runCase(c));
process.stdout.write(out.join('\n') + '\n');

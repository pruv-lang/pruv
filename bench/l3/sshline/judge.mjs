// LMAP-Q output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds sshroute.ts (the exact source lines of the key table, HOST_LABEL, BASE64, isTailscaleAddress,
// isKeyType, isIpv4, isValidSshHost, isValidSshPort, parseSshPublicKey and buildKnownHostsLine of remote/ssh-route.ts),
// sshserver.ts (pickPackageManager, INSTALL_COMMANDS, buildLinuxEnableCommand of desktop/remote-routes/ssh-server.ts),
// all at 657ef63e and asserted line by line, plus one export line each; and spec.ts, which is sshroute.ts with the two
// Unicode whitespace spots (`text.trim()`, `split(/\s+/)`) replaced by their ASCII forms (KD-1 in README.md).
// Node strips the types and runs the lines as written.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('sshroute.ts');
const spec = await load('spec.ts');
const srv = await load('sshserver.ts');

const MANAGERS = ['apt-get', 'dnf', 'zypper', 'pacman'];
const hex = h => Buffer.from(h, 'hex').toString('utf8');
const opt = v => (v === null ? 'N' : 'S' + v);

function route(m, c) {
  switch (c.p) {
    case 'Q': {
      const v = hex(c.v);
      const k = m.isKeyType(v) ? m.KEY_TYPES.indexOf(v) : -1;
      return `${m.isValidSshHost(v) ? 1 : 0} ${m.isIpv4(v) ? 1 : 0} ${m.isTailscaleAddress(v) ? 1 : 0} ${k}`;
    }
    case 'P':
      return m.isValidSshPort(c.port) ? '1' : '0';
    case 'K': {
      const key = m.parseSshPublicKey(hex(c.text));
      return opt(key === null ? null : `${key.type}|${key.base64}|${key.line}`);
    }
    case 'L':
      return opt(m.buildKnownHostsLine(hex(c.host), c.port, hex(c.key)));
  }
  return null;
}

function server(c) {
  if (c.p === 'M') {
    const r = srv.pickPackageManager(c.ids.map(hex), c.avail.map(x => MANAGERS[x]));
    return opt(r === null ? null : String(MANAGERS.indexOf(r)));
  }
  return opt(srv.buildLinuxEnableCommand(c.manager === null ? null : MANAGERS[c.manager], c.installed === 1, hex(c.unit)));
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = [];
for (const c of cases) {
  if (c.p === 'M' || c.p === 'E') {
    const t = server(c);
    lines.push(`${t}\t${t}`);
  } else {
    lines.push(`${route(ts, c)}\t${route(spec, c)}`);
  }
}
process.stdout.write(lines.join('\n') + '\n');

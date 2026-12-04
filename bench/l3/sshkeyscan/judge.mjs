// LMAP-BV output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>` line per case.
// run.py's lair copy holds lair.ts: the exact lines of src/remote/ssh-route.ts (SshKeyType, SSH_FORBIDDEN_REMOTE_PORT,
// SshPublicKey, BASE64, KEY_PREFIX, KEY_TYPES / isKeyType, parseSshPublicKey), src/desktop/remote-routes/ssh-connect.ts
// (parseKeyscanOutput l105-113, knownHostsHas l125-129, UUID l145, planOf l151 / l157 / l159) and
// src/desktop/x11-window-state.ts (l17-22) at e148099a, asserted by number, first line and hash, inside glue fns that
// give the lines their free names (`route`, `key`, `text`, `info`, `code`, `stdout`, `process`, `resolve`).
// spec.ts = lair.ts with KD-1: every `.trim()` and `\s` of those lines in their ASCII forms.
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes (`-` when empty); a bool is 0 / 1.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hx = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));

function one(m, c) {
  const w = c.split(' ');
  switch (w[0]) {
    case 'K': { // parseKeyscanOutput: type|base64|line or N
      const r = m.parseKeyscanOutput(unhex(w[1]));
      return r ? hx(`${r.type}|${r.base64}|${r.line}`) : 'N';
    }
    case 'H': { // host port type base64 text: pattern | knownHostsHas over the read text
      const route = { host: unhex(w[1]), port: Number(w[2]) };
      return `${hx(m.patternOf(route))}|${m.knownHas(unhex(w[5]), route, { type: unhex(w[3]), base64: unhex(w[4]) }) ? 1 : 0}`;
    }
    case 'U': return String(m.UUID.test(unhex(w[1])) ? 1 : 0);
    case 'P': return String(m.pairLink(unhex(w[1])) === null ? 1 : 0);
    case 'C': return String(m.codeOk(unhex(w[1])) === null ? 1 : 0);
    case 'F': { // port has tailscale: forbidden | SSH_FORBIDDEN_REMOTE_PORT
      const info = { externalPort: Number(w[1]), tailscalePort: w[2] === '1' ? Number(w[3]) : null };
      return `${m.forbidden(info) === null ? 0 : 1}|${m.SSH_FORBIDDEN_REMOTE_PORT}`;
    }
    case 'X': { // stdout pid: 0|fullscreen|atoms (read), 1|-|- (mismatch), 2|-|- (failed)
      const r = m.xprop(unhex(w[1]), { pid: Number(w[2]) });
      if (r.state === 'read') return `0|${r.fullscreen ? 1 : 0}|${hx(r.atoms)}`;
      return r.state === 'mismatch' ? '1|-|-' : '2|-|-';
    }
    default: throw new Error('bad case ' + w[0]);
  }
}

const lines = cases.map(c => {
  const a = one(ts, c);
  const b = one(spec, c);
  return `${a}\t${b}\t${a !== b ? 'KD1' : '-'}`;
});
process.stdout.write(lines.join('\n') + '\n');

// LMAP-BX output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>` line per case.
// run.py's lair copy holds lair.ts: the exact lines of src/logic/mcp-secret-key.ts (l1-18, the whole file) and of
// src/backend/inputs/accounts.ts (l13-24: PROVIDER_KEY_MAX, validMcpSecretValue, cleanProviderKeyValue) at 653ace14,
// asserted line by line, with an export line. Nothing is imported (valibot and the rest of accounts.ts stay out).
// spec.ts = lair.ts with KD-1: `value.trim()` trims ASCII white space (9..13, 32) only.
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes (`-` when empty); a bool is 0 / 1; an
// `Option<String>` is `S<hex>` for a string and `N` for undefined.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const b = x => (x ? 1 : 0);
const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));

function one(m, c) {
  const w = c.split(' ');
  switch (w[0]) {
    case 'C': return [m.MCP_SECRET_MAX_BYTES, m.MCP_OAUTH_SECRET_MAX_BYTES, m.PROVIDER_KEY_MAX].join('|');
    case 'K': { // validMcpSecretKey | MCP_OAUTH_KEY.test | screenMcpSecretKey
      const k = unhex(w[1]);
      return [b(m.validMcpSecretKey(k)), b(m.MCP_OAUTH_KEY.test(k)), b(m.screenMcpSecretKey(k))].join('|');
    }
    case 'V': return String(b(m.validMcpSecretValue(unhex(w[1]), unhex(w[2]))));
    case 'B': return String(b(m.MCP_SECRET_BAD_CHAR.test(unhex(w[1]))));
    case 'P': {
      const r = m.cleanProviderKeyValue(unhex(w[1]));
      return r === undefined ? 'N' : 'S' + Buffer.from(r, 'utf8').toString('hex');
    }
    default: throw new Error('bad case ' + w[0]);
  }
}

const lines = cases.map(c => {
  const a = one(ts, c);
  const s = one(spec, c);
  return `${a}\t${s}\t${a !== s ? 'KD1' : '-'}`;
});
process.stdout.write(lines.join('\n') + '\n');

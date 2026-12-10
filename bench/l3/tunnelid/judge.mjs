import { readFileSync } from 'node:fs';
import { isIP } from 'node:net';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [lairDir, casesFile] = process.argv.slice(2);
const source = await import(pathToFileURL(join(lairDir, 'lair.ts')).href);
const cases = JSON.parse(readFileSync(casesFile, 'utf8'));

// Row protocol: text is hex (`~` is empty), `-` is null; the IP version is `-` / `4` / `6`.
function token(text) {
  if (text === null) return '-';
  return Buffer.from(text, 'utf8').toString('hex') || '~';
}

function version(n) {
  return n === 0 ? '-' : String(n);
}

function single(header) {
  if (typeof header === 'string') return header;
  return header?.length === 1 ? header[0] : '';
}

function trim(text) {
  return text.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+$/g, '');
}

function lower(text) {
  return text.replace(/[A-Z]/g, letter => letter.toLowerCase());
}

function judge(c) {
  switch (c.op) {
    case 'P': {
      const actual = isIP(c.text);
      return [version(actual), version(c.expected ?? actual)];
    }
    case 'T': {
      const headers = {
        'tailscale-funnel-request': c.funnelHeader,
        'tailscale-user-login': c.header,
      };
      const actual = source.tailscaleIdentity({ headers }).login;
      return [token(actual), token((c.funnelHeader === undefined ? lower(trim(single(c.header))) : '') || null)];
    }
    case 'I': {
      // The identity entry receives an already normalized login from the host.
      const actual = source.tailscaleIdentity({ headers: { 'tailscale-user-login': c.text } }).identity;
      return [token(actual), token(c.text ? 'tailscale:' + c.text : null)];
    }
    case 'C': {
      const actual = source.cloudflareIdentity({ headers: { 'cf-connecting-ip': c.header } }, c.trust).source;
      const text = trim(single(c.header));
      return [token(actual), token(c.trust && isIP(text) ? lower(text) : null)];
    }
    default:
      throw new Error('unknown case: ' + c.op);
  }
}

for (const c of cases) {
  const [lair, spec] = judge(c);
  console.log(lair + '\t' + spec);
}

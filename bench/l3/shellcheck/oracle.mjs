// Run the unmodified archived module. Shell strings are data only.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
const [source, casesPath] = process.argv.slice(2);
const ts = await import(pathToFileURL(source).href);
const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const hx = s => Buffer.from(s, 'utf8').toString('hex');

function one(m, c) {
  const text = unhex(c.t), platform = c.w === 1 ? 'win32' : 'linux';
  m.configureShellScripts(c.k.map(k => unhex(k.slice(1))));
  switch (c.p) {
    case 'T': {
      const hit = m.shellDelegationTarget(text, platform);
      return hit === undefined ? 'N0' : `H${hit.kind === 'script' ? 1 : 2}${hx(hit.name)}`;
    }
    case 'M': {
      const name = m.shellDelegationMark(text, platform);
      return name === undefined ? 'N' : 'S' + hx(name);
    }
    case 'K': return 'S' + hx(m.shellScriptKey(text));
    case 'C': return 'W' + m.shellScripts().map(hx).join(',');
    case 'D': return 'W' + m.shellScripts().map(n => hx(m.shellScriptKey(n))).join(',');
  }
  throw new Error('bad case ' + c.p);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => one(ts,c)).join('\n') + '\n');

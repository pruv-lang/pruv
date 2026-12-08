// LMAP-UA output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<row>` line per case.
// run.py's lair copy holds install_ts.ts / install_spec.ts (the exact source lines of Lair 5144fa1c7 src/server/install.ts:
// defaultInstallPrefix, defaultBinDir, absoluteFlag, lstatOrNull, copyTree, cmdInstall and the `onPath` line, with fake node:fs /
// buildinfo / package-manifest imports) and settings_ts.ts (the exact lines of src/server/settings.ts: HOST_ID, validPort,
// defaultSettings, normalizeFields, the two host id checks of parseSettingsFile, defaultHostName). The spec file differs from
// the TS one only by the KDs of README.md: KD-1 a relative or empty home counts as "/", KD-4 a path over 1,000,000 bytes is not
// usable. The judge runs as linux with cwd '/'. Texts are `x` + UTF-8 hex.
//   A absolute_flag -> hex or `-`        P default_prefix -> hex       H default_bin_dir -> hex      N on_path -> 0/1
//   I install_plan  -> <bad|->:<copy><current><bin>:<0 installed|1 verified>
//   T valid_port -> number       D default_fields / F normalize_fields -> en|name|ts|tsport|cf|cfport|via|push
//   K kept_addresses -> idx list  C host_id_check -> `-` | 0 bad format | 1 mismatch     X default_host_name -> hex
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { readFileSync } from 'node:fs';

Object.defineProperty(process, 'platform', { value: 'linux', configurable: true });
process.chdir('/');
const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('install_ts.ts');
const spec = await load('install_spec.ts');
const st = await load('settings_ts.ts');
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));

const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const lst = xs => (xs.length ? xs.join(',') : '_');
const b = x => (x ? '1' : '0');
const fields = r => [b(r.enabled), hx(r.hostName), b(r.tailscale.enabled), r.tailscale.port, b(r.cloudflare.enabled), r.cloudflare.port,
  r.cloudflare.via ?? 'unset', b(r.push.enabled)].join('|');

async function runCase(m, c) {
  switch (c.k) {
    case 'A': return m.absoluteRun(c.flag, c.fallback);
    case 'P': return m.prefixRun(c.xdg, c.home);
    case 'H': return m.binDirRun(c.home);
    case 'N': return b(m.onPathRun(c.path, c.binDir));
    case 'I': return await m.installRun(c);
    case 'T': return String(st.validPort(JSON.parse(c.raw), c.fallback));
    case 'D': return fields(st.defaultSettings('h', c.name));
    case 'F': return fields(st.normalizeFields(JSON.parse(c.raw), 'h', c.name));
    case 'K': {
      const items = st.normalizeFields({ addresses: JSON.parse(c.raw) }, 'h', 'n').addresses;
      return lst(items.map(t => String(parseInt(t.slice(1), 10))));
    }
    case 'C': return st.hostCheck(c.id, c.file === null ? undefined : c.file);
    case 'X': return hx(st.hostNameRun(c.host));
    default: throw new Error('kind ' + c.k);
  }
}

const out = [];
for (const c of cases) {
  const a = await runCase(ts, c);
  const s = await runCase(spec, c);
  let row = '';
  if (a !== s) row = c.rel ? 'KD-1' : c.big ? 'KD-4' : 'UNEXPLAINED';
  out.push([a, s, row].join('\t'));
}
process.stdout.write(out.join('\n') + '\n');

// Materialized oracle: the runner checks each embedded source span before Node strips its types.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const pieces = [
  [
    20,
    72,
    "const MAC: { id: string; label: string; dir: string; service: string; account?: string }[] = [\n  { id: 'chrome', label: 'Chrome', dir: 'Google/Chrome', service: 'Chrome Safe Storage', account: 'Chrome' },\n  { id: 'edge', label: 'Microsoft Edge', dir: 'Microsoft Edge', service: 'Microsoft Edge Safe Storage', account: 'Microsoft Edge' },\n  { id: 'brave', label: 'Brave', dir: 'BraveSoftware/Brave-Browser', service: 'Brave Safe Storage', account: 'Brave' },\n  { id: 'vivaldi', label: 'Vivaldi', dir: 'Vivaldi', service: 'Vivaldi Safe Storage', account: 'Vivaldi' },\n  { id: 'opera', label: 'Opera', dir: 'com.operasoftware.Opera', service: 'Opera Safe Storage', account: 'Opera' },\n  { id: 'chromium', label: 'Chromium', dir: 'Chromium', service: 'Chromium Safe Storage', account: 'Chromium' },\n  { id: 'arc', label: 'Arc', dir: 'Arc/User Data', service: 'Arc Safe Storage', account: 'Arc' },\n  { id: 'whale', label: 'Whale', dir: 'Naver/Whale', service: 'Whale Safe Storage' },\n];\n\nconst WIN: { id: string; label: string; base: 'local' | 'roaming'; dir: string }[] = [\n  { id: 'chrome', label: 'Chrome', base: 'local', dir: 'Google\\\\Chrome\\\\User Data' },\n  { id: 'edge', label: 'Microsoft Edge', base: 'local', dir: 'Microsoft\\\\Edge\\\\User Data' },\n  { id: 'brave', label: 'Brave', base: 'local', dir: 'BraveSoftware\\\\Brave-Browser\\\\User Data' },\n  { id: 'vivaldi', label: 'Vivaldi', base: 'local', dir: 'Vivaldi\\\\User Data' },\n  { id: 'chromium', label: 'Chromium', base: 'local', dir: 'Chromium\\\\User Data' },\n  { id: 'whale', label: 'Whale', base: 'local', dir: 'Naver\\\\Naver Whale\\\\User Data' },\n  { id: 'arc', label: 'Arc', base: 'local', dir: 'Packages\\\\TheBrowserCompany.Arc_ttt1ap7aakyb4\\\\LocalCache\\\\Local\\\\Arc\\\\User Data' },\n  { id: 'opera', label: 'Opera', base: 'roaming', dir: 'Opera Software\\\\Opera Stable' },\n  { id: 'opera-gx', label: 'Opera GX', base: 'roaming', dir: 'Opera Software\\\\Opera GX Stable' },\n];\n\n/** libsecret application 값(브랜드), KWallet 이름 */\nconst BRANDS = {\n  chrome: { label: 'Chrome', apps: ['chrome'], kwallet: 'Chrome' },\n  edge: { label: 'Microsoft Edge', apps: ['edge', 'microsoft-edge'], kwallet: 'Microsoft Edge' },\n  brave: { label: 'Brave', apps: ['brave'], kwallet: 'Brave' },\n  vivaldi: { label: 'Vivaldi', apps: ['vivaldi'], kwallet: 'Vivaldi' },\n  opera: { label: 'Opera', apps: ['opera'], kwallet: 'Opera' },\n  chromium: { label: 'Chromium', apps: ['chromium'], kwallet: 'Chromium' },\n  whale: { label: 'Whale', apps: ['whale'], kwallet: 'Whale' },\n} as const;\n\ntype BrandKey = keyof typeof BRANDS;\n\nconst LINUX: { id: string; brand: BrandKey; base: 'config' | 'home'; dir: string }[] = [\n  { id: 'chrome', brand: 'chrome', base: 'config', dir: 'google-chrome' },\n  { id: 'chrome-flatpak', brand: 'chrome', base: 'home', dir: '.var/app/com.google.Chrome/config/google-chrome' },\n  { id: 'edge', brand: 'edge', base: 'config', dir: 'microsoft-edge' },\n  { id: 'edge-flatpak', brand: 'edge', base: 'home', dir: '.var/app/com.microsoft.Edge/config/microsoft-edge' },\n  { id: 'brave', brand: 'brave', base: 'config', dir: 'BraveSoftware/Brave-Browser' },\n  { id: 'brave-snap', brand: 'brave', base: 'home', dir: 'snap/brave/current/.config/BraveSoftware/Brave-Browser' },\n  { id: 'brave-flatpak', brand: 'brave', base: 'home', dir: '.var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser' },\n  { id: 'vivaldi', brand: 'vivaldi', base: 'config', dir: 'vivaldi' },\n  { id: 'vivaldi-flatpak', brand: 'vivaldi', base: 'home', dir: '.var/app/com.vivaldi.Vivaldi/config/vivaldi' },\n  { id: 'opera', brand: 'opera', base: 'config', dir: 'opera' },\n  { id: 'opera-snap', brand: 'opera', base: 'home', dir: 'snap/opera/current/.config/opera' },\n  { id: 'chromium', brand: 'chromium', base: 'config', dir: 'chromium' },\n  { id: 'chromium-snap', brand: 'chromium', base: 'home', dir: 'snap/chromium/common/chromium' },\n  { id: 'chromium-flatpak', brand: 'chromium', base: 'home', dir: '.var/app/org.chromium.Chromium/config/chromium' },\n  { id: 'whale', brand: 'whale', base: 'config', dir: 'naver-whale' },\n];"
  ],
  [
    74,
    76,
    "function nonEmpty(v: string | undefined): string | undefined {\n  return v && v.length > 0 ? v : undefined;\n}"
  ],
  [
    78,
    80,
    "function linuxConfigHome(home: string, env: DetectEnv): string {\n  return nonEmpty(env.XDG_CONFIG_HOME) ?? posix.join(home, '.config');\n}"
  ],
  [
    82,
    84,
    "function winLocal(home: string, env: DetectEnv): string {\n  return nonEmpty(env.LOCALAPPDATA) ?? win32.join(home, 'AppData', 'Local');\n}"
  ],
  [
    86,
    88,
    "function winRoaming(home: string, env: DetectEnv): string {\n  return nonEmpty(env.APPDATA) ?? win32.join(home, 'AppData', 'Roaming');\n}"
  ],
  [
    91,
    117,
    "export function chromiumCandidates(platform: NodeJS.Platform, home: string, env: DetectEnv): ChromiumCandidate[] {\n  if (platform === 'darwin') {\n    const base = posix.join(home, 'Library', 'Application Support');\n    return MAC.map((m) => ({\n      id: m.id, label: m.label, root: posix.join(base, m.dir),\n      keychainService: m.service, ...(m.account ? { keychainAccount: m.account } : {}),\n    }));\n  }\n  if (platform === 'win32') {\n    return WIN.map((w) => ({\n      id: w.id, label: w.label, root: win32.join(w.base === 'local' ? winLocal(home, env) : winRoaming(home, env), w.dir),\n    }));\n  }\n  if (platform === 'linux') {\n    const config = linuxConfigHome(home, env);\n    return LINUX.map((l) => {\n      const brand = BRANDS[l.brand];\n      const apps = [...new Set<string>([...brand.apps, 'chromium', 'chrome'])];\n      return {\n        id: l.id, label: brand.label, root: posix.join(l.base === 'config' ? config : home, l.dir),\n        secretApplications: apps,\n        kwallet: { folder: `${brand.kwallet} Keys`, entry: `${brand.kwallet} Safe Storage` },\n      };\n    });\n  }\n  return [];\n}"
  ],
  [
    120,
    133,
    "export function firefoxRoots(platform: NodeJS.Platform, home: string, env: DetectEnv): string[] {\n  if (platform === 'darwin') return [posix.join(home, 'Library', 'Application Support', 'Firefox')];\n  if (platform === 'win32') return [win32.join(winRoaming(home, env), 'Mozilla', 'Firefox')];\n  if (platform === 'linux') {\n    return [\n      posix.join(linuxConfigHome(home, env), 'mozilla', 'firefox'),\n      posix.join(home, '.mozilla', 'firefox'),\n      posix.join(home, 'snap', 'firefox', 'common', '.mozilla', 'firefox'),\n      posix.join(home, '.var', 'app', 'org.mozilla.firefox', '.mozilla', 'firefox'),\n      posix.join(home, '.var', 'app', 'org.mozilla.firefox', 'config', 'mozilla', 'firefox'),\n    ];\n  }\n  return [];\n}"
  ]
];
const [copy, generated, casesFile] = process.argv.slice(2);
const source = readFileSync(copy, 'utf8').replaceAll('\r\n', '\n').split('\n');
for (const [start, end, body] of pieces) {
  const matches = source.flatMap((_, i) =>
    source.slice(i, i + end - start + 1).join('\n') === body ? [i + 1] : []);
  if (matches.length !== 1 || matches[0] !== start) {
    throw new Error(`Expected catalog.ts lines ${start}-${end} exactly once, found ${matches}`);
  }
  console.error(`source: catalog.ts ${start}-${end} matches 8bd72631 once`);
}

const prelude = "import { posix, win32 } from 'node:path';";
const { writeFileSync } = await import('node:fs');
writeFileSync(generated, [prelude, ...pieces.map(p => p[2]), 'export { MAC, BRANDS, LINUX };'].join('\n'));
const { chromiumCandidates, firefoxRoots, MAC, BRANDS, LINUX } = await import(pathToFileURL(generated));
const brandNames = ['Chrome', 'Microsoft Edge', 'Brave', 'Vivaldi', 'Opera', 'Chromium', 'Whale'];
const brandKeys = ['chrome', 'edge', 'brave', 'vivaldi', 'opera', 'chromium', 'whale'];
const appNames = ['chrome', 'edge', 'microsoft-edge', 'brave', 'vivaldi', 'opera', 'chromium', 'whale'];
const code = (values, value) => {
  const index = values.indexOf(value);
  if (index < 0) throw new Error(`Unexpected catalog value ${value}`);
  return index;
};
const encode = value => Buffer.from(value).toString('hex');
const decode = value => value === '-' ? '' : Buffer.from(value, 'hex').toString('utf8');
for (const cs of JSON.parse(readFileSync(casesFile, 'utf8'))) {
  if (cs.kind === 'T') {
    const { i, brand, k } = cs;
    const raw = BRANDS[brandKeys[brand]];
    const apps = raw ? [...new Set([...raw.apps, 'chromium', 'chrome'])].map(a => code(appNames, a)) : [];
    console.log([Number(!!MAC[i]?.account), LINUX[i] ? code(brandKeys, LINUX[i].brand) : -1,
      apps.length, apps[k] ?? -1].join('|'));
    continue;
  }

  const platform = ['darwin', 'linux', 'win32'][cs.platform] ?? 'freebsd';
  const home = decode(cs.home);
  const env = { LOCALAPPDATA: decode(cs.local), APPDATA: decode(cs.roaming), XDG_CONFIG_HOME: decode(cs.xdg) };
  const chromium = chromiumCandidates(platform, home, env);
  const firefox = firefoxRoots(platform, home, env);
  const fields = [chromium.length, firefox.length, firefox.map(encode).join(',')];
  for (const record of chromium) {
    const { id, label, root, keychainService, keychainAccount, secretApplications, kwallet } = record;
    fields.push(id, label, encode(root));
    if (platform === 'darwin') {
      if (keychainAccount !== undefined && keychainAccount !== label) throw new Error('Unexpected account text');
      fields.push(keychainService, Number(keychainAccount !== undefined));
    }
    if (platform === 'linux') {
      const wallet = code(brandNames.map(name => name + ' Keys'), kwallet.folder);
      if (kwallet.entry !== brandNames[wallet] + ' Safe Storage') throw new Error('Unexpected wallet entry');
      fields.push(code(brandNames, label), wallet, secretApplications.map(app => code(appNames, app)).join(','));
    }
  }
  console.log(fields.join('|'));
}

// LMAP-O: assert the pinned source ranges, then run those TypeScript lines behind fake fs hooks.
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { stripTypeScriptTypes } from 'node:module';
import { join, posix, win32 } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const path = 'src/backend/claude-channels.ts';
const source = lair === '-'
  ? execFileSync('git', ['-C', '/Users/spica4345/Projects/lair', 'show', 'ebf521df:' + path], { encoding: 'utf8' })
  : readFileSync(join(lair, path), 'utf8');
const ranges = [
  [10, 19, 'b7bd6953ac5e'], [22, 33, '0a5c3247a867'], [35, 54, '36a622cbbf3e'],
  [57, 69, '4292359b68ff'], [72, 91, 'e3a1297914d1'], [94, 120, 'a171f129070f'],
];
const parts = ranges.map(([first, last, hash]) => {
  const lines = source.split(/\r?\n/).slice(first - 1, last).join('\n');
  if (createHash('sha1').update(lines).digest('hex').slice(0, 12) !== hash)
    throw new Error('Lair source drift at ' + first + '-' + last);
  return lines;
});

const prelude = [
  "import { posix } from 'node:path';",
  'const { dirname, extname, isAbsolute, join, resolve } = posix;',
  'let fs: Map<string, [string, number, string]>;',
  "const homedir = () => '/home';",
  'const lookup = (path: string) => {',
  '  const value = fs.get(resolve(path));',
  "  if (!value) throw new Error('missing');",
  '  return value;',
  '};',
  'const info = (kind: string, size: number) => ({',
  "  isFile: () => kind === 'f' || kind === 'x', isDirectory: () => kind === 'd', size, mtimeMs: 1,",
  '});',
  'const statSync = (path: string) => { const [kind, size] = lookup(path); return info(kind, size); };',
  'const readFileSync = (path: string) => {',
  '  const [kind, , text] = lookup(path);',
  "  if (kind !== 'f') throw new Error('unreadable');",
  '  return text;',
  '};',
  'const readdirSync = (path: string) => {',
  "  if (lookup(path)[0] !== 'd') throw new Error('not a directory');",
  '  const parent = resolve(path);',
  '  return [...fs].filter(([p]) => p !== parent && dirname(p) === parent)',
  '    .map(([p, [kind, size]]) => ({ name: posix.basename(p), ...info(kind, size) }));',
  '};',
].join('\n');
const adapter = [
  'export { PLUGIN_ID, SERVER_NAME, CODE, MAX_FILES, MAX_NAMES, MAX_BYTES, declares };',
  'export function reset(rows: [string, string, number, string][]) {',
  '  fs = new Map(rows.map(([p, k, n, t]) => [p, [k, n, t]]));',
  '  pluginsByList.clear();',
  '  mcpFiles.clear();',
  '}',
].join('\n');
const moduleSource = [prelude, ...parts, adapter].join('\n\n');
const js = stripTypeScriptTypes(moduleSource);
const ts = await import('data:text/javascript;base64,' + Buffer.from(js).toString('base64'));

const list = a => a.join(',');
const hexNames = a => list(a.map(s => Buffer.from(s).toString('hex')));
function verdict(c) {
  switch (c.p) {
    case 'P': return +ts.PLUGIN_ID.test(c.name);
    case 'S': return +ts.SERVER_NAME.test(c.name);
    case 'E': return +ts.CODE.has(posix.extname(c.name).toLowerCase());
    case 'T':
      if (c.max !== ts.MAX_BYTES) return +(c.size <= c.max && c.text.includes('claude/channel'));
      ts.reset([['/sample', 'f', c.size, c.text]]);
      return +ts.declares('/sample');
    case 'A':
      return c.dir ? +(c.depth < 1 && c.kind === 0) : c.file && c.code ? 2 : 0;
    case 'W':
      return list(c.ok ? c.words.slice(0, 40).flatMap((s, i) =>
        (c.platform === 0 ? win32 : posix).isAbsolute(s) ? [i] : []) : []);
    case 'I': {
      const picked = [];
      for (const [i, id] of c.ids.entries()) {
        if (c.have + picked.length >= c.max) break;
        if (!c.present[i] && ts.PLUGIN_ID.test(id) && c.arrays[i]) picked.push(i);
      }
      return list(picked);
    }
    case 'C': return list([ts.MAX_FILES, 40, ts.MAX_NAMES, ts.MAX_BYTES, 32]);
    case 'X': {
      const files = [...c.fs];
      if (c.plugins !== null) files.push(['/cfg/plugins/installed_plugins.json', 'f', 1,
        JSON.stringify({ plugins: Object.fromEntries(c.plugins) })]);
      for (const [dir, entries] of c.mcp) {
        const file = posix.join(dir, '.mcp.json');
        files.push([file, 'f', 1, entries === null ? '{' :
          JSON.stringify({ mcpServers: Object.fromEntries(entries) })]);
      }
      ts.reset(files);
      return hexNames(ts.channelPluginIds('/cfg')) + '|' + hexNames(ts.channelMcpjsonServers(c.project));
    }
    default: throw new Error('unknown case ' + c.p);
  }
}
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const result = verdict(c);
  process.stdout.write(result + '\t' + result + '\n');
}

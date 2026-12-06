import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join, posix, win32 } from 'node:path';

if (process.argv[2] === '--unicode-sweep') {
  const hits = [];
  for (let cp = 128; cp <= 0x10ffff; cp++) {
    const lower = String.fromCodePoint(cp).toLowerCase();
    if (lower.length && '.exe'.includes(lower)) hits.push(cp);
  }
  console.log('Unicode lowercase sweep: ' + hits.length + ' non-ASCII mappings to substrings of .exe');
  assert.deepEqual(hits, []);
  process.exit(0);
}

const [lair, casesPath] = process.argv.slice(2);
const lines = readFileSync(join(lair, 'src/backend/engine-locate.ts'), 'utf8').split(/\r?\n/);
const pins = {
  96: 'export function classifyCandidate(candidate: string, win32: boolean): Classified {',
  105: "  if (win32 && extname(resolved).toLowerCase() !== '.exe') {",
  106: '    return { result: /\\.(cmd|bat|ps1)$/i.test(resolved) ? \'shim\' : \'not-exe\' };',
  275: 'export function choiceAttempt(choice: EngineChoice): LocateAttempt<string> {',
  318: 'function classifyNative(spec: LocateSpec, native: string, win32: boolean): Classified {',
  319: '  if (win32 && isAcpEngine(spec.engine) && /\\.[cm]?js$/.test(native) && isFile(native)) return { result: \'found\', real: native };',
  337: 'function resolveChosen(spec: LocateSpec, candidate: string, lines: string[]): ChosenBinary {',
  340: '  if (win32 && isAcpEngine(spec.engine) && /\\.[cm]?js$/i.test(candidate) && isFile(candidate)) {',
  347: "  const shim = found.result === 'shim' || (found.result === 'not-exe' && !extname(candidate));",
  348: '  if (win32 && shim && spec.launcherNatives) {',
  355: '  if (win32 && shim && spec.npm) {',
  365: '  return { result: found.result };',
};
for (const [i, expected] of Object.entries(pins)) assert.equal(lines[i - 1], expected, 'Lair line ' + i);
const source = [[96, 114], [275, 278], [318, 321], [337, 366]].map(([first, last]) => {
  assert.equal(lines[last - 1], '}');
  return lines.slice(first - 1, last).join('\n').replace(/^export /, '');
}).join('\n');
const instantiate = new Function('host', stripTypeScriptTypes(source, { mode: 'strip' }).replace(/^/, 
  'const { extname, dirname, resolve, realPathWithoutTraversal, isFile, lstatSync, isScript, canRun, isAcpEngine, pushLocateResult, hostStyle, packageJson, WireError } = host;\n'
) + '\nreturn { classifyCandidate, classifyNative, choiceAttempt, resolveChosen };');

const codes = ['missing', 'not-exe', 'broken-link', 'shim', 'no-exec', 'found'];
const hex = s => s === undefined ? '-' : 'x' + Buffer.from(s).toString('hex');

function judge(c) {
  const style = c.win ? win32 : posix;
  if (c.kind === 'E') {
    const ext = style.extname(c.path);
    const bytes = Buffer.byteLength(ext);
    if (!bytes) return '0 0';
    const end = Buffer.byteLength(c.path.replace(c.win ? /[/\\]+$/ : /\/+$/, ''));
    return (end - bytes) + ' ' + end;
  }

  const [path] = c.candidate ?? [];
  const launcher = c.launcher ?? [];
  const npm = c.npm ?? [];
  const facts = [c.candidate, ...launcher, ...npm].filter(Boolean);
  const given = p => facts.find(f => f[0] === p);
  const real = p => facts.find(f => f[1] === p);
  const log = [];
  const root = c.root ? 'package-root' : undefined;
  class WireError extends Error {}
  const fns = instantiate({
    extname: style.extname, dirname: style.dirname, resolve: p => p,
    realPathWithoutTraversal: p => given(p)[2] ? given(p)[1] : undefined,
    isFile: p => Boolean(real(p)?.[3] ?? given(p)?.[7]),
    lstatSync: p => ({ isSymbolicLink: () => Boolean(given(p)[4]) }),
    isScript: p => Boolean(real(p)[5]), canRun: p => Boolean(real(p)[6]),
    isAcpEngine: () => c.acp,
    pushLocateResult: (out, p, result) => out.push(hex(p), codes.indexOf(result)),
    hostStyle: () => ({ win32: c.win }),
    packageJson: (_style, folder, scope, name) => {
      assert.deepEqual([folder, scope, name], [style.dirname(path), '@scope', 'launcher']);
      return root;
    },
    WireError,
  });
  const spec = {
    launcherNatives: c.launcher == null ? undefined : folder => {
      assert.equal(folder, style.dirname(path));
      return launcher.map(f => f[0]);
    },
    npm: c.npm == null ? undefined : {
      scope: '@scope', name: 'launcher',
      natives: r => {
        assert.equal(r, root);
        return npm.map(f => f[0]);
      },
    },
  };
  if (c.kind === 'A') {
    const a = fns.choiceAttempt({
      binary: c.binary ? 'binary' : undefined, explicitUnusable: c.explicit,
      detailI18n: c.i18n ? 'message-key' : undefined, detail: 'detail',
    });
    return a.ok ? '1 0 0' : [0, +a.retry, a.error instanceof WireError ? 1 : 2].join(' ');
  }
  if (c.kind === 'C' || c.kind === 'N') {
    const r = c.kind === 'C' ? fns.classifyCandidate(path, c.win) : fns.classifyNative(spec, path, c.win);
    const code = c.kind === 'N' && r.real === path ? 6 : codes.indexOf(r.result);
    return [code, hex(r.real)].join(' ');
  }
  assert.equal(c.kind, 'S');
  const r = fns.resolveChosen(spec, path, log);
  return [codes.indexOf(r.result), hex(r.binary), hex(r.npmRoot), ...log].join(' ');
}

for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) console.log(judge(c));

import assert from 'node:assert/strict';
import fs from 'node:fs';
import { posix as path } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, mode, wire, ...outputs] = process.argv.slice(2);
const file = 'src/server/buildinfo.ts';
const lines = fs.readFileSync(path.join(lair, file), 'utf8').split(/\r?\n/);
const pinned = [
  [28, "function packageRoot(): string | null {\n  const dist = join(__dirname, '..');\n  const app = join(dist, '..');\n  if (basename(dist) !== 'dist' || basename(app) !== 'app') return null;\n  return join(app, '..');\n}"],
  [44, "export function loadBuildInfo(root: string | null): ServerBuildInfo | null {\n  if (!root) return null;\n  const path = join(root, 'build.json');\n  let raw: unknown;\n  try { raw = JSON.parse(readFileSync(path, 'utf8')); } catch (error) {\n    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return null;\n    throw new Error(`build.json 을 읽지 못했어(${path}): ${(error as Error).message}`);\n  }\n  const value = raw as Record<string, unknown>;\n  if (!value || typeof value !== 'object' || value.kind !== 'server') return null;\n  const { build, release, version, storeVersion, platform, updateFeed } = value;\n  if (typeof build !== 'string' || !build || typeof version !== 'string' || typeof platform !== 'string'\n    || !Number.isInteger(release) || (release as number) < 1 || !Number.isInteger(storeVersion) || (storeVersion as number) < 0) {\n    throw new Error(`build.json 모양이 맞지 않아(${path}).`);\n  }\n  return { root, build, release: release as number, version, storeVersion: storeVersion as number, platform, ...(typeof updateFeed === 'string' ? { updateFeed } : {}) };\n}"],
  [63, "export function describeInstall(info: ServerBuildInfo | null = readBuildInfo()): InstallLocation | null {\n  if (!info) return null;\n  const versions = dirname(info.root);\n  if (basename(versions) !== 'versions') return null;\n  const installDir = dirname(versions);\n  return { installDir, currentTarget: readCurrentTarget(installDir), runningFolder: basename(info.root) };\n}"],
  [72, "export function readCurrentTarget(installDir: string): string | null {\n  const link = join(installDir, 'current');\n  try {\n    if (!lstatSync(link).isSymbolicLink()) return null;\n    const target = readlinkSync(link);\n    const parts = target.split('/').filter(Boolean);\n    return parts.length === 2 && parts[0] === 'versions' ? parts[1]! : null;\n  } catch { return null; }\n}"],
];
const source = pinned.map(([start, snippet]) => snippet.split('\n').map((line, i) => {
  assert.equal(lines[start + i - 1], line, `${file}:${start + i}`);
  return lines[start + i - 1];
}).join('\n')).join('\n').replace(/^export /gm, '');
const createOracle = new Function('__dirname', 'basename', 'dirname', 'join',
  'readFileSync', 'lstatSync', 'readlinkSync',
  stripTypeScriptTypes(source) + '\nreturn {packageRoot, loadBuildInfo, describeInstall, readCurrentTarget};');
function oracle({directory, raw, target, link = true, missing = false} = {}) {
  return createOracle(directory, path.basename, path.dirname, path.join,
    () => {
      if (missing) throw Object.assign(new Error('missing'), {code: 'ENOENT'});
      return JSON.stringify(raw);
    },
    () => ({isSymbolicLink: () => link}),
    () => {
      if (target === undefined) throw new Error('missing link');
      return target;
    });
}

const wireLines = [];
const expected = [];
const counts = {};
const hex = s => Buffer.from(s).toString('hex') || '-';
function add(kind, args, answer) {
  wireLines.push([kind, ...args].join(' '));
  expected.push(answer);
  counts[kind] = (counts[kind] ?? 0) + 1;
}

const minimum = -(1n << 63n);
const maximum = (1n << 63n) - 1n;
const pack = value => {
  if (!Number.isInteger(value)) return [false, 0n];
  const integer = BigInt(value);
  assert.ok(integer >= minimum && integer <= maximum);
  return [true, integer];
};
function build(raw, abi) {
  let result;
  try {
    result = oracle({raw}).loadBuildInfo('/pkg');
  } catch (error) {
    assert.match(error.message, /^build\.json 모양이 맞지 않아/);
    result = undefined;
  }
  const verdict = result === null ? 0 : result === undefined ? 2 : 1;
  if (verdict === 1) {
    const { build, release, version, storeVersion, platform, updateFeed } = raw;
    assert.deepEqual(result, {root: '/pkg', build, release, version, storeVersion, platform,
      ...(typeof updateFeed === 'string' ? {updateFeed} : {})});
  }
  const [releaseInt, release] = abi?.release ?? pack(raw?.release);
  const [storeInt, store] = abi?.store ?? pack(raw?.storeVersion);
  const shape = typeof raw?.build === 'string' && raw.build !== '' &&
    typeof raw?.version === 'string' && typeof raw?.platform === 'string' && releaseInt && storeInt;
  const flags = raw?.kind !== 'server' ? 0 : shape ? 2 : 1;
  add(abi ? 'abi' : 'build', [flags, release, store], verdict);
}

const sample = {kind: 'server', build: '빌드', version: '', platform: '', release: 1, storeVersion: 0};
const doubles = [undefined, null, '1', false, -1, 0, 1, 1.5, Number(minimum),
  Number(maximum - 1023n)];
for (const kind of ['server', 'client', undefined, null])
  for (const name of ['빌드', '', 4])
    for (const version of ['', undefined])
      for (const platform of ['', false])
        for (const release of doubles)
          for (const storeVersion of doubles)
            for (const updateFeed of [undefined, '', 'https://example.test', 4])
              build({kind, build: name, version, platform, release, storeVersion, updateFeed});
for (const raw of [null, [], {}, 'server', 1, false]) build(raw);

// Exact i64 wire values. For MAX the oracle uses the nearby in-range double,
// and a fractional value supplies the oracle's false-integer case.
for (const key of ['release', 'storeVersion']) {
  for (const value of [minimum, -1n, 0n, 1n, maximum])
    for (const isInt of [false, true]) {
      const number = value === maximum ? Number(maximum - 1023n) : Number(value);
      build({...sample, [key]: isInt ? number : 1.5},
        {[key === 'release' ? 'release' : 'store']: [isInt, value]});
    }
}
for (const boundary of [2 ** 63, -(2 ** 63) - 2048, 1e30]) {
  const raw = {...sample, storeVersion: boundary};
  if (boundary >= 0) assert.equal(oracle({raw}).loadBuildInfo('/pkg').storeVersion, boundary);
  else assert.throws(() => oracle({raw}).loadBuildInfo('/pkg'), /모양이 맞지 않아/);
}
assert.equal(oracle({missing: true}).loadBuildInfo('/pkg'), null);
assert.equal(oracle().loadBuildInfo(null), null);
assert.equal(oracle({target: 'versions/x', link: false}).readCurrentTarget('/pkg'), null);
assert.equal(oracle().readCurrentTarget('/pkg'), null);

for (const prefix of ['/', '/포장/', 'relative/', './', '//', '']) {
  for (const app of ['app', 'App', 'appx', '']) {
    for (const dist of ['dist', 'Dist', 'distx', '']) {
      const directory = prefix + [app, dist, 'server'].filter(Boolean).join('/');
      const distPath = path.join(directory, '..');
      const appPath = path.join(distPath, '..');
      const root = oracle({directory}).packageRoot();
      if (root !== null) assert.equal(root, path.join(appPath, '..'));
      add('root', [hex(path.basename(distPath)), hex(path.basename(appPath))], Number(root !== null));
    }
  }
}

const longName = '😀한'.repeat(1400);
for (const root of ['', '/', 'versions', '/versions', '판']) {
  assert.equal(oracle().describeInstall({root}), null);
  add('install', [hex(root)], -1);
}
for (const prefix of ['', '/', '//', '///', '////', './', '상위/', '/tmp//', longName + '///']) {
  for (const parent of ['versions', 'versionS', 'versionsx', '']) {
    for (const name of ['', 'v1', '😀', '..', longName]) {
      for (const slash of ['/', '///']) {
        const root = prefix + parent + slash + name + (name ? slash : '');
        const info = oracle().describeInstall({root});
        if (info) assert.equal(info.runningFolder, path.basename(root));
        const offset = info === null ? -1 : info.installDir === '.' && !root.startsWith('./') ? 0
          : Buffer.byteLength(info.installDir);
        if (info && offset > 0) assert.ok(root.startsWith(info.installDir));
        add('install', [hex(root)], offset);
      }
    }
  }
}
for (const target of ['', '/', 'versions', '판', 'versions/판', 'versions/판/extra']) {
  const answer = oracle({target}).readCurrentTarget('/pkg');
  add('current', [hex(target)], answer === null ? -1 : 9);
}
for (const prefix of ['', '/', '////']) {
  for (const first of ['', 'versions', 'versionS', 'versionsx', longName]) {
    for (const second of ['', '판', '.', '..', '\\x', longName]) {
      for (const third of ['', 'extra']) {
        for (const separator of ['/', '///']) {
          const target = prefix + [first, second, third].join(separator) + prefix;
          const answer = oracle({target}).readCurrentTarget('/pkg');
          const trimmed = target.replace(/\/+$/, '');
          const offset = answer === null ? -1 : Buffer.byteLength(trimmed) - Buffer.byteLength(answer);
          add('current', [hex(target)], offset);
        }
      }
    }
  }
}

if (mode === 'prepare') {
  fs.writeFileSync(wire, wireLines.join('\n') + '\n');
  console.log(`Lair 509849fc: ${expected.length} wire cases ${JSON.stringify(counts)}`);
  console.log('Lair host checks: 3 out-of-i64 numbers, 4 host branches');
} else {
  assert.equal(mode, 'compare');
  const reports = outputs.map(file => {
    const answers = fs.readFileSync(file, 'utf8').trimEnd().split('\n').map(Number);
    assert.equal(answers.length, expected.length, file);
    let differences = 0;
    const examples = [];
    for (const [i, answer] of answers.entries()) {
      if (answer !== expected[i]) {
        differences++;
        if (examples.length < 4) examples.push({i, wire: wireLines[i].slice(0, 120), answer, expected: expected[i]});
      }
    }
    return {differences, examples};
  });
  console.log(JSON.stringify(reports));
}

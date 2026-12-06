// LMAP-MN judge. Usage: node judge.mjs <Lair source dir | ''> <seed> <random rounds>
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [copy, seed, rounds] = process.argv.slice(2);
function read(file, expected) {
  const path = 'src/backend/' + file + '.ts';
  const source = copy ? readFileSync(join(copy, path), 'utf8') : execFileSync(
    'git', ['-C', join(homedir(), 'Projects/lair'), 'show', 'b7af0679:' + path], { encoding: 'utf8' });
  const lines = source.split(/\r?\n/);
  for (const [n, line] of Object.entries(expected)) assert.equal(lines[n - 1], line, path + ':' + n);
  return lines;
}

const indexSource = read('workspace-index', {
  "9": "const MAX_EVENT_NAMES = 500;",
  "26": "const VISITED_USABLE_RATIO = 0.9;",
  "31": "export class WorkspaceIndex {",
  "47": "  constructor(private root: string) {",
  "55": "  usable(): boolean { return !this.disposed && !this.truncated && !this.settledOver; }",
  "63": "  update(names: Set<string> | null, hidden = 0): Promise<void> {",
  "75": "    if (!pending.rebuild) {",
  "76": "      pending.hidden += hidden;",
  "77": "      if (names === null) pending.rebuild = true;",
  "78": "      else for (const name of names) pending.names.add(name);",
  "79": "      if (pending.rebuild || pending.names.size > MAX_EVENT_NAMES) { pending.rebuild = true; pending.names = new Set(); }",
  "108": "  private overLimit(): boolean { return this.visited > MAX_ENTRIES * VISITED_USABLE_RATIO; }",
  "111": "    if (this.disposed || this.truncated || this.settledOver) return;",
  "113": "      if (rebuild) return await this.build();",
  "117": "      if (this.overLimit()) return await this.build();",
  "120": "        if (!listable(raw)) continue;",
  "121": "        const parts = nameParts(raw).filter(Boolean);",
  "125": "        const info = await lstat(path).catch(() => null);",
  "127": "        if (info?.isDirectory() && !info.isSymbolicLink() && SKIPPED_DIRECTORIES.has(parts[parts.length - 1])) {",
  "129": "          if (this.files.delete(relative)) this.visited = Math.max(0, this.visited - 1);",
  "130": "          if (this.dirs.has(relative)) this.removeTree(relative);",
  "133": "        if (info?.isFile() && parts.length <= MAX_DEPTH + 1 && await isPlainPath(path, this.root)) {",
  "135": "          if (this.dirs.has(relative)) this.removeTree(relative);",
  "136": "          if (!this.files.has(relative)) this.visited++;",
  "139": "        } else if (info?.isDirectory() && !info.isSymbolicLink()) {",
  "140": "          if (parts.length <= MAX_DEPTH) {",
  "142": "            const scan = await scanFiles(this.root, path, parts.length);",
  "145": "            this.removeTree(relative);",
  "147": "            this.visited += 1 + scan.visited;",
  "148": "            if (scan.truncated || stat.truncated) this.truncated = true;",
  "151": "            this.removeTree(relative);",
  "152": "            if (await isPlainPath(path, this.root)) this.truncated = true;",
  "154": "        } else this.removeGone(relative);",
  "156": "        if (this.overLimit()) return await this.build();",
  "163": "    this.files.set(file.relative, file);",
  "164": "    for (let at = file.relative.indexOf(sep); at > 0; at = file.relative.indexOf(sep, at + 1)) this.dirs.add(file.relative.slice(0, at));",
  "169": "    const below = relative + sep;",
  "170": "    for (const key of this.files.keys()) if (key === relative || key.startsWith(below)) this.files.delete(key);",
  "171": "    for (const key of this.dirs) if (key === relative || key.startsWith(below)) this.dirs.delete(key);",
  "176": "    if (this.files.delete(relative)) { this.visited = Math.max(0, this.visited - 1); return; }",
  "177": "    if (this.dirs.has(relative)) this.removeTree(relative);"
});
const scanSource = read('workspace-scan', {
  "6": "export const SKIPPED_DIRECTORIES = new Set(['node_modules', '__pycache__', 'venv']);",
  "7": "export const MAX_DEPTH = 12;",
  "8": "export const MAX_ENTRIES = 20000;",
  "9": "export const SCAN_TIME_MS = 1500;",
  "10": "export const STAT_TIME_MS = 1500;",
  "11": "export const STAT_BATCH = 64;",
  "12": "",
  "13": "export type ScannedFile = { path: string; relative: string; name: string };",
  "14": "",
  "15": "export type IndexedFile = ScannedFile & { size: number; modifiedAt: string; modifiedMs: number };",
  "16": "",
  "17": "/** 상대 경로를 이름 조각으로 나눈다. Windows 에서만 \\ 와 / 를 둘 다 구분자로 보고, 그 밖에서는 / 로만 나눈다(POSIX 파일명에 \\ 가 들어갈 수 있다). */",
  "18": "export function nameParts(name: string): string[] {",
  "19": "  return name.split(process.platform === 'win32' ? /[\\\\/]/ : '/');",
  "20": "}",
  "21": "",
  "22": "/**",
  "23": " * 목록에 나올 수 있는 변경인지. 훑기와 같게, 조상 조각(마지막 제외)에 점 이름이나 의존성 폴더가 있으면 아니고,",
  "24": " * 마지막 조각은 점 이름일 때만 아니다. 마지막 조각이 의존성 폴더 이름이면 폴더인지 파일인지 알 수 없어 여기서는 통과시키고 호출자가 lstat 로 판단한다.",
  "25": " * 감시가 넘기는 이름은 감시 폴더 기준 상대 경로다.",
  "26": " */",
  "27": "export function listable(name: string): boolean {",
  "28": "  const parts = nameParts(name).filter(Boolean);",
  "29": "  const last = parts.length - 1;",
  "30": "  return !parts.some((part, at) => at < last ? part.startsWith('.') || SKIPPED_DIRECTORIES.has(part) : part.startsWith('.'));",
  "31": "}",
  "32": "",
  "33": "/**"
});

function load(source) {
  return import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(source)));
}

const { SKIPPED_DIRECTORIES, MAX_DEPTH, MAX_ENTRIES, nameParts, listable } =
  await load(scanSource.slice(5, 31).join('\n'));
const stalled = new Promise(() => {});
const deps = { SKIPPED_DIRECTORIES, MAX_DEPTH, MAX_ENTRIES, nameParts, listable, join, sep: '/',
  scanFiles: () => stalled };
globalThis.__wsindexplan = deps;
// Node strips types without lowering TypeScript parameter properties.
const indexBody = indexSource.slice(25, 179).join('\n')
  .replace('constructor(private root: string) {', 'constructor(root: string) {\n    this.root = root;');
const { WorkspaceIndex } = await load(
  'const { SKIPPED_DIRECTORIES, MAX_DEPTH, MAX_ENTRIES, nameParts, listable, join, sep } = globalThis.__wsindexplan;\n' +
  ['lstat', 'isPlainPath', 'scanFiles', 'statFiles'].map(name =>
    'const ' + name + ' = (...args) => globalThis.__wsindexplan.' + name + '(...args);').join('\n') + '\n' +
  indexSource[8] + '\nconst live = new Map();\n' + indexBody);

const fixtures = [];
const hex = s => Buffer.from(s).toString('hex') || '-';
const bytes = s => Buffer.byteLength(s);
const names = text => text.split('\n').slice(0, -1);
const linesOf = items => items.map(name => name + '\n').join('');
const emit = (label, fields, expected) => fixtures.push({ label, input: fields.join(' '), expected: String(expected) });

function refMerge(pending, hidden, rebuild, add, addHidden) {
  if (rebuild) return [1, hidden, 0];
  hidden += addHidden;
  if (add === null) return [1, hidden, 0];
  const distinct = new Set(), triples = [];
  for (const [src, text] of [pending, add].entries()) {
    let start = 0;
    for (const name of names(text)) {
      const end = start + bytes(name);
      if (!distinct.has(name)) {
        distinct.add(name);
        if (distinct.size > 500) return [1, hidden, 0];
        triples.push(src, start, end);
      }
      start = end + 1;
    }
  }
  return [0, hidden, distinct.size, ...triples];
}

function mergeSequence(label, steps, initial = '') {
  const index = new WorkspaceIndex('/root');
  let pending = initial, hidden = 0, rebuild = 0, done;
  if (initial) done = index.update(new Set(names(initial)));
  for (const [add, addHidden] of steps) {
    const expected = refMerge(pending, hidden, rebuild, add, addHidden);
    emit(label, ['M', hex(pending), hidden, +rebuild, hex(add ?? ''), +(add === null), addHidden], expected);
    const update = index.update(add === null ? null : new Set(names(add)), addHidden);
    done ??= update;
    assert.equal(update, done);
    const [rebuilt, sum, count, ...positions] = expected;
    const sources = [Buffer.from(pending), Buffer.from(add ?? '')];
    const merged = Array.from({ length: count }, (_, i) => {
      const [src, start, end] = positions.slice(i * 3, i * 3 + 3);
      return sources[src].subarray(start, end).toString();
    });
    assert.deepEqual([+index.queued.rebuild, index.queued.hidden, [...index.queued.names]], [rebuilt, sum, merged]);
    pending = linesOf(merged);
    ({ hidden, rebuild } = index.queued);
  }
  index.dispose();
}

function refClassify(listable, depth, kind, skipped, plain, file, dir) {
  if (!listable || !depth) return 0;
  if (kind === 1 && skipped) return 1 | (file ? 16 : 0) | (dir ? 8 : 0);
  if (kind === 2 && depth <= 13 && plain) return 2 | (dir ? 8 : 0) | (!file || dir ? 32 : 0);
  if (kind === 1) return depth <= 12 ? 3 : 12 | (plain ? 64 : 0);
  return 5 | (file ? 16 : dir ? 8 : 0);
}

function refPlainNeeded(listable, depth, kind, skipped) {
  return +(listable && depth > 0 && (kind === 2 && depth <= 13 || kind === 1 && !skipped && depth > 12));
}

const refOverLimit = (visited, limit) => +(visited * 10 > limit * 9);
const refUsable = (disposed, truncated, settledOver) => +(!disposed && !truncated && !settledOver);
function refRemoveTreePick(keys, relative) {
  const flags = names(keys).map(key => +(key === relative || key.startsWith(relative + '/')));
  return [flags.length, flags.reduce((a, b) => a + b, 0), ...flags];
}

function refPutDirs(relative) {
  const ends = [];
  for (let at = relative.indexOf('/'); at > 0; at = relative.indexOf('/', at + 1)) {
    ends.push(bytes(relative.slice(0, at)));
  }
  return [ends.length, ...ends];
}

const prefixes = relative => refPutDirs(relative).slice(1).map(end => Buffer.from(relative).subarray(0, end).toString());
function file(relative) {
  return { relative, path: join('/root', relative), name: relative.split('/').at(-1),
    size: 42, modifiedAt: new Date(0).toISOString(), modifiedMs: 0 };
}

function fresh() {
  const index = new WorkspaceIndex('/root');
  index.dispose();
  index.disposed = false;
  return index;
}

function put(files, dirs, entry) {
  files.set(entry.relative, entry);
  for (const dir of prefixes(entry.relative)) dirs.add(dir);
}

function removeTree(files, dirs, relative) {
  for (const container of [files, dirs]) {
    const keys = [...container.keys()];
    const flags = refRemoveTreePick(linesOf(keys), relative).slice(2);
    keys.forEach((key, i) => { if (flags[i]) container.delete(key); });
  }
}

async function reflectCase(raw, kind, plain, hasFile, hasDir, facts) {
  const index = fresh();
  const parts = nameParts(raw).filter(Boolean);
  const relative = parts.join('/');
  const path = join('/root', relative);
  const fixtureTable = new Map([[path, kind]]);
  const scanned = [file(relative + '/new😀/leaf')];
  const log = { plain: [], scan: [], stat: [], build: 0 };
  deps.lstat = async requested => {
    const kind = fixtureTable.get(requested);
    if (!kind) throw new Error('missing');
    return { isDirectory: () => kind === 1 || kind === 3, isFile: () => kind === 2,
      isSymbolicLink: () => kind === 3, size: 42, mtime: new Date(0), mtimeMs: 0 };
  };
  deps.isPlainPath = async (...args) => { log.plain.push(args); return !!plain; };
  deps.scanFiles = async (...args) => {
    log.scan.push(args);
    return { files: scanned, visited: facts.scanVisited, truncated: facts.scanTruncated };
  };
  deps.statFiles = async entries => {
    log.stat.push(entries);
    return { entries: scanned, truncated: facts.statTruncated };
  };
  index.build = async () => { log.build++; };

  if (hasFile) index.files.set(relative, file(relative));
  if (hasDir) {
    index.dirs.add(relative);
    index.dirs.add(relative + '/old');
    const child = file(relative + '/old/leaf');
    index.files.set(child.relative, child);
  }
  index.files.set('untouched', file('untouched'));
  index.visited = facts.visited;
  const files = new Map(index.files), dirs = new Set(index.dirs);
  const expected = { plain: [], scan: [], stat: [], build: 0 };
  let visited = index.visited, truncated = false;
  if (facts.rebuild) {
    expected.build++;
  } else {
    visited += facts.hidden;
    if (refOverLimit(visited, MAX_ENTRIES)) {
      expected.build++;
    } else {
      const f = [+listable(raw), parts.length, kind, +SKIPPED_DIRECTORIES.has(parts.at(-1)), plain, hasFile, hasDir];
      const code = refClassify(...f);
      const action = code & 7;
      if (refPlainNeeded(...f.slice(0, 4))) expected.plain.push([path, '/root']);
      if (code & 16) {
        files.delete(relative);
        visited = Math.max(0, visited - 1);
      }
      if (code & 8 || action === 3) removeTree(files, dirs, relative);
      if (code & 32) visited++;
      if (action === 2) {
        files.delete(relative);
        put(files, dirs, file(relative));
      }
      if (action === 3) {
        expected.scan.push(['/root', path, parts.length]);
        expected.stat.push(scanned);
        for (const entry of scanned) put(files, dirs, entry);
        visited += 1 + facts.scanVisited;
      }
      truncated = !!(code & 64) || action === 3 && (facts.scanTruncated || facts.statTruncated);
      if (action !== 1 && !truncated && refOverLimit(visited, MAX_ENTRIES)) expected.build++;
    }
  }
  await index.reflect(new Set([raw]), facts.rebuild, facts.hidden);
  assert.deepEqual([...index.files], [...files], raw);
  assert.deepEqual([...index.dirs], [...dirs], raw);
  assert.deepEqual([index.visited, index.truncated, log], [visited, truncated, expected], raw);
  deps.scanFiles = () => stalled;
}

function treeCase(label, keys, relative) {
  const expected = refRemoveTreePick(keys, relative);
  const index = fresh(), entries = names(keys);
  index.files = new Map(entries.map(key => [key, file(key)]));
  index.dirs = new Set(entries);
  index.removeTree(relative);
  const kept = [...new Set(entries.filter((_, i) => !expected[i + 2]))];
  assert.deepEqual([...index.files.keys()], kept);
  assert.deepEqual([...index.dirs], kept);
  emit(label, ['R', hex(keys), hex(relative)], expected);
}

function dirsCase(label, relative) {
  const index = fresh();
  index.put(file(relative));
  assert.deepEqual([...index.dirs], prefixes(relative));
  emit(label, ['D', hex(relative)], refPutDirs(relative));
}

function limitCase(label, visited, limit) {
  const index = fresh();
  index.visited = visited;
  const expected = refOverLimit(visited, limit);
  if (limit === MAX_ENTRIES) assert.equal(+index.overLimit(), expected);
  emit(label, ['V', visited, limit], expected);
}

const eventNames = Array.from({ length: 501 }, (_, i) => 'dir/' + i);
mergeSequence('500 then 501 then rebuild absorbs', [
  [linesOf(eventNames.slice(0, 400)), 1], [linesOf(eventNames.slice(300, 500)), 2],
  [linesOf(eventNames.slice(500)), 3], ['ignored\n', 4], [null, 5],
]);
mergeSequence('null preserves hidden but clears names', [['a\n', 2 ** 40], [null, 2 ** 40]]);
mergeSequence('empty, duplicate, Unicode and unterminated names', [
  ['', 0], ['\né/😀\n한\né/😀\ntail', 0], ['\né/😀\nnew\n', 1],
]);
mergeSequence('duplicate pending offsets', [['é/😀\nnew\n', 1]], '한\n한\né/😀\ntail');
mergeSequence('501 in a single batch', [[linesOf(eventNames), 0]]);

const reflectFacts = { visited: 5, hidden: 0, rebuild: false,
  scanVisited: 2, scanTruncated: false, statTruncated: false };
for (const depth of [0, 1, 12, 13, 14]) {
  for (let kind = 0; kind < 4; kind++) {
    for (let mask = 0; mask < 32; mask++) {
      const [list, skipped, plain, hasFile, hasDir] = Array.from({ length: 5 }, (_, i) => (mask >> i) & 1);
      const f = [list, depth, kind, skipped, plain, hasFile, hasDir];
      emit('classification table', ['C', ...f], refClassify(...f));
      emit('plain-path table', ['P', ...f.slice(0, 4)], refPlainNeeded(...f.slice(0, 4)));
      if (depth) {
        const parts = Array(depth).fill('dir');
        parts[depth - 1] = !list ? '.hidden' : skipped ? 'node_modules' : '😀';
        await reflectCase(parts.join('/'), kind, plain, hasFile, hasDir, reflectFacts);
      }
    }
  }
}
for (let mask = 0; mask < 8; mask++) {
  const flags = Array.from({ length: 3 }, (_, i) => (mask >> i) & 1);
  const index = fresh();
  [index.disposed, index.truncated, index.settledOver] = flags.map(Boolean);
  const expected = refUsable(...flags);
  assert.equal(+index.usable(), expected);
  emit('usability table', ['U', ...flags], expected);
}

for (let visited = 17996; visited <= 18004; visited++) limitCase('90% boundary', visited, MAX_ENTRIES);
limitCase('zero limit', 0, 0);
limitCase('maximum visited and limit', 2 ** 40, 200000);
for (const relative of ['', 'a', 'ab', '/a', 'a//b', 'é/😀/한', 'a/', '/', 'a'.repeat(4095) + '/']) {
  dirsCase('directory boundaries', relative);
  treeCase('tree boundaries', '\na\na/x\nab\nab/x\n/a\né/😀/한\né/😀/한/x\ntail', relative);
}
treeCase('empty keys', '', '');
treeCase('one empty key', '\n', '');
treeCase('unterminated key', 'a', 'a');

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const paths = ['', '/', 'a', 'ab', 'a//b', 'a/b', 'é/😀/한', '/a/b', '.ignore', 'node_modules/pkg'];
const path = () => paths[pick(paths.length)];
for (let r = 0; r < Number(rounds); r++) {
  const label = 'seeded case ' + r;
  const batch = () => linesOf(Array.from({ length: pick(12) }, path)) + path();
  mergeSequence(label, [[batch(), pick(20)], [pick(6) ? batch() : null, pick(20)]]);
  treeCase(label, batch(), path());
  dirsCase(label, path());
  limitCase(label, pick(30000), MAX_ENTRIES);
  if (r % 5 === 0) limitCase(label, pick(200000), pick(200001));

  const depth = [0, 1, 12, 13, 14][pick(5)];
  const parts = Array(depth).fill('dir');
  if (depth) parts[depth - 1] = pick(2) ? 'node_modules' : '😀';
  if (depth && pick(5) === 0) parts[0] = '.hidden';
  await reflectCase(parts.join('/'), pick(4), pick(2), pick(2), pick(2), {
    visited: [0, 10, 17999, 18000, 18001][pick(5)], hidden: pick(3),
    rebuild: pick(20) === 0, scanVisited: pick(4),
    scanTruncated: pick(8) === 0, statTruncated: pick(8) === 0,
  });
}

process.stdout.write(JSON.stringify(fixtures));

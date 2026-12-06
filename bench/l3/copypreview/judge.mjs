import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

// Verbatim excerpts of src/backend/isolated-copy.ts at 8bd72631.
const pinned = [
  [
    16,
    [
      "export const COPY_MAX_FILE = 1024 * 1024;"
    ]
  ],
  [
    18,
    [
      "export const COPY_SKIP_DIRS = ['.git', 'node_modules', '.venv', 'dist', 'build', '.lair-worktrees'];",
      "/** 훑으며 본 항목이 이보다 많으면 멈춘다(끝없이 큰 폴더 보호). */",
      "const VISIT_LIMIT = 200_000;"
    ]
  ],
  [
    23,
    [
      "const PREVIEW_FILE_LIMIT = 10_000;",
      "const PREVIEW_BYTE_LIMIT = 1024 * 1024 * 1024;",
      "const LOSE_NAMES = 10;"
    ]
  ],
  [
    50,
    [
      "const byCodePoint = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);"
    ]
  ],
  [
    52,
    [
      "const absolute = (root: string, path: string) => join(root, ...path.split('/'));"
    ]
  ],
  [
    125,
    [
      "/** root 아래 rel 의 부모 조각을 차례로 본다. 링크이거나 폴더가 아니면 이유, 중간에 없으면 missing(그 아래도 없다). */",
      "async function parentState(root: string, rel: string): Promise<{ ok: true; missing?: true } | { ok: false; reason: string; reasonI18n: WireText; conflictI18n: WireText }> {",
      "  const pieces = rel.split('/');",
      "  let current = root;",
      "  for (let i = 0; i < pieces.length - 1; i++) {",
      "    current = join(current, pieces[i]);",
      "    const info = await lstat(current).catch((error: NodeJS.ErrnoException) => error.code === 'ENOENT' ? null : (() => { throw error; })());",
      "    if (info === null) return { ok: true, missing: true };",
      "    const path = pieces.slice(0, i + 1).join('/');",
      "    if (info.isSymbolicLink()) return { ok: false, reason: `경로(${path})가 링크라서`, reasonI18n: wire('wireWork.worktree.copy.parentLink', { path }), conflictI18n: wire('wireWork.worktree.copy.conflictParentLink', { path }) };",
      "    if (!info.isDirectory()) return { ok: false, reason: `경로(${path})가 폴더가 아니라서`, reasonI18n: wire('wireWork.worktree.copy.parentNotDir', { path }), conflictI18n: wire('wireWork.worktree.copy.conflictParentNotDir', { path }) };",
      "  }",
      "  return { ok: true };",
      "}",
      ""
    ]
  ],
  [
    201,
    [
      "export function manifestCounts(manifest: CopyManifest): { included: number; bytes: number; excluded: number } {",
      "  let included = 0, bytes = 0, excluded = 0;",
      "  for (const entry of manifest.entries) { if (entry.include) { included++; bytes += entry.size; } else excluded++; }",
      "  return { included, bytes, excluded };",
      "}"
    ]
  ],
  [
    211,
    [
      "/** 원래 폴더의 이 경로가 반영할 수 있는 상태인가. changed 는 명세 SHA 와 같을 때만, new 는 같은 경로가 없을 때만. 링크·엇갈림은 이유를 돌려준다. */",
      "async function checkOriginal(sourceRoot: string, path: string, kind: 'changed' | 'new', baselineSha: string | undefined)",
      "  : Promise<{ ok: true; data?: Buffer; mode?: number } | { ok: false; reason: string; reasonI18n: WireText }> {",
      "  const parents = await parentState(sourceRoot, path);",
      "  if (!parents.ok) return { ok: false, reason: `원래 폴더의 ${parents.reason} 반영하지 않아`, reasonI18n: parents.conflictI18n };",
      "  const target = absolute(sourceRoot, path);",
      "  const info = parents.missing ? null : await lstat(target).catch((error: NodeJS.ErrnoException) => error.code === 'ENOENT' ? null : (() => { throw error; })());",
      "  if (kind === 'new') return info === null ? { ok: true } : { ok: false, reason: '원래 폴더에 같은 이름이 있음', reasonI18n: wire('wireWork.worktree.copy.conflictExists') };",
      "  if (info === null) return { ok: false, reason: '원래 폴더에서 그사이 바뀜(파일이 없어졌어)', reasonI18n: wire('wireWork.worktree.copy.conflictGone') };",
      "  if (info.isSymbolicLink()) return { ok: false, reason: '원래 폴더의 같은 경로가 링크로 바뀌어 반영하지 않아', reasonI18n: wire('wireWork.worktree.copy.conflictLinked') };",
      "  if (info.isDirectory()) return { ok: false, reason: '원래 폴더에서 그사이 바뀜(폴더로 바뀌었어)', reasonI18n: wire('wireWork.worktree.copy.conflictNowDir') };",
      "  const read = await readPlain(target, COPY_MAX_FILE);",
      "  if (!read.ok || sha256(read.data) !== baselineSha) return { ok: false, reason: '원래 폴더에서 그사이 바뀜', reasonI18n: wire('wireWork.worktree.copy.conflictChanged') };",
      "  return { ok: true, data: read.data, mode: read.mode };",
      "}"
    ]
  ],
  [
    232,
    [
      "export async function previewApply(sourceRoot: string | undefined, dir: string, manifest: CopyManifest): Promise<{ preview: CopyApplyPreview; planned: Map<string, Planned> }> {",
      "  const planned = new Map<string, Planned>();",
      "  const empty: CopyApplyPreview = { version: '', items: [], deleted: [], skipped: [], write: 0, conflicts: 0 };",
      "  const dirInfo = await lstat(dir).catch(() => undefined);",
      "  if (!dirInfo || dirInfo.isSymbolicLink() || !dirInfo.isDirectory()) return { preview: { ...empty, missing: true }, planned };",
      "  // sourceRoot 가 없으면 원래 폴더는 보지 않는다(정리 미리보기: 원래 폴더가 사라졌어도 잃을 것은 셀 수 있어야 한다).",
      "  const rootInfo = sourceRoot === undefined ? undefined : await lstat(sourceRoot).catch(() => undefined);",
      "  if (sourceRoot !== undefined && (!rootInfo || rootInfo.isSymbolicLink() || !rootInfo.isDirectory() || !samePath(await realpath(sourceRoot), sourceRoot))) {",
      "    return { preview: { ...empty, error: '원래 폴더를 찾을 수 없거나 링크로 바뀌어 반영하지 않아.', errorI18n: wire('wireWork.worktree.copy.errSourceGone') }, planned };",
      "  }",
      "  const scan = await scanFolder(dir, { files: PREVIEW_FILE_LIMIT, bytes: PREVIEW_BYTE_LIMIT });",
      "  if (scan.over) return { preview: { ...empty, error: `복사본이 너무 커져 반영 목록을 만들지 못했어. ${scan.over}`, ...(scan.overPreview ? { errorI18n: scan.overPreview } : {}) }, planned };",
      "  const known = new Map(manifest.entries.map(entry => [entry.path, entry]));",
      "  const present = new Set(scan.items.map(item => item.path));",
      "  const items: CopyApplyItem[] = [];",
      "  const skipped: CopyApplyPreview['skipped'] = [];",
      "  const excludedAbove = (path: string): ManifestEntry | undefined => {",
      "    const pieces = path.split('/');",
      "    for (let i = 1; i < pieces.length; i++) { const above = known.get(pieces.slice(0, i).join('/')); if (above && !above.include) return above; }",
      "    return undefined;",
      "  };",
      "  for (const item of scan.items) {",
      "    const entry = known.get(item.path);",
      "    if (!item.include) {",
      "      // 규칙 폴더(복사본 안 node_modules 등)와 이미 명세에서 뺀 것은 말하지 않는다. 반영하지 못하는 복사본 파일만 알린다.",
      "      if (item.dir || (entry && !entry.include)) continue;",
      "      // 안쪽 사유(앱 고정 토막)를 두 언어로 그려 바깥 문장 키에 싣는다. 사유 글만 있고 키가 없으면 키를 달지 않는다.",
      "      const inner = item.reason === undefined ? wireReason(new WireError(wire('wireWork.worktree.copy.reasonNotApplicable'))) : item.reasonI18n ? wireReason(new WireError(item.reasonI18n, item.reason)) : undefined;",
      "      skipped.push({ path: item.path, reason: `${entry ? '바뀐' : '새'} 파일(${item.reason ?? '반영할 수 없어'})이라 반영하지 않아`,",
      "        ...(inner ? { reasonI18n: entry ? wire('wireWork.worktree.copy.skipChanged', inner) : wire('wireWork.worktree.copy.skipNew', inner) } : {}) });",
      "      continue;",
      "    }",
      "    if (entry && !entry.include) {",
      "      // 옛 명세의 키 없는 사유는 번역하지 않고 reason 원문만 보인다.",
      "      const inner = entry.reason === undefined ? wireReason(new WireError(wire('wireWork.worktree.copy.reasonExcluded'))) : entry.reasonI18n ? wireReason(new WireError(entry.reasonI18n, entry.reason)) : undefined;",
      "      skipped.push({ path: item.path, reason: `명세에서 제외였던 경로(${entry.reason ?? '제외'})라 반영하지 않아`, ...(inner ? { reasonI18n: wire('wireWork.worktree.copy.skipExcluded', inner) } : {}) });",
      "      continue;",
      "    }",
      "    const above = entry ? undefined : excludedAbove(item.path);",
      "    if (above) {",
      "      const inner = above.reason === undefined ? wireReason(new WireError(wire('wireWork.worktree.copy.reasonExcluded'))) : above.reasonI18n ? wireReason(new WireError(above.reasonI18n, above.reason)) : undefined;",
      "      skipped.push({ path: item.path, reason: `명세에서 제외한 경로(${above.path}, ${above.reason ?? '제외'}) 아래라 반영하지 않아`, ...(inner ? { reasonI18n: wire('wireWork.worktree.copy.skipExcludedAbove', { ...inner, path: above.path }) } : {}) });",
      "      continue;",
      "    }",
      "    const read = await readPlain(absolute(dir, item.path), COPY_MAX_FILE);",
      "    if (!read.ok) {",
      "      // 링크·일반 파일 아님·큼은 앱이 만든 사유라 키로, OS 오류 원문은 두 언어 모두 그대로 싣는다.",
      "      const inner = read.i18n ? wireReason(new WireError(read.i18n)) : { reason: read.reason, reasonEn: read.reason };",
      "      skipped.push({ path: item.path, reason: `복사본 파일을 읽지 못해 반영하지 않아(${read.reason})`, reasonI18n: wire('wireWork.worktree.copy.skipUnreadable', inner) });",
      "      continue;",
      "    }",
      "    const sha = sha256(read.data);",
      "    if (entry && entry.sha256 === sha) continue;",
      "    const kind = entry ? 'changed' as const : 'new' as const;",
      "    const checked: { ok: true } | { ok: false; reason: string; reasonI18n: WireText } = sourceRoot === undefined ? { ok: true } : await checkOriginal(sourceRoot, item.path, kind, entry?.sha256);",
      "    const row: CopyApplyItem = { path: item.path, kind, size: read.data.length, action: checked.ok ? 'write' : 'conflict', ...(checked.ok ? {} : { reason: checked.reason, reasonI18n: checked.reasonI18n }) };",
      "    items.push(row);",
      "    if (checked.ok) planned.set(item.path, { item: row, sha, mode: read.mode });",
      "  }",
      "  const deleted = manifest.entries.filter(entry => entry.include && !present.has(entry.path)).map(entry => entry.path).sort(byCodePoint);",
      "  const writes = items.filter(row => row.action === 'write');",
      "  const version = createHash('sha256').update(writes.map(row => `${row.kind}\\0${row.path}\\0${planned.get(row.path)!.sha}\\0${row.size}`).join('\\n')).digest('hex');",
      "  return { preview: { version, items, deleted, skipped, write: writes.length, conflicts: items.length - writes.length }, planned };",
      "}"
    ]
  ],
  [
    427,
    [
      "export async function previewClean(dir: string, manifest: CopyManifest): Promise<CopyCleanPreview> {",
      "  const none = { changed: 0, added: 0, lose: { count: 0, names: [] as string[] } };",
      "  const dirInfo = await lstat(dir).catch(() => undefined);",
      "  if (!dirInfo || dirInfo.isSymbolicLink() || !dirInfo.isDirectory()) return { missing: true, ...none };",
      "  const known = new Map(manifest.entries.map(entry => [entry.path, entry]));",
      "  let changed = 0, added = 0, visited = 0;",
      "  const names: string[] = [];",
      "  const namesI18n: WireText[] = [];",
      "  const lose = (label: string, path: string, i18n: WireText) => { if (names.length < LOSE_NAMES) { names.push(`${label} ${path}`); namesI18n.push(i18n); } };",
      "  const stack: string[] = [''];",
      "  try {",
      "    while (stack.length) {",
      "      const rel = stack.pop()!;",
      "      const list = (await readdir(rel ? absolute(dir, rel) : dir)).sort(byCodePoint);",
      "      for (const name of list) {",
      "        if (++visited > VISIT_LIMIT) return { error: `복사본 안 항목이 ${VISIT_LIMIT.toLocaleString('en-US')}개를 넘어 판정하지 못했어. 판정이 불분명해 정리하지 않아.`, errorI18n: wire('wireWork.worktree.copy.errCleanVisit', { limit: VISIT_LIMIT.toLocaleString('en-US') }), ...none };",
      "        const path = rel ? `${rel}/${name}` : name;",
      "        const info = await lstat(absolute(dir, path)).catch(() => undefined);",
      "        if (!info) continue;",
      "        if (info.isSymbolicLink() || (!info.isDirectory() && !info.isFile())) { added++; lose('반영 못 하는 파일', path, wire('wireWork.worktree.lose.copyUnsupported', { path })); continue; }",
      "        if (info.isDirectory()) { stack.push(path); continue; }",
      "        const entry = known.get(path);",
      "        if (!entry || !entry.include) {",
      "          added++;",
      "          if (COPY_SKIP_DIRS.some(skip => path.split('/').includes(skip))) lose('규칙 폴더 안 파일', path, wire('wireWork.worktree.lose.copyRuleDir', { path }));",
      "          else lose('새 파일', path, wire('wireWork.worktree.lose.untracked', { path }));",
      "          continue;",
      "        }",
      "        if (info.size === entry.size) {",
      "          const read = await readPlain(absolute(dir, path), COPY_MAX_FILE);",
      "          if (read.ok && sha256(read.data) === entry.sha256) continue;",
      "        }",
      "        changed++; lose('바뀐 파일', path, wire('wireWork.worktree.lose.copyChanged', { path }));",
      "      }",
      "    }",
      "  } catch (error) { return { error: `복사본을 훑지 못했어(${reasonOf(error)}). 판정이 불분명해 정리하지 않아.`, errorI18n: wire('wireWork.worktree.copy.errCleanScan', { reason: reasonOf(error) }), ...none }; }",
      "  return { changed, added, lose: { count: changed + added, names, namesI18n } };",
      "}"
    ]
  ]
];

const [folder, seed, random] = process.argv.slice(2);
const source = readFileSync(join(folder, 'src/backend/isolated-copy.ts'), 'utf8').split('\n');
for (const [start, lines] of pinned) {
  for (const [offset, line] of lines.entries()) {
    assert.equal(source[start + offset - 1], line, `Lair line ${start + offset}`);
  }
}

const excerpt = (first, last) => source.slice(first - 1, last).join('\n');
const skipExpression = source[450].match(/if \((COPY_SKIP_DIRS\.some\(.*?\))\) lose/)[1];
const oracle = new Function('return ' + stripTypeScriptTypes('((io) => {\n' +
  pinned.map(([, lines]) => lines.join('\n').replace(/^export /gm, '')).join('\n')
  + `
const { join } = io;
const lstat = (...args) => io.lstat(...args);
const readPlain = (...args) => io.readPlain(...args);
const scanFolder = (...args) => io.scanFolder(...args);
const readdir = (...args) => io.readdir(...args);
const realpath = async (p) => p;
const samePath = (a, b) => a === b;
const wire = (key) => key.split('.').at(-1);
const WireError = class { constructor(key) { this.key = key; } };
const wireReason = (error) => ({ key: error.key });
const createHash = () => ({ update: () => ({ digest: () => '' }) });
const sha256 = (data) => data.sha;
const reasonOf = String;
const above = (known, path) => {
${excerpt(248, 252)}
  return excludedAbove(path);
};
const skip = (path) => ${skipExpression};
const capped = (count) => {
  const names = Array(count).fill('');
  const namesI18n = [];
${excerpt(435, 435)}
  lose('', '', '');
  return names.length > count;
};
return { manifestCounts, parentState, checkOriginal, previewApply, previewClean, above, skip, capped };
})`
))();

const io = { join };
const lair = oracle(io);
const stats = (kind, size = 4) => {
  if (!kind) throw Object.assign(new Error('missing'), { code: 'ENOENT' });
  return { isDirectory: () => kind === 1, isSymbolicLink: () => kind === 2,
           isFile: () => kind === 3, size };
};
const read = (ok, equal) => ok ? { ok, data: { sha: equal ? 'base' : 'different', length: 4 }, mode: 0 }
                              : { ok, reason: 'unreadable' };
const hex = (s) => Buffer.from(s).toString('hex');
const strings = (s) => s.map((item) => '@' + hex(item));
const flags = (...values) => values.map(Number);

const cases = [];
function add(op, fields, expected, spec = expected) {
  cases.push({ label: `${op}-${cases.length}`, input: [op, ...fields].join('\t'),
               pinned: String(expected), expected: String(spec) });
}
const entry = (path, include, size = 4) => ({ path, include, size, sha256: 'base' });

function manifestCases(entries, scan, probe) {
  const manifest = { entries };
  const count = lair.manifestCounts(manifest);
  const include = entries.map((row) => Number(row.include));
  add('manifest', [include, entries.map((row) => row.size)], [count.included, count.bytes, count.excluded]);

  const known = new Map(entries.map((row, i) => [row.path, { ...row, i }]));
  let end = 0;
  const ends = entries.map((row) => end += Buffer.byteLength(row.path));
  add('prefix', [hex(probe), hex(entries.map((row) => row.path).join('')), ends, include],
      lair.above(known, probe)?.i ?? -1);
  return (async () => {
    io.lstat = async () => stats(1);
    io.scanFolder = async () => ({ items: scan.map((path) => ({ path, include: false, dir: true })) });
    const { preview } = await lair.previewApply(undefined, '/copy', manifest);
    // Translate Lair's returned paths back to stable positions, consuming duplicate rows in order.
    const pending = entries.map((row, i) => ({ ...row, i })).filter((row) => row.include);
    const pinnedOrder = preview.deleted.map((path) =>
      pending.splice(pending.findIndex((row) => row.path === path), 1)[0].i);
    const present = new Set(scan);
    const specOrder = entries.map((row, i) => ({ ...row, i }))
      .filter((row) => row.include && !present.has(row.path))
      .sort((a, b) => Buffer.compare(Buffer.from(a.path), Buffer.from(b.path))).map((row) => row.i);
    add('deleted', [strings(entries.map((row) => row.path)), include, strings(scan)], pinnedOrder, specOrder);
  })();
}

const parentCodes = { parentLink: 2, parentNotDir: 3 };
const conflictCodes = { conflictParentLink: 1, conflictParentNotDir: 2, conflictExists: 3,
                        conflictGone: 4, conflictLinked: 5, conflictNowDir: 6, conflictChanged: 7 };
async function parentCase(path, parents, kind, fresh, equal) {
  let cursor = 0;
  io.lstat = async () => stats(cursor < parents.length ? parents[cursor++] : kind);
  io.readPlain = async () => read(kind === 3, equal);
  const parent = await lair.parentState('/origin', path);
  const code = parent.ok ? Number(!!parent.missing) : parentCodes[parent.reasonI18n];
  add('parent', [hex(path), parents], code);
  cursor = 0;
  const original = await lair.checkOriginal('/origin', path, fresh ? 'new' : 'changed', 'base');
  add('original', flags(code, fresh, kind, kind === 3 && equal), original.ok ? 0 : conflictCodes[original.reasonI18n]);
}

const skipCodes = { skipNew: 1, skipChanged: 2, skipExcluded: 3, skipExcludedAbove: 4, skipUnreadable: 5 };
const codes = [];
const counts = [0, 0];
async function applyCase(include, dir, status, above, readOk, equal, originalOk) {
  const path = 'd/item';
  const entries = [];
  if (above) entries.push(entry('d', false));
  if (status) entries.push(entry(path, status === 2));
  io.lstat = async (p) => stats(
    p === '/copy' || p === '/origin' || p === '/origin/d' ? 1 : originalOk && !status ? 0 : 3);
  io.readPlain = async (p) => p === '/copy/d/item' ? read(readOk, equal) : read(true, originalOk);
  io.scanFolder = async () => ({ items: [{ path, include, dir }] });
  const { preview } = await lair.previewApply('/origin', '/copy', { entries });
  const [row] = preview.items;
  const [skip] = preview.skipped;
  const code = skip ? skipCodes[skip.reasonI18n] : row
    ? (row.action === 'write' ? 6 : 8) + Number(row.kind === 'changed') : 0;
  add('apply', flags(include, dir, status, above, readOk, equal, originalOk), code);
  codes.push(code);
  counts[0] += preview.write;
  counts[1] += preview.conflicts;
}

const cleanCodes = { copyUnsupported: 1, copyRuleDir: 3, untracked: 4, copyChanged: 5 };
async function cleanCase(path, kind, included, sizeEq, shaEq) {
  // By call order, not by path: a fixture name made of slashes joins back to the copy root.
  let stat = 0;
  let listed = false;
  io.lstat = async () => stat++ === 0 ? stats(1) : stats(kind, sizeEq ? 4 : 5);
  io.readdir = async () => {
    if (listed) return [];
    listed = true;
    return [path];
  };
  io.readPlain = async () => read(true, shaEq);
  const result = await lair.previewClean('/copy', { entries: [entry(path, included)] });
  assert.equal(result.error, undefined);
  const skip = lair.skip(path);
  add('skip', [hex(path)], Number(skip));
  const code = result.lose.count ? cleanCodes[result.lose.namesI18n[0]] : kind === 1 ? 2 : 0;
  add('clean', flags(kind, included, skip, sizeEq, shaEq), code);
}

for (let bits = 0; bits < 64; bits++) {
  const b = (n) => !!(bits & (1 << n));
  for (let status = 0; status < 3; status++) {
    await applyCase(b(0), b(1), status, b(2), b(3), b(4), b(5));
  }
}
add('actions', [codes], counts);
for (const code of codes) add('actions', [[code]], [Number(code === 6 || code === 7), Number(code === 8 || code === 9)]);
add('actions', [[]], [0, 0]);

for (const path of ['d/f', 'd//', '/d/', '/', '//', 'é/𐀀', 'file']) {
  for (let kind = 0; kind < 5; kind++) {
    for (let parent = 0; parent < 5; parent++) {
      for (const fresh of [false, true]) {
        for (const equal of [false, true]) {
          await parentCase(path, Array(path.split('/').length - 1).fill(parent), kind, fresh, equal);
        }
      }
    }
  }
}
for (const path of ['', '.git', 'é//node_modules/𐀀', '/.venv', 'dist/', 'build',
                    'a/.lair-worktrees/x', 'node_modulesx', '.Git', '𐀀/\uE000']) {
  for (let kind = 0; kind < 5; kind++) {
    for (let bits = 0; bits < 8; bits++) {
      await cleanCase(path || 'empty-name-fixture', kind, !!(bits & 1), !!(bits & 2), !!(bits & 4));
    }
  }
}
add('skip', [''], Number(lair.skip('')));
for (let n = 0; n <= 12; n++) add('lose', [n], Number(lair.capped(n)));
await manifestCases([], [], '');
await manifestCases([entry('x', true, 1048576)], [], 'x/');
await manifestCases([entry('x', false)], [], 'x');
await manifestCases([entry('a', false), entry('a/b', false)], [], 'a/b/c');
await manifestCases([entry('a', false), entry('a', true), entry('a/b', false)], [], 'a/b/c');
await manifestCases([entry('a', true), entry('a', false)], [], 'a/');
await manifestCases([entry('', false), entry('/a', false)], [], '/a/');
await manifestCases([entry('\uE000', true), entry('𐀀', true), entry('\uFFFF', true), entry('𐀀', true)], [], '𐀀/');

let state = Number(seed) >>> 0;
const roll = (n) => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
};
const names = ['', 'é', '한', '\uE000', '\uFFFF', '𐀀', '😀', 'dist', 'node_modules', 'x'];
const path = () => Array.from({ length: 1 + roll(5) }, () => names[roll(names.length)]).join('/');
for (let i = 0; i < Number(random); i++) {
  const probe = path();
  const parts = probe.split('/');
  const entries = Array.from({ length: roll(18) }, () =>
    entry(roll(2) ? path() : parts.slice(0, roll(parts.length) + 1).join('/'), !!roll(2), roll(1048577)));
  const scan = entries.filter(() => roll(3) === 0).map((row) => row.path);
  await manifestCases(entries, scan, probe);
  await parentCase(probe, parts.slice(1).map(() => roll(5)), roll(5), !!roll(2), !!roll(2));
  await cleanCase(path() || 'empty-name-fixture', roll(5), !!roll(2), !!roll(2), !!roll(2));
}
assert(cases.every((test) => !test.expected.includes('undefined') && !test.pinned.includes('undefined')));
console.log(JSON.stringify(cases));

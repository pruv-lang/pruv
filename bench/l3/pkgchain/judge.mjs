import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [copy, seed = '1', random = '600'] = process.argv.slice(2);
const pinned = [
  [
    78,
    [
      "const CHAIN_MAX = 20;"
    ]
  ],
  [
    87,
    [
      "const SOURCE_ROOTS = ['src/main/java', 'src/test/java', 'src/main/kotlin', 'src/test/kotlin', 'src/main/scala', 'src/test/scala'];"
    ]
  ],
  [
    105,
    [
      "const touches = (key: string, base: string) => base === '' || key === base || key.startsWith(`${base}/`);",
      "const changedSince = (tree: TreeMemory, path: string, born: number) => [...tree.changed].some(([base, seq]) => seq > born && touches(path, base));",
      "",
      "/** 조작으로 달라진 경로(와 그 아래)의 진행 중 읽기를 무효로 하고 변경 세대를 적는다. */",
      "function noteChanged(tree: TreeMemory, paths: string[]) {",
      "  const seq = ++changeSeq;",
      "  for (const base of paths) {",
      "    tree.changed.set(base, seq);",
      "    for (const key of [...tree.reads.keys()]) if (touches(key, base)) tree.reads.set(key, ++readSeq);",
      "  }",
      "  if (tree.changed.size > 200) for (const [base, old] of tree.changed) if (old < seq - 100) tree.changed.delete(base);",
      "}"
    ]
  ],
  [
    474,
    [
      "function isSourceRoot(folder: string, path: string): boolean {",
      "  const full = (path || folder.replace(/\\\\/g, '/').replace(/\\/+$/, '')).toLowerCase();",
      "  return SOURCE_ROOTS.some(piece => full === piece || full.endsWith(`/${piece}`));",
      "}",
      "",
      "/** 소스 뿌리 아래(프로젝트 자체가 소스 뿌리인 경우 포함)인가. 소스 뿌리 아래 폴더만 패키지라 합친다. */",
      "function underSourceRoot(folder: string, path: string): boolean {",
      "  if (isSourceRoot(folder, '')) return true;",
      "  const parts = path.split('/');",
      "  for (let count = 1; count < parts.length; count++) if (isSourceRoot(folder, parts.slice(0, count).join('/'))) return true;",
      "  return false;",
      "}",
      "",
      "/** 읽은 목록 또는 미리 읽은 목록(이름 짓기용) */",
      "const listing = (tree: TreeMemory, path: string): Listing | undefined => tree.children.get(path) ?? tree.pre.get(path);",
      "",
      "/** 사슬을 이을 수 있는 패키지 폴더의 유일한 하위 폴더. 소스 뿌리 밖·읽기 오류·2000개로 잘린 목록·링크·파일이 있는 폴더·소스 뿌리에서는 없다. */",
      "function onlyDir(folder: string, path: string, known: Listing | undefined): ProjectFileEntry | undefined {",
      "  if (!known || 'error' in known || known.dropped || known.entries.length !== 1 || known.entries[0].kind !== 'dir' || known.entries[0].skip || isSourceRoot(folder, path) || !underSourceRoot(folder, path)) return undefined;",
      "  return known.entries[0];",
      "}",
      "",
      "/** 한 줄로 합쳐 보일 폴더들(맨 앞이 entry). 폴더 보기이거나 소스 뿌리 밖이면 entry 하나다. 접혀 있어도 읽은·미리 읽은 목록으로 이어진다. */",
      "function chainOf(folder: string, tree: TreeMemory, entry: ProjectFileEntry): ProjectFileEntry[] {",
      "  const chain = [entry];",
      "  if (!packages || entry.kind !== 'dir') return chain;",
      "  let cur = entry;",
      "  while (chain.length < CHAIN_MAX) {",
      "    const next = onlyDir(folder, cur.path, listing(tree, cur.path));",
      "    if (!next) break;",
      "    chain.push(next);",
      "    cur = next;",
      "  }",
      "  return chain;",
      "}",
      "",
      "/** from 폴더에서 이어 갈 수 있는 사슬의 폴더들(from 제외, 읽은·미리 읽은 목록 기준). 폴더 보기에서는 합치지 않으니 비어 있다. */",
      "function extendedChain(folder: string, tree: TreeMemory, from: string): string[] {",
      "  const paths: string[] = [];",
      "  if (!packages) return paths;",
      "  let cur = from;",
      "  while (paths.length < CHAIN_MAX) {",
      "    const next = onlyDir(folder, cur, listing(tree, cur));",
      "    if (!next) break;",
      "    paths.push(next.path);",
      "    cur = next.path;",
      "  }",
      "  return paths;",
      "}",
      "",
      "const chainEnd = (folder: string, tree: TreeMemory, from: string) => extendedChain(folder, tree, from).pop() ?? from;",
      "",
      "/** 합친 줄은 소스 뿌리 아래 패키지만이라 늘 점으로 잇는다. */",
      "function chainLabel(chain: ProjectFileEntry[]): string {",
      "  return chain.map(item => item.name).join('.');",
      "}"
    ]
  ]
];

const file = readFileSync(join(copy, 'src/renderer/files-panel.ts'), 'utf8').split(/\r?\n/);
for (const [start, lines] of pinned) {
  lines.forEach((line, i) => assert.equal(file[start + i - 1], line, 'files-panel.ts:' + (start + i)));
}
const lair = new Function('return ' + stripTypeScriptTypes(
  '(function () { let packages = true, changeSeq = 0, readSeq = 0;\n' +
  pinned.flatMap(([, lines]) => lines).join('\n') +
  '\nreturn { CHAIN_MAX, touches, changedSince, noteChanged, isSourceRoot, underSourceRoot, ' +
  'listing, onlyDir, chainOf, extendedChain, chainEnd, chainLabel, ' +
  'setup(p, c, r) { packages = p; changeSeq = c; readSeq = r; }, ' +
  'counters() { return [changeSeq, readSeq]; } }; })()'
))();
const cases = [];
const hex = s => Buffer.from(s).toString('hex') || '-';
const list = (xs, f = x => x) => [xs.length, ...xs.map(f)].join(' ');
const nums = xs => xs.join(' ');
function add(op, args, expected, ts = expected) {
  const encode = x => Array.isArray(x) ? nums(x) : typeof x === 'boolean' ? String(+x) : String(x);
  cases.push({input: [op, ...args].join(' '), expected: encode(expected),
    ts: encode(ts), kd: encode(expected) !== encode(ts)});
}

// The port folds ASCII uppercase letters only, after normalizing the fallback folder.
const rootPattern = /(?:^|\/)src\/(?:main|test)\/(?:java|kotlin|scala)$/;
function specRoot(folder, path) {
  return rootPattern.test((path || folder.replaceAll('\\', '/').replace(/\/+$/, ''))
    .replace(/[A-Z]/g, c => c.toLowerCase()));
}
function specUnder(folder, path) {
  const parts = path.split('/');
  return specRoot(folder, '') || parts.slice(1).some((_, i) => specRoot(folder, parts.slice(0, i + 1).join('/')));
}
function roots(folder, path) {
  for (const [op, spec, original] of [
    ['root', specRoot, lair.isSourceRoot], ['under', specUnder, lair.underSourceRoot],
  ]) {
    const expected = spec(folder, path);
    const ts = original(folder, path);
    if (expected !== ts) {
      assert.equal(expected, false);
      assert.equal(ts, true);
      assert.equal(spec(folder.replaceAll('K', 'k'), path.replaceAll('K', 'k')), true,
        'Unexpected divergence from Lair');
    }
    add(op, [hex(folder), hex(path)], expected, ts);
  }
}
add('max', [], lair.CHAIN_MAX);
for (const [folder, path] of [
  ['', ''], ['', '/SRC/MAIN/JAVA'], ['', '/SRC/MAIN/JAVA/a'], ['', 'src/test/scala/'],
  ['C:\\SRC\\TEST\\KOTLIN\\\\', ''], ['C:\\SRC\\TEST\\KOTLIN\\\\', 'whatever'],
  ['', 'src/main/Kotlin'], ['', 'src/main/Kotlin/pkg'], ['C:\\src\\main\\Kotlin\\', ''],
  ['', 'prefixsrc/main/java'], ['', 'src/main/java\n'], ['', 'src\\main\\java'], ['', '////'],
]) roots(folder, path);
for (const [key, base] of [['', ''], ['a', ''], ['', 'a'], ['a', 'a'], ['ab', 'a'],
  ['a/b', 'a'], ['/a', '/'], ['a//b', 'a/'], ['é/x', 'é']]) {
  add('touch', [hex(key), hex(base)], lair.touches(key, base));
}

function graph(depth, stop, packages, start = 'src/main/java/p') {
  const entries = Array.from({length: depth}, (_, i) => ({
    kind: 'dir', path: start + '/p'.repeat(i), name: i % 3 === 0 ? '' : 'p.é' + i,
  }));
  const tree = { children: new Map(), pre: new Map() };
  const dirs = [];
  function attach(path, listing, map) {
    map.set(path, listing);
    dirs.push(listing);
  }
  for (let i = 0; i + 1 < depth; i++) {
    attach(entries[i].path, { entries: [entries[i + 1]] }, i % 2 ? tree.pre : tree.children);
  }
  if (depth > 1) {
    const path = entries[0].path;
    attach(path, { entries: [] }, tree.pre); // child wins even when both cache entries exist
    const last = lair.listing(tree, entries[depth - 2].path);
    if (stop === 'error') last.error = '';
    if (stop === 'dropped') last.dropped = 1;
    if (stop === 'many') last.entries.push(entries[0]);
    if (stop === 'file') entries[depth - 1].kind = 'file';
    if (stop === 'link') entries[depth - 1].kind = 'link';
    if (stop === 'skip') entries[depth - 1].skip = 'data';
    if (stop === 'first-file') entries[0].kind = 'file';
  }
  lair.setup(packages, 0, 0);
  const id = e => entries.indexOf(e);
  const did = d => dirs.indexOf(d);
  const path = entries[0].path;
  const known = lair.listing(tree, path);
  const folder = '';
  const directory = [
    list(dirs.map(d => id(d.entries[0]))), list(dirs.map(d => d.entries.length)),
    list(dirs.map(d => +('error' in d))), list(dirs.map(d => +(!!d.dropped))),
    list(entries.map(e => ['dir', 'file', 'link'].indexOf(e.kind))), list(entries.map(e => +(!!e.skip))),
  ];
  const tables = [...directory, list(entries.map(e => e.path), hex),
    list(entries.map(e => did(tree.children.get(e.path)))),
    list(entries.map(e => did(tree.pre.get(e.path))))];
  for (const e of [entries[0], entries[depth - 1]]) {
    add('listing', [did(tree.children.get(e.path)), did(tree.pre.get(e.path))], did(lair.listing(tree, e.path)));
  }
  add('only', [hex(folder), hex(path), did(known), ...directory], id(lair.onlyDir(folder, path, known)));
  const chain = lair.chainOf(folder, tree, entries[0]);
  add('chain', [hex(folder), +packages, 0, ...tables], chain.map(id));
  const from = [hex(folder), +packages, hex(path), did(known), ...tables];
  const pathId = p => entries.findIndex(e => e.path === p);
  add('extended', from, lair.extendedChain(folder, tree, path).map(pathId));
  const end = lair.chainEnd(folder, tree, path);
  add('end', from, end === path ? -1 : pathId(end));
  for (const group of [chain, [], [entries[0]], [entries[0], entries[0]]]) {
    add('label', [list(group.map(id)), list(entries.map(e => e.name), hex)], hex(lair.chainLabel(group)));
  }
}
for (const depth of [1, 19, 20, 21, 22]) for (const mode of [true, false]) graph(depth, '', mode);
const stops = ['error', 'dropped', 'many', 'file', 'link', 'skip', 'first-file', ''];
for (const stop of stops) graph(2, stop, true, '/SRC/MAIN/JAVA/p');
graph(2, '', true, 'outside');
graph(2, '', true, 'src/main/java');

function changes(size, paths, born) {
  const keys = Array.from({length: size}, (_, i) => 'd' + i);
  const old = keys.map((_, i) => [200, 201, 202][i % 3]);
  const reads = ['d0', 'd0/z', 'd01', 'other', '', 'é'];
  const readsSeq = reads.map((_, i) => i + 1);
  const tree = { changed: new Map(keys.map((k, i) => [k, old[i]])),
    reads: new Map(reads.map((k, i) => [k, readsSeq[i]])) };
  for (const path of ['d0/z', 'd1', 'd19', 'd00', 'other']) {
    add('since', [hex(path), born, list(keys, hex), list(old)], lair.changedSince(tree, path, born));
  }
  const changeSeq = 300, readSeq = 40;
  lair.setup(true, changeSeq, readSeq);
  lair.noteChanged(tree, paths);
  for (const p of paths) if (!keys.includes(p)) { keys.push(p); old.push(0); }
  add('note', [list(paths, hex), list(paths.map(p => keys.indexOf(p))), list(reads, hex),
    list(readsSeq), list(old), changeSeq, readSeq],
    [...lair.counters(), ...tree.reads.values(), ...keys.map(k => tree.changed.get(k) ?? 0)]);
}
for (const size of [0, 199, 200, 201, 220]) {
  for (const paths of [[], ['d0'], ['new'], ['', 'd0', 'd0']]) changes(size, paths, 201);
}
let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const samples = ['', 'x', 'a/b', 'a//b', '/src/main/java', '/src/main/java/p',
  'src/test/scala', 'src/test/KOTLIN/pkg', 'src/main/Kotlin', 'é', 'd0', 'd1', 'd0/z'];
for (let i = 0; i < Number(random); i++) {
  const key = samples[pick(samples.length)], base = samples[pick(samples.length)];
  add('touch', [hex(key), hex(base)], lair.touches(key, base));
  roots(base, key);
  if (i % 4 === 0) graph(1 + pick(24), stops[pick(stops.length)], pick(4) !== 0);
  if (i % 4 === 1) changes(pick(225), [key, base], 199 + pick(5));
}
console.log(JSON.stringify(cases));

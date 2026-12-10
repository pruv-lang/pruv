#!/usr/bin/env python3
"""LMAP-UD runner: generated cases (boundaries + random) judged by Node on the exact Lair 5144fa1c7 source lines of
documents/archive.ts (chunk rows, range filter, ended roots, cache drops, eviction), chunker.ts and search.ts; hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; structure check; smoke perf cells with allocs and peak heap.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import argparse, hashlib, json, math, os, random, re, shutil, statistics, subprocess, sys
from collections import Counter
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
sys.path.insert(0, str(ROOT / 'tests'))
from llvm_lto import bench_link_args

LAIR = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
COMMIT = '5144fa1c7'
ARCHIVE = 'src/documents/archive.ts'
CHUNKER = 'src/documents/chunker.ts'
SEARCH = 'src/documents/search.ts'
VERSIONS = 'src/documents/versions.ts'
SLICES_SHA = None  # sha256 of the joined archive.ts / versions.ts slices at COMMIT (pinned after the first run)
CUT = '// ---------------------------------------------------------------- f64 record entries'

PREAMBLE = r'''let sep = '/';
export const setSep = (s: string) => { sep = s; };
type ChunkRow = any;
@MISSING@
@STALE@
@VERSION@
let ctx: any = null;
const join = (a: string, b: string) => a + '/' + b;
const readdir = async (_r: string) => ctx.entries.map((e: any) => e.name);
const stat = async (d: string) => { const e: any = ctx.byDir.get(d); return { isDirectory: () => e.isDir, mtimeMs: e.mtime }; };
const readMeta = async (d: string) => { const e: any = ctx.byDir.get(d); return e.hasMeta ? { bytes: e.bytes } : null; };
const rm = async (d: string, _o: any) => { ctx.removed.push(d.slice(3)); };
@TABLES@
@INDEXES@
@ENDED@
@UNDER@
@DROP@
@MARK@
@ISROOT@
@EVICT@
'''
WRAPPERS = r'''
export function rowsBlock(chunks: any[]) {
  const data: any = { chunks: chunks.map((c: any) => ({ loc: { kind: 'lines', from: 1, to: 1 }, text: c.text, ...(c.ocr ? { ocr: { engine: 'x' } } : {}) })) };
  @ROWS@
  return rows;
}
export async function spanBlock(table: any[], from: number, to: number) {
  const dir = 'd';
  const chunkTable = async (_d: string) => table;
  @FILTER@
  @EMPTY@
  @FIRST@
  @LAST@
  @SPAN@
  return { rows, first, last, len: span.length };
}
export function rootRun(roots: string[], path: string, s: string) {
  sep = s; endedRoots.clear();
  for (const r of roots) markRootEnded(r);
  return isRootEnded(path);
}
export function dropRun(paths: string[], idxs: string[], root: string, s: string) {
  sep = s; tables.clear(); indexes.clear();
  for (const p of paths) tables.set(p, { mtime: 0, rows: [] });
  for (const p of idxs) indexes.set(p, { mtime: 0, index: null as any });
  dropArchiveCaches(root);
  return { tables: paths.map((p, i) => tables.has(p) ? -1 : i).filter(i => i >= 0), indexes: idxs.map((p, i) => indexes.has(p) ? -1 : i).filter(i => i >= 0) };
}
export async function evictRun(c: any) {
  ctx = { entries: c.entries, byDir: new Map(c.entries.map((e: any) => ['/r/' + e.name, e])), removed: [] as string[] };
  const realNow = Date.now;
  Date.now = () => c.now;
  try {
    const count = await evict('/r', c.limit, new Set<string>(c.pinned), c.keep);
    return { removed: ctx.removed as string[], count };
  } finally { Date.now = realNow; }
}
'''
# (name, first line starts with, end rule): None = the one line, ('exact', text) = through the first later line that is the
# first line's indent + text
SLICE_RULES = {
    'MISSING': ('const missing = ', None),
    'STALE': ('const STALE_MS = ', None),
    'ROWS': ('const rows: ChunkRow[] = [];', ('exact', '});')),
    'FILTER': ('const rows = (await chunkTable(dir)).filter(', None),
    'EMPTY': ('if (!rows.length) return [];', None),
    'FIRST': ('const first = rows[0];', None),
    'LAST': ('const last = rows[rows.length - 1];', None),
    'SPAN': ('const span = Buffer.alloc(', None),
    'ENDED': ('const endedRoots = new Set<string>();', None),
    'MARK': ('export const markRootEnded', None),
    'ISROOT': ('export const isRootEnded', None),
    'UNDER': ('const under = ', None),
    'TABLES': ('const tables = new Map<', None),
    'INDEXES': ('const indexes = new Map<', None),
    'DROP': ('export function dropArchiveCaches(', ('exact', '}')),
    'EVICT': ('export async function evict(', ('exact', '}')),
}
ASCII_TRIM = ".replace(/^[ \\t\\n\\v\\f\\r]+|[ \\t\\n\\v\\f\\r]+$/g, '')"

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=1500)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the Lair files at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()


def lair_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{f}'], capture_output=True, text=True, check=True).stdout


def slice_lines(lines, first, rule):
    i = next(k for k, l in enumerate(lines) if l.strip().startswith(first))
    if rule is None:
        return [lines[i]]
    ind = lines[i][:len(lines[i]) - len(lines[i].lstrip())]
    j = i + 1
    while lines[j] != ind + rule[1]:
        j += 1
    return lines[i:j + 1]


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir(parents=True)
    archive = lair_text(ARCHIVE).split('\n')
    parts = {name: '\n'.join(slice_lines(archive, first, rule)) for name, (first, rule) in SLICE_RULES.items()}
    version = '\n'.join(slice_lines(lair_text(VERSIONS).split('\n'), 'export const VERSION_PATTERN', None))
    joined = '\n---\n'.join(parts[n] for n in SLICE_RULES) + '\n---\n' + version
    sha = hashlib.sha256(joined.encode()).hexdigest()
    if SLICES_SHA is not None:
        assert sha == SLICES_SHA, ('archive.ts slices changed', sha)
    (WORK / 'slices.sha').write_text(sha + '\n')
    pre = PREAMBLE.replace('@VERSION@', version.replace('export ', '', 1))
    text = pre + WRAPPERS
    for name in SLICE_RULES:
        body = parts[name].replace('export ', '', 1)
        assert (pre + WRAPPERS).count(f'@{name}@') == 1, name
        text = text.replace(f'@{name}@', body)
    (dst / 'archive_ts.ts').write_text(text)
    chunker = lair_text(CHUNKER)
    (dst / 'chunker_ts.ts').write_text(chunker)
    assert chunker.count('.trim()') == 4
    (dst / 'chunker_spec.ts').write_text(chunker.replace('.trim()', ASCII_TRIM))
    search = lair_text(SEARCH)
    head = 'export function tokenize(text: string): string[] {'
    assert search.count(head) == 1
    host = search.replace(head, 'function tokenizeReal(text: string): string[] {') + "\nexport function tokenize(text: string): string[] { return text === '' ? [] : text.split('\\u0001'); }\n"
    (dst / 'search_ts.ts').write_text(host)
    spec = host.replace('terms: Object.fromEntries(terms)', 'terms')
    assert spec != host
    spec2 = spec.replace('const list = index.terms[token];', 'const list = (index.terms as any).get(token);')
    assert spec2 != spec
    (dst / 'search_spec.ts').write_text(spec2)
    return dst


# ---------------------------------------------------------------- cases
UWS = re.compile('[\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000\ufeff]')
WORDS = ['alpha', 'beta', 'gamma', 'delta', '한글', '문서', 'é', 'ü', '😀', '𝒜', 'x', 'ab', 'cdefg', 'the', 'a']
SEPS = [' ', ' ', ' ', '\n', '\n', '  ', '\t', '\r\n', '\n\n']
UNI_EDGE = ['\u00a0', '\u3000', '\ufeff', '\u2003', '\u2028', '\u200a']
PROTO = ['constructor', 'toString', 'hasOwnProperty', 'valueOf', '__proto__']
VOCAB = ['a', 'b', 'c', 'd', 'the', '한글', '글자', 'é', '😀', '1', '10', '2', '007', 'x1', 'constructor', 'term', 'foo', 'bar', 'baz']


def hx(s):
    return 'x' + s.encode('utf-8').hex()


def b(x):
    return '1' if x else '0'


def lx(xs):
    return ' '.join([str(len(xs))] + [hx(x) for x in xs])


def gen_text(r, max_len):
    parts = []
    target = r.choice([0, 1, max_len // 2, max_len - 1, max_len, max_len + 1, max_len * 2, max_len * 3, r.randint(0, max_len * 3)])
    size = 0
    while size < target:
        kind = r.random()
        if kind < 0.12:
            w = r.choice(['x', '한', '😀', 'é']) * r.randint(1, max(2, max_len))
        else:
            w = r.choice(WORDS)
        sep = r.choice(SEPS)
        parts.append(w + sep)
        size += len(w.encode('utf-16-le')) // 2 + len(sep)
    text = ''.join(parts)
    if r.random() < 0.15:
        text = r.choice(['  ', '\n', '\t ', '']) + text + r.choice(['  ', '\n', ' \t'])
    if r.random() < 0.06:
        text = r.choice(UNI_EDGE) + text + r.choice(UNI_EDGE)
    return text


def uws(*texts):
    return any(UWS.search(t) for t in texts)


MAXES = [2, 3, 4, 5, 8, 10, 16, 40, 100, 800]


def gen_group(r):
    mx = r.choice(MAXES)
    n = r.choice([0, 1, 2, 3, 5, 8])
    texts = [gen_text(r, mx) if r.random() < 0.7 else r.choice(['', ' ', 'a', 'ab', '\n']) for _ in range(n)]
    block = r.random() < 0.4
    ns = list(range(1, n + 1))
    if block:
        cur = r.randint(1, 5)
        ns = []
        for _ in range(n):
            ns.append(cur)
            cur += r.choice([1, 1, 2, 7])
    return {'k': 'G', 'block': block, 'max': mx, 'items': [{'n': a, 'text': t} for a, t in zip(ns, texts)], 'kd1': uws(*texts)}


def gen_page(r):
    mx = r.choice(MAXES)
    t = gen_text(r, mx)
    return {'k': 'C', 'page': r.choice([1, 2, 17, 1000]), 'max': mx, 'text': t, 'kd1': uws(t)}


def gen_image(r):
    mx = r.choice(MAXES)
    t = gen_text(r, mx)
    return {'k': 'J', 'max': mx, 'text': t, 'kd1': uws(t)}


def gen_rows(r):
    n = r.choice([0, 1, 2, 3, 5, 9])
    return {'k': 'R', 'chunks': [{'text': gen_text(r, 12) if r.random() < 0.8 else '', 'ocr': r.random() < 0.3} for _ in range(n)]}


def table_of(chunks):
    rows, off = [], 0
    for i, c in enumerate(chunks):
        bl = len(c['text'].encode('utf-8'))
        rows.append({'n': i + 1, 'chars': len(c['text'].encode('utf-16-le')) // 2, 'o': off, 'b': bl, 'ocr': c['ocr']})
        off += bl
    return rows


def gen_span(r):
    chunks = [{'text': gen_text(r, 8), 'ocr': r.random() < 0.3} for _ in range(r.choice([0, 1, 2, 4, 8]))]
    table = table_of(chunks)
    n = len(table)
    frm = r.choice([0, 1, 1, 2, 3, n, n + 1, r.randint(0, n + 1)])
    to = r.choice([2 ** 53 - 1, 2 ** 53 - 1, n, n + 1, 1, 2, r.randint(0, n + 1)])
    return {'k': 'P', 'table': table, 'from': frm, 'to': to}


ROOTS = ['/a', '/a/b', '/a/', '/', '/ab', '/c', '/a/b/c', 'C:\\x', 'C:\\x\\y', 'C:\\x\\', '한', '/한/x', 'rel']
PATHS = ROOTS + ['', '/a/x', '/ab/x', '/a/b/c/d', '/a//b', 'C:\\x\\y\\z', 'C:\\xy', '/a/b/', '한/x', '/한', '/c/', '/a\\b']


def gen_root(r):
    return {'k': 'E', 'sep': r.choice([47, 47, 92]), 'path': r.choice(PATHS), 'roots': list(dict.fromkeys(r.choice(ROOTS) for _ in range(r.choice([0, 1, 2, 4]))))}


def gen_drop(r):
    pool = list(dict.fromkeys(PATHS + ['/a/b/index.json', '/a/chunks.json', '/ab/chunks.json']))
    return {'k': 'D', 'sep': r.choice([47, 47, 92]), 'root': r.choice(ROOTS), 'tables': r.sample(pool, r.choice([0, 1, 3, 6])), 'indexes': r.sample(pool, r.choice([0, 1, 2, 4]))}


NOW = 1_700_000_000_000
VERSIONS_POOL = [hashlib.sha256(str(i).encode()).hexdigest() for i in range(8)]
BAD_VERS = [VERSIONS_POOL[0][:63], VERSIONS_POOL[1].upper(), VERSIONS_POOL[2] + '0', 'g' * 64, '.' + VERSIONS_POOL[3][1:], VERSIONS_POOL[4][:-1] + 'G']
TEMPS = ['.tmp-a', '.old-b', '.tmp-', '.old-', '.tmpx', '.old', '.tmp', 'tmp-a', 'misc', '.hidden', '한', '.tmp-한']


def gen_evict(r):
    names = r.sample(VERSIONS_POOL, r.choice([0, 2, 4, 6, 8])) + r.sample(BAD_VERS, r.choice([0, 1, 2])) + r.sample(TEMPS, r.choice([0, 1, 3, 5]))
    names = list(dict.fromkeys(names))
    r.shuffle(names)
    mtimes = [NOW, NOW - 3599999, NOW - 3600000, NOW - 3600001, NOW - 7200000, NOW - 10 ** 7, NOW - 5000, NOW - 99999999]
    entries = [{'name': nm, 'isDir': r.random() < 0.88, 'mtime': r.choice(mtimes) if r.random() < 0.7 else NOW - r.randint(0, 10 ** 8),
                'hasMeta': r.random() < 0.8, 'bytes': r.choice([0, 1, 10, 100, 1000, 12345, 999999])} for nm in names]
    total = sum(e['bytes'] for e in entries if e['isDir'] and re.fullmatch('[0-9a-f]{64}', e['name']) and e['hasMeta'])
    limit = r.choice([0, total, max(total - 1, 0), total // 2, total + 1, r.randint(0, total + 5)])
    pinned = r.sample(names, min(len(names), r.choice([0, 0, 1, 2])))
    keep = r.choice(names + ['']) if names else ''
    return {'k': 'V', 'now': NOW, 'limit': limit, 'entries': entries, 'pinned': pinned, 'keep': keep}


def is_index_key(t):
    return t.isdigit() and t.isascii() and (t == '0' or t[0] != '0') and int(t) < 2 ** 32 - 1


def gen_docs(r):
    vocab = r.sample(VOCAB, r.choice([1, 3, 6, 12]))
    return [[r.choice(vocab) for _ in range(r.choice([0, 1, 3, 6, 12]))] for _ in range(r.choice([0, 1, 2, 3, 5, 8]))]


def gen_build(r):
    docs = gen_docs(r)
    return {'k': 'B', 'docs': docs, 'kd2': any(is_index_key(t) for d in docs for t in d)}


def gen_query(r):
    docs = gen_docs(r)
    pool = sorted({t for d in docs for t in d}) or ['a']
    query = [r.choice(pool + ['absent', 'zzz']) for _ in range(r.choice([0, 1, 2, 3, 5]))]
    if r.random() < 0.12:
        query.append(r.choice(PROTO))
    return {'k': 'Q', 'docs': docs, 'query': query, 'kd3': any(t in PROTO for t in query)}


def gen_cases():
    r = random.Random(args.seed)
    gens = [gen_group] * 4 + [gen_page, gen_image, gen_image] + [gen_rows] * 2 + [gen_span] * 2 + [gen_root] * 2 + [gen_drop] * 2 + [gen_evict] * 3 + [gen_build] * 2 + [gen_query] * 3
    cases = [r.choice(gens)(r) for _ in range(args.random)]
    # boundaries: astral text at the cut, exact lengths, the hard stale line, the empty inputs
    for mx in (2, 3, 4, 5, 7):
        for glyph in ('😀', 'é', '한', 'x'):
            for k in (1, 2, 3, mx - 1, mx, mx + 1, 2 * mx + 1):
                t = glyph * max(k, 1)
                cases.append({'k': 'C', 'page': 1, 'max': mx, 'text': t, 'kd1': False})
                cases.append({'k': 'J', 'max': mx, 'text': t + ' ' + t, 'kd1': False})
    for mx in (4, 5, 10):
        for cut in range(0, mx + 3):
            t = 'a' * cut + '\n' + 'b' * (mx + 2)
            cases.append({'k': 'J', 'max': mx, 'text': t, 'kd1': False})
            cases.append({'k': 'J', 'max': mx, 'text': 'a' * cut + ' ' + 'b' * (mx + 2), 'kd1': False})
    cases.append({'k': 'G', 'block': False, 'max': 10, 'items': [{'n': 1, 'text': 'aaaa'}, {'n': 2, 'text': 'bbbb'}, {'n': 3, 'text': 'cc'}], 'kd1': False})
    cases.append({'k': 'G', 'block': True, 'max': 5, 'items': [{'n': 4, 'text': ''}, {'n': 9, 'text': ' '}, {'n': 11, 'text': 'abcdefghijkl'}, {'n': 12, 'text': 'z'}], 'kd1': False})
    cases.append({'k': 'R', 'chunks': []})
    cases.append({'k': 'V', 'now': NOW, 'limit': 0, 'entries': [], 'pinned': [], 'keep': ''})
    cases.append({'k': 'B', 'docs': [], 'kd2': False})
    cases.append({'k': 'B', 'docs': [[], []], 'kd2': False})
    cases.append({'k': 'B', 'docs': [['1', '10', '2', 'a', '1']], 'kd2': True})
    cases.append({'k': 'Q', 'docs': [['a', 'b'], ['b']], 'query': ['b', 'b', 'a'], 'kd3': False})
    cases.append({'k': 'Q', 'docs': [['a', 'b'], ['b']], 'query': ['constructor', 'b'], 'kd3': True})
    return cases


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def docs_tokens(docs):
    return [str(len(docs))] + [lx(d) for d in docs]


def harness_line(cs, idfs=None):
    k = cs['k']
    if k == 'R':
        return ' '.join(['R', str(len(cs['chunks']))] + [t for c in cs['chunks'] for t in (hx(c['text']), b(c['ocr']))])
    if k == 'P':
        return ' '.join(['P', str(cs['from']), str(cs['to']), str(len(cs['table']))] + [str(x) for r in cs['table'] for x in (r['n'], r['chars'], r['o'], r['b'], b(r['ocr']))])
    if k == 'E':
        return ' '.join(['E', str(cs['sep']), hx(cs['path']), lx(cs['roots'])])
    if k == 'D':
        return ' '.join(['D', str(cs['sep']), hx(cs['root']), lx(cs['tables']), lx(cs['indexes'])])
    if k == 'V':
        return ' '.join(['V', str(cs['now']), str(cs['limit']), str(len(cs['entries']))]
                        + [t for e in cs['entries'] for t in (hx(e['name']), b(e['isDir']), str(e['mtime']), b(e['hasMeta']), str(e['bytes']))]
                        + [lx(cs['pinned']), hx(cs['keep'])])
    if k == 'G':
        return ' '.join(['G', '1' if cs['block'] else '0', str(cs['max']), str(len(cs['items']))] + [t for i in cs['items'] for t in (str(i['n']), hx(i['text']))])
    if k == 'C':
        return ' '.join(['C', str(cs['page']), str(cs['max']), hx(cs['text'])])
    if k == 'J':
        return ' '.join(['J', str(cs['max']), hx(cs['text'])])
    if k == 'B':
        return ' '.join(['B'] + docs_tokens(cs['docs']))
    if k == 'Q':
        idf = idfs if idfs is not None else cs['idfs']
        return ' '.join(['Q'] + docs_tokens(cs['docs']) + [lx(cs['query']), str(len(idf))] + idf)
    raise ValueError(k)


# ---------------------------------------------------------------- build / run
def command(a, **kw):
    return subprocess.run(a, text=True, capture_output=True, timeout=900, **kw)


def checked(a, **kw):
    p = command(a, **kw)
    if p.returncode:
        raise RuntimeError(f'{a[0]} failed ({p.returncode})\n{p.stdout[-3000:]}\n{p.stderr[-3000:]}')
    return p.stdout


def build(backend, tag, source=None):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    text = source if source is not None else (HERE / 'root.pruv').read_text()
    if backend == 'llvm':
        text = text[:text.index(CUT)]    # f64 record entries have no C ABI (LG-26): rs/rust only
    root, manifest = out / 'root.pruv', out / 'pruv.json'
    root.write_text(text)
    manifest.write_text((HERE / 'pruv.json').read_text())
    generated = out / 'sol.rs'
    pruvc = os.environ.get('PRUVC_RS', str(ROOT / 'pruvc-rs/target/release/pruvc'))
    a = [pruvc, str(root), '--manifest', str(manifest), '--backend', backend]
    extra = []
    rustc = os.environ.get('RUSTC', shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc'))
    if backend == 'llvm':
        ll = out / 'sol.ll'
        checked(a + ['--emit', 'll', '-o', str(ll), '--rust-bindings', str(generated)])
        clang = os.environ.get('CLANG', shutil.which('clang') or 'clang')
        extra = ['--cfg', 'llvm', *bench_link_args(clang, ll, ROOT / 'pruvc/runtime.c', rustc=rustc)]
    else:
        checked(a + ['--emit', 'rs', '-o', str(generated)])
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand/docstore.rs')))
    exe = out / 'runner'
    checked([rustc, '-O', '--edition', '2021', str(main), '-o', str(exe), *extra])
    return exe


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = command(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')])
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    bad = [(cs, e) for cs, e in zip(cases, expect) if e.split('\t')[2] == 'UNEXPLAINED']
    assert not bad, f'ts != spec outside the KDs: {[(c["k"], e[:200]) for c, e in bad[:3]]}'
    for cs, e in zip(cases, expect):
        want, spec_row, kd, idfs = e.split('\t')
        if cs['k'] == 'Q':
            cs['idfs'] = idfs.split(',') if idfs else []
        cs['line'] = harness_line(cs)
        cs['want'] = spec_row
        cs['kd'] = kd
    return cases


def output(exe, lane, lines, n=1):
    text = checked([str(exe), lane, str(n)], input=''.join(l + '\n' for l in lines))
    rows = [l.split('\t') for l in text.splitlines()]
    if len(rows) != len(lines):
        raise RuntimeError(f'{lane}: {len(rows)} answers for {len(lines)} cases')
    return rows


def norm(backend, k, ans):
    # the rs/llvm lane has no score_index (f64 record result, LG-26): its Q answer ends in `|-`, compare the hit counts only
    return ans.split('|')[0] if (backend == 'llvm' and k == 'Q') else ans


def diffs(exe, lane, cases, backend='rust'):
    rows = output(exe, lane, [c['line'] for c in cases])
    return [(i, c['k'], c['want'][:80], r[0][:80]) for i, (c, r) in enumerate(zip(cases, rows))
            if norm(backend, c['k'], c['want']) != norm(backend, c['k'], r[0])]


MUTANTS = {
    'rows_no_offset': ('    offset = offset + b;\n    i = i + 1;', '    offset = offset + 0;\n    i = i + 1;'),
    'rows_chars_bytes': ('chars: utf16_units(vec_get::<ChunkIn>(chunks, i64(i)).text)', 'chars: b'),
    'rows_zero_based': ('ChunkRow { n: i + 1,', 'ChunkRow { n: i,'),
    'rows_ocr_dropped': ('ocr: vec_get::<ChunkIn>(chunks, i64(i)).has_ocr }', 'ocr: false }'),
    'units_astral': ('  if b >= 240 {\n    return 2;\n  }\n  return 1;\n}\n\n// `text.length`', '  if b >= 240 {\n    return 1;\n  }\n  return 1;\n}\n\n// `text.length`'),
    'span_open_end': ('row.n >= from && row.n <= to &&', 'row.n >= from && row.n < to &&'),
    'span_open_start': ('row.n >= from && row.n <= to &&', 'row.n > from && row.n <= to &&'),
    'span_end_start': ('end = row.o + row.b;', 'end = row.o;'),
    'span_first_always': ('if len(picked) == 0 {\n        first = i;', 'if true {\n        first = i;'),
    'under_no_sep': ('return u8(pb[rn]) == sep;', 'return true;'),
    'under_trailing_sep': ('if rn > 0 && u8(rb[rn - 1]) == sep {', 'if false && rn > 0 && u8(rb[rn - 1]) == sep {'),
    'under_equal_false': ('if pn == rn {\n    return true;\n  }', 'if pn == rn {\n    return false;\n  }'),
    'roots_first_only': ('  while i < usize(len(roots))\n    invariant i <= usize(len(roots))', '  while i < 1 && i < usize(len(roots))\n    invariant i <= usize(len(roots))'),
    'drop_first_only': ('if under(vec_get::<String>(paths, i64(i)), root, sep) {', 'if i == 0 && under(vec_get::<String>(paths, i64(i)), root, sep) {'),
    'evict_stale_ge': ('let stale: bool = e.mtime < now - stale_ms();', 'let stale: bool = e.mtime <= now - stale_ms();'),
    'evict_stale_ms': ('return 3600000;', 'return 3600001;'),
    'evict_old_dropped': ('let old: bool = u8(b[1]) == 111 && u8(b[2]) == 108 && u8(b[3]) == 100;', 'let old: bool = false;'),
    'evict_tmp_dropped': ('let tmp: bool = u8(b[1]) == 116 && u8(b[2]) == 109 && u8(b[3]) == 112;', 'let tmp: bool = false;'),
    'version_len': ('if len(name) != 64 {', 'if len(name) != 63 {'),
    'version_upper': ('(b >= 97 && b <= 102)', '(b >= 65 && b <= 102)'),
    'evict_meta_ignored': ('} else if !e.has_meta {\n        if stale {', '} else if !e.has_meta {\n        if true {'),
    'evict_not_dir': ('    if e.is_dir {\n      if !is_version', '    if true {\n      if !is_version'),
    'evict_keep_ignored': ('  if string_eq(name, keep) {\n    return true;', '  if false {\n    return true;'),
    'evict_sort_desc': ('if a.mtime < b.mtime { return -1; }\n  if a.mtime > b.mtime { return 1; }', 'if a.mtime < b.mtime { return 1; }\n  if a.mtime > b.mtime { return -1; }'),
    'evict_ge_limit': ('while k < usize(len(counted)) && total > limit', 'while k < usize(len(counted)) && total >= limit'),
    'evict_no_subtract': ('if b <= total {\n          total = total - b;', 'if b <= total {\n          total = total;'),
    'evict_no_total': ('total = total + clamp_bytes(e.bytes);', 'total = total;'),
    'split_space_is_tab': ('cut = last_unit_of(text, lo, hi, 32, max);', 'cut = last_unit_of(text, lo, hi, 9, max);'),
    'split_half_le': ('if 2 * cut < max {\n      cut = max;', 'if 2 * cut <= max {\n      cut = max;'),
    'split_surrogate': ('if high_before(text, lo, hi, cut) {', 'if false && high_before(text, lo, hi, cut) {'),
    'group_flush_ge': ('if stop > start && size + n + 1 > max {', 'if stop > start && size + n + 1 >= max {'),
    'group_size_no_sep': ('size = size + n + 1;', 'size = size + n;'),
    'group_big_no_flush': ('if n > max {\n      out = flush(move out, items, start, stop, kind);', 'if n > max {\n      out = move out;'),
    'index_tf_two': ('let tf1: usize = vec_get::<usize>(ptf, i64(at)) + 1;', 'let tf1: usize = vec_get::<usize>(ptf, i64(at)) + 2;'),
    'index_total_one': ('total = total + n;', 'total = total + 1;'),
    'index_new_each': ('if vec_get::<usize>(stamp, i64(slot)) == d + 1 {', 'if false {'),
    'avg_floor_half': ('if a < 1.0 {', 'if a < 0.5 {'),
    'avg_empty_zero': ('if count == 0 {\n    return 1.0;', 'if count == 0 {\n    return 0.0;'),
    'hits_no_dedup': ('    if fresh {', '    if true {'),
    'hits_df_one': ('df: usize(len(t.list))', 'df: 1'),
    'score_norm_mul': ('0.75 * f64(i64(len)) / avg', '0.75 * f64(i64(len)) * avg'),
    'score_k1_plus': ('(1.2 + 1.0)', '(1.2 + 1.2)'),
    'score_touch_dup': ('if !vec_get::<bool>(touched, i64(at)) && len(order) < len(lens) {', 'if len(order) < len(lens) {'),
}


def run_mutants(cases):
    src = (HERE / 'root.pruv').read_text()
    failed = False
    for name, (before, after) in MUTANTS.items():
        assert src.count(before) == 1, (name, src.count(before))
        try:
            exe = build('rust', f'mut_{name}', src.replace(before, after))
        except RuntimeError as err:
            print(f'mutant {name}: rejected ({str(err)[-80:]!r})')
            continue
        hits = len(diffs(exe, 'pruv', cases))
        print(f'mutant {name}: {"detected (%d cases)" % hits if hits else "SURVIVED"}', flush=True)
        failed |= hits == 0
    return failed


def structure():
    def shapes(file):
        src = (HERE / file).read_text()
        fns = []
        for vis, name, params in re.findall(r'^(pub )?fn (\w+)\(([^)]*)\)', src, re.M):
            if vis:
                fns.append((name, re.findall(r'(?:^|,)\s*(?:(?:mut|take) )?(\w+)\s*:', params)))
        types = []
        for kind, name, body in re.findall(r'^pub (enum|struct) (\w+)\s*\{([^}]*)}', src, re.M):
            types.append((kind, name, re.findall(r'(\w+)\s*:', body.replace('pub ', '')) if kind == 'struct' else re.findall(r'(\w+)\s*(?:\([^)]*\))?\s*(?:,|$)', body.strip())))
        return fns, types
    h, p = shapes('hand/docstore.rs'), shapes('root.pruv')
    print(f'structure: {len(p[0])} entries, {len(p[1])} types; entry shape/order diff = {int(h != p)}')
    if h != p:
        for a, b2 in zip(h[0] + h[1], p[0] + p[1]):
            if a != b2:
                print('  hand', a, '\n  pruv', b2)
                break
    return h != p


# ---------------------------------------------------------------- perf (smoke)
def perf_cells():
    r = random.Random(7)
    words = [f'w{i}' for i in range(900)] + WORDS
    prose = lambda n: ' '.join(r.choice(words) + (r.choice(['', '', '\n']) if r.random() < 0.1 else '') for _ in range(n))
    cells = []
    for tag, n, reps in (('M', 200, 400), ('L', 3000, 10)):
        chunks = [{'text': prose(r.randint(5, 60)), 'ocr': k % 7 == 0} for k in range(n)]
        table = table_of(chunks)
        cells.append((f'rows_{tag}', {'k': 'R', 'chunks': chunks}, reps))
        cells.append((f'span_{tag}', {'k': 'P', 'table': table, 'from': n // 4, 'to': n // 2}, reps * 4))
        roots = [f'/data/r{k}' for k in range(n // 10)]
        paths = [f'/data/r{r.randrange(n // 5)}/x{k}/index.json' for k in range(n)]
        cells.append((f'ended_{tag}', {'k': 'E', 'sep': 47, 'path': '/data/zzz/q', 'roots': roots}, reps * 20))
        cells.append((f'drop_{tag}', {'k': 'D', 'sep': 47, 'root': '/data/r3', 'tables': paths, 'indexes': paths[: n // 4]}, reps * 4))
        entries = [{'name': VERSIONS_POOL[k % 8][:60] + f'{k:04x}' if k % 5 else f'.tmp-{k}', 'isDir': True, 'mtime': NOW - r.randint(0, 10 ** 8), 'hasMeta': k % 9 != 0, 'bytes': r.randint(1, 10 ** 6)} for k in range(n)]
        cells.append((f'evict_{tag}', {'k': 'V', 'now': NOW, 'limit': sum(e['bytes'] for e in entries) // 3, 'entries': entries, 'pinned': [e['name'] for e in entries[:20]], 'keep': entries[5]['name']}, reps))
        items = [{'n': k + 1, 'text': prose(r.randint(1, 40))} for k in range(n)]
        cells.append((f'group_{tag}', {'k': 'G', 'block': False, 'max': 800, 'items': items}, reps))
        cells.append((f'group_big_{tag}', {'k': 'G', 'block': True, 'max': 200, 'items': [{'n': k + 1, 'text': prose(r.randint(10, 160))} for k in range(n // 4)]}, reps))
        cells.append((f'page_{tag}', {'k': 'C', 'page': 1, 'max': 800, 'text': prose(n * 8)}, reps))
        cells.append((f'image_{tag}', {'k': 'J', 'max': 800, 'text': prose(n * 8)}, reps))
        docs = [[r.choice(words) for _ in range(r.randint(20, 120))] for _ in range(n // 4 + 10)]
        cells.append((f'build_{tag}', {'k': 'B', 'docs': docs}, reps))
        first = {}
        df = Counter()
        for d in docs:
            for t in set(d):
                df[t] += 1
        query = [words[3], words[10], words[500], words[10], 'absent', words[800]]
        seen, idfs = set(), []
        for t in query:
            if t in seen:
                continue
            seen.add(t)
            if t in df:
                idfs.append(format(__import__('struct').unpack('>Q', __import__('struct').pack('>d', math.log(1 + (len(docs) - df[t] + 0.5) / (df[t] + 0.5))))[0], '016x'))
        cells.append((f'query_{tag}', {'k': 'Q', 'docs': docs, 'query': query, 'idfs': idfs}, reps * 4))
    for name, cs, n in cells:
        cs['name'] = name
        cs['n'] = n
        cs['line'] = harness_line(cs)
    return cells


def smoke(binaries, rounds):
    rows = []
    for backend, exe in binaries.items():
        for name, cs, n in perf_cells():
            samples = {'hand': [], 'pruv': []}
            for i in range(rounds):
                for lane in (('hand', 'pruv') if i % 2 == 0 else ('pruv', 'hand')):
                    ans, *nums = output(exe, lane, [cs['line']], n)[0]
                    samples[lane].append((norm(backend, cs['k'], ans), list(map(int, nums))))
            if len({a for lane in samples.values() for a, _ in lane}) != 1:
                raise RuntimeError(f'smoke answers differ {backend}/{name}')
            for metric, h, p in zip(('ns', 'allocs', 'peak_bytes'), *[map(statistics.median, zip(*[x for _, x in samples[l]])) for l in ('hand', 'pruv')]):
                ratio = p / h if h else (float('inf') if p else 1)
                rows.append(dict(backend=backend, cell=name, metric=metric, hand=h, pruv=p, ratio=ratio if ratio != float('inf') else 'inf'))
                print(f'smoke {backend}/{name} {metric}: {p}/{h} = {ratio:.4f}x', flush=True)
    (WORK / 'smoke.json').write_text(json.dumps(rows, indent=1) + '\n')


def main():
    WORK.mkdir(exist_ok=True)
    (WORK / 'tmp').mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK / 'tmp')
    failed = False
    if args.only in (None, 'structure'):
        failed |= structure()
    if args.only == 'structure':
        return failed
    cases = judged_cases() if args.only != 'perf' else []
    if cases:
        print(f'judged: {len(cases)} cases {dict(Counter(c["k"] for c in cases))} KD {dict(Counter(c["kd"] for c in cases if c["kd"]))}', flush=True)
    binaries = {}
    for backend in (('rust',) if args.only == 'mutants' else ('rust', 'llvm')):
        try:
            binaries[backend] = build(backend, backend)
        except RuntimeError as err:
            print(f'rs/{backend}: {err}', flush=True)
            failed = True
            continue
        if args.only in (None, 'cases'):
            for lane in ('hand', 'pruv'):
                d = diffs(binaries[backend], lane, cases, backend)
                print(f'rs/{backend}/{lane}: {len(cases)} cases, {len(d)} unexplained differences', d[:5], flush=True)
                failed |= bool(d)
    if args.only in (None, 'mutants') and 'rust' in binaries:
        failed |= run_mutants(cases)
    if args.only in (None, 'perf') and binaries:
        smoke(binaries, args.rounds)
    return failed


if __name__ == '__main__':
    sys.exit(main())

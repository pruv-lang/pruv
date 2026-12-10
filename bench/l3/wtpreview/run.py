#!/usr/bin/env python3
"""LMAP-UE runner: generated cases (boundaries + random) judged by Node on the exact Lair 5144fa1c7 functions of
backend/worktrees.ts (found by name, copied unchanged) under a fake git; hand Rust and Pruv compared on rs/rust and rs/llvm;
mutants of root.pruv; structure check; smoke perf cells with allocs and peak heap.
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
SRC = 'src/backend/worktrees.ts'
SLICES_SHA = '40a43ada90134366860b9ea567f595462c653b0baf7a24a824095c613ee56983'  # sha256 of the extracted worktrees.ts functions at COMMIT

FUNCS = ['gitReason', 'hasCommit', 'trackedDirty', 'branchExists', 'mergeBaseOf', 'revParse', 'isAncestor', 'mergeInProgress',
         'statusEntries', 'statusLines', 'unresolved', 'conflictFiles', 'statusSummary', 'plannedPaths', 'overwriteRisks',
         'sourceCheck', 'aheadBehind', 'mergePreview', 'remoteLost', 'autoDeletable', 'cleanPreview']
CONSTS = ['const NO_BASE =', 'const STATUS_LINES =', 'const LOSE_NAMES =', 'const isDirectory =']

PREAMBLE = r'''type WorktreeRecord = any; type WireText = any; type WorktreeMergePreview = any; type WorktreeCleanPreview = any;
type WorktreeRemoteMerge = any; type WorktreeMergeMethod = any; type WorktreeMergeStep = any;
class WireError extends Error { wire: any; constructor(w: any, m: string) { super(m); this.wire = w; } }
const wire = (key: string, args?: any) => ({ key, args });
const gitReasonEn = (_r: any) => 'en';
const join = (...p: string[]) => p.join('/');
let W: any = {};
export let record: any = {};
const gitRun = async (dir: string, args: string[], _t?: number) => W.run(dir, args);
const stat = async (_p: string) => ({ isDirectory: () => W.dirExists });
const lstat = async (p: string) => { if (W.nestedKeys.has(p)) return {}; throw new Error('no'); };
const sameAsSource = async (copy: string, _src: string) => W.same.includes(copy.slice(2));
const baseChanges = async (_r: any) => ({ entries: [] as any[], dropped: 0 });
const asciiTrim = (s: string) => s.replace(/^[ \t\n\v\f\r]+|[ \t\n\v\f\r]+$/g, '');
const cutUnits = (s: string, n: number) => { if (s.length <= n) return s; let e = n; const c = s.charCodeAt(e - 1); if (c >= 0xD800 && c <= 0xDBFF) e--; return s.slice(0, e); };
const cpCmp = (a: string, b: string) => { const x = Array.from(a), y = Array.from(b); for (let i = 0; i < Math.min(x.length, y.length); i++) { const d = x[i].codePointAt(0)! - y[i].codePointAt(0)!; if (d) return d; } return x.length - y.length; };
const ok = (out = '') => ({ code: 0, out, err: '', timedOut: false });
const no = (code = 1) => ({ code, out: '', err: '', timedOut: false });
export function setWorld(w: any) {
  W = { st: '', names: '', diffU: '', short: '', mergeD: false, merging: false, dirtyS: false, headOk: true, head: 'a'.repeat(40), baseExists: true,
    dirExists: true, srcBranch: null, abCode: 0, abOut: '0 0', subjOk: false, subj: '', lsOuts: [], has: {}, isAnc: {}, cnt: {}, landed: false,
    unmergedOut: '0', links: '', nestedGit: [], same: [], cap: 10, merges: [], branch: 'feat', baseRef: 'main', mergedOids: null, ...w };
  W.lsIdx = 0;
  LOSE_NAMES = W.cap;
  W.nestedKeys = new Set(W.nestedGit.map((p: string) => `d/${p}/.git`));
  record = { dir: 'd', sourceRoot: 's', baseRef: W.baseRef, baseOid: '0'.repeat(40), branch: W.branch,
    ...(W.merges.length ? { remoteMerges: W.merges } : {}), ...(W.mergedOids ? { merged: W.mergedOids.map((o: string) => ({ sourceOid: o })) } : {}) };
  W.run = (dir: string, args: string[]) => {
    const last = args[args.length - 1];
    switch (args[0]) {
      case 'status':
        if (args.includes('-z')) return ok(args.includes('--ignored') ? (W.stIgn ?? W.st) : W.st);
        return ok(args.includes('--short') ? W.short : (W.dirtyS ? 'M x\n' : ''));
      case 'show-ref': return W.baseExists ? ok() : no();
      case 'rev-parse':
        if (last === 'MERGE_HEAD') return (dir === 's' ? W.merging : W.mergeD) ? ok('e'.repeat(40) + '\n') : no();
        if (last === 'HEAD') return dir === 'd' ? (W.headOk ? ok(W.head + '\n') : no()) : ok('e'.repeat(40) + '\n');
        return ok('d'.repeat(40) + '\n');
      case 'symbolic-ref': return W.srcBranch !== null ? ok(W.srcBranch + '\n') : no();
      case 'merge-base': {
        if (args[1] !== '--is-ancestor') return ok('mb\n');
        const [a, b] = args.slice(2);
        return (W.isAnc[`${a}>${b}`] || (b.startsWith('refs/heads/') && W.landed)) ? ok() : no();
      }
      case 'diff': return ok(args.includes('--diff-filter=U') ? W.diffU : W.names);
      case 'ls-files': return ok(args.includes('-s') ? W.links : (W.lsOuts[W.lsIdx++] ?? ''));
      case 'log': return W.subjOk ? ok(W.subj + '\n') : no();
      case 'cat-file': return W.has[args[2].replace('^{commit}', '')] ? ok() : no();
      case 'rev-list':
        if (args[1] === '--left-right') return W.abCode === 0 ? ok(W.abOut) : no(W.abCode);
        { const range = args[2]; if (range.startsWith('refs/heads/')) return ok(W.unmergedOut); const o = range.split('..')[0]; return W.cnt[o] !== undefined ? ok(W.cnt[o]) : no(); }
      default: throw new Error('git ' + args.join(' '));
    }
  };
}
export { gitReason, statusEntries, unresolved, conflictFiles, statusSummary, plannedPaths, overwriteRisks, aheadBehind, remoteLost, autoDeletable, cleanPreview, mergePreview };
'''
SPEC_SORT = '.sort()'

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=1500)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding src/backend/worktrees.ts at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()


def lair_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{f}'], capture_output=True, text=True, check=True).stdout


def extract(lines, name):
    pat = re.compile(rf'^(export )?(async )?function {name}\(')
    i = next(k for k, l in enumerate(lines) if pat.match(l))
    j = i
    while lines[j] != '}':
        j += 1
    return lines[i:j + 1]


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir(parents=True)
    lines = lair_text(SRC).split('\n')
    body = []
    for n in FUNCS:
        body += [l.replace('export ', '', 1) if l.startswith('export ') else l for l in extract(lines, n)]
    for c in CONSTS:
        body += [next(l for l in lines if l.startswith(c))]
    text = '\n'.join(body)
    sha = hashlib.sha256(text.encode()).hexdigest()
    if SLICES_SHA is not None:
        assert sha == SLICES_SHA, ('worktrees.ts functions changed', sha)
    (WORK / 'slices.sha').write_text(sha + '\n')
    text = text.replace('const LOSE_NAMES = 10;', 'let LOSE_NAMES = 10;')
    assert 'let LOSE_NAMES' in text
    (dst / 'wt_ts.ts').write_text(PREAMBLE + text + '\n')
    spec = text

    def sub(a, b, n=1):
        nonlocal spec
        assert spec.count(a) == n, (a, spec.count(a))
        spec = spec.replace(a, b)
    ws = '[ \\t\\n\\v\\f\\r]+'
    sub("(result.err || result.out).trim().split(/\\r?\\n/).slice(-3).join(' ').replace(/\\s+/g, ' ')", f"asciiTrim(result.err || result.out).split(/\\r?\\n/).slice(-3).join(' ').replace(/{ws}/g, ' ')")
    sub('text.slice(0, 300)', 'cutUnits(text, 300)')
    sub('result.out.trim().split(/\\s+/).map(Number)', f"asciiTrim(result.out).split(/{ws}/).map(t => /^[0-9]{{1,15}}$/.test(t) ? Number(t) : NaN)")
    sub('counts.ahead === 1 && subject.code === 0 && subject.out.trim() ? subject.out.trim().slice(0, 200)', 'counts.ahead === 1 && subject.code === 0 && asciiTrim(subject.out) ? cutUnits(asciiTrim(subject.out), 200)')
    sub('.sort()', '.sort(cpCmp)', 2)
    (dst / 'wt_spec.ts').write_text(PREAMBLE + spec + '\n')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def b(x):
    return '1' if x else '0'


def lx(xs):
    return ' '.join([str(len(xs))] + [hx(x) for x in xs])


UNI_EDGE = [' ', '　', '﻿', ' ', ' ', ' ']
HEAD = 'a' * 40
WORDS = ['alpha', 'beta', 'gamma', 'fatal:', 'error:', 'not a git', 'repository', '한글', 'é', '😀', 'x', 'path/to/file', 'merge', 'HEAD']
SEPS = [' ', ' ', ' ', '\n', '\n', '  ', '\t', '\r\n', '\n\n', '\n \n']
PATHS = ['a', 'b/c', 'd/', 'e/', 'f.txt', 'sub', 'sub/', '한/x', 'x y', 'ab😀', 'z', 'z/', 'dir/file.rs', 'a b/c d', 'README.md', 'src/lib.rs', '-x', 'é/']
CODES = ['M ', ' M', '??', '!!', 'A ', 'UU', 'AA', 'DD', '  ', 'MM', 'R ', 'D ', ' D', 'UD', 'DU', 'AU', 'UA', 'U ', ' U']


def text(r, lo=0, hi=60):
    n = r.randint(lo, hi)
    out = ''
    for _ in range(n):
        out += r.choice(WORDS) + r.choice(SEPS)
    return out


def msg(r):
    t = text(r, 0, 12)
    kd = ''
    roll = r.random()
    if roll < 0.35:
        t = text(r, 40, 120)                      # over 300 chars
    if r.random() < 0.15:
        t = r.choice(['  ', '\n', '\t ', '']) + t + r.choice(['  ', '\n', ' \t'])
    if r.random() < 0.08:
        t = r.choice(UNI_EDGE) + t + r.choice(UNI_EDGE)
        kd = 'KD-1'
    return t, kd


def mk_t(timed, err, out, kd=''):
    return {'k': 'T', 'timed': timed, 'err': err, 'out': out, 'kd': kd, 'line': f'T {b(timed)} {hx(err)} {hx(out)}'}


def items(r, n, dirs=True):
    out = []
    for _ in range(n):
        roll = r.random()
        if roll < 0.08:
            out.append(r.choice(['', 'ab', 'abc', 'x', 'M ']))      # shorter than 4: dropped
        elif roll < 0.14:
            out.append(r.choice(['abc', 'a b', 'xyz']) + r.choice(WORDS))   # odd junk, ASCII first three
        else:
            out.append(r.choice(CODES) + ' ' + r.choice(PATHS))
    return out


def st_out(its, trailing=None):
    s = '\0'.join(its)
    return s + ('\0' if (trailing if trailing is not None else True) else '')


def mk_s(out):
    return {'k': 'S', 'w': {'st': out}, 'line': f'S {hx(out)}'}


def mk_u(merging, out):
    return {'k': 'U', 'w': {'st': out, 'mergeD': merging}, 'line': f'U {b(merging)} {hx(out)}'}


def mk_z(out):
    return {'k': 'Z', 'w': {'diffU': out}, 'line': f'Z {hx(out)}'}


def mk_y(out):
    return {'k': 'Y', 'w': {'short': out}, 'line': f'Y {hx(out)}'}


def mk_l(inc, names, dirty):
    return {'k': 'L', 'inc': inc, 'w': {'names': names, 'st': dirty}, 'line': f'L {b(inc)} {hx(names)} {hx(dirty)}'}


def mk_o(outs):
    return {'k': 'O', 'paths': [f'p{i}' for i in range(100 * (len(outs) // 2))], 'w': {'lsOuts': outs}, 'line': 'O ' + lx(outs)}


def mk_a(code, out, kd=''):
    return {'k': 'A', 'kd': kd, 'w': {'abCode': code, 'abOut': out}, 'line': f'A {code} {hx(out)}'}


def oid(i):
    return format(i, 'x').rjust(40, 'b')


def mk_r(merges):
    """merges: list of (has, is_head, anc, count_ok, count, rev_anc)"""
    w = {'has': {}, 'isAnc': {}, 'cnt': {}, 'merges': []}
    head_has = None
    fixed = []
    for i, (has, ih, anc, cok, cnt, rev) in enumerate(merges):
        if ih:
            head_has = has if head_has is None else head_has
            has = head_has
        fixed.append((has, ih, anc, cok, cnt, rev))
        o = HEAD if ih else oid(i)
        w['merges'].append({'headOid': o, 'number': i})
        w['has'][o] = has
        if not ih:
            w['isAnc'][f'{o}>{HEAD}'] = anc
            w['isAnc'][f'{HEAD}>{o}'] = rev
            w['cnt'][o] = str(cnt) if cok else 'x'
    line = ' '.join(['R', str(len(fixed))] + [t for m in fixed for t in (b(m[0]), b(m[1]), b(m[2]), b(m[3]), str(m[4]), b(m[5]))])
    return {'k': 'R', 'head': HEAD, 'w': w, 'line': line}


def mk_d(has_oid, is_base, merged_eq, hits):
    w = {'has': {}, 'isAnc': {}, 'merges': [], 'branch': 'main' if is_base else 'feat', 'mergedOids': [HEAD if merged_eq else 'f' * 40]}
    for i, (has, anc) in enumerate(hits):
        o = oid(i)
        w['merges'].append({'headOid': o, 'number': i})
        w['has'][o] = has
        w['isAnc'][f'{HEAD}>{o}'] = anc
    line = ' '.join(['D', b(has_oid), b(is_base), b(merged_eq), str(len(hits))] + [t for h in hits for t in (b(h[0]), b(h[1]))])
    return {'k': 'D', 'oid': HEAD if has_oid else None, 'w': w, 'line': line}


def mk_n(unmerged, cap, entries, links, extra_nested=(), extra_links=()):
    """entries: (code, path, same); links: nested link paths; extra_nested: entry paths that have a .git folder"""
    nested = set(links) | set(extra_nested)
    es = []
    for code, path, same in entries:
        stripped = path[:-1] if path.endswith('/') else path
        es.append((code, path, stripped in nested, same))
    st = ''.join(f'{c} {p}\0' for c, p, _, _ in es)
    lk = ''.join(f'160000 abc 0\t{p}\0' for p in list(links) + list(extra_links))
    w = {'st': st, 'links': lk, 'cap': cap, 'unmergedOut': str(unmerged), 'nestedGit': sorted(nested),
         'same': [(p[:-1] if p.endswith('/') else p) for c, p, _, s in es if s]}
    seen_l = list(dict.fromkeys(p for p in list(links) + list(extra_links) if p in nested))
    line = ' '.join(['N', str(unmerged), str(cap), str(len(es))] + [t for c, p, n_, s in es for t in (hx(c), hx(p), b(n_), b(s))] + [lx(seen_l)])
    return {'k': 'N', 'w': w, 'line': line}


def mk_m(base, base_exists, dir_exists, head_ok, has_src, src, merging, dirty, risks, conflicted, lines, landed, ahead, subject_ok, subject, branch, kd=''):
    w = {'baseRef': base, 'baseExists': base_exists, 'dirExists': dir_exists, 'headOk': head_ok, 'srcBranch': src if has_src else None,
         'merging': merging, 'dirtyS': dirty, 'lsOuts': ['\0'.join(risks), ''], 'names': 'p0\0', 'mergeD': conflicted,
         'st': ''.join(f'M  f{i}\0' for i in range(lines)), 'landed': landed, 'abOut': f'0 {ahead}', 'subjOk': subject_ok, 'subj': subject, 'branch': branch}
    line = ' '.join(['M', hx(base), b(base_exists), b(dir_exists), b(head_ok), b(has_src), hx(src), b(merging), b(dirty), str(len(risks))]
                    + [hx(x) for x in risks] + [b(conflicted), str(lines), b(landed), str(ahead), b(subject_ok), hx(subject), hx(branch)])
    return {'k': 'M', 'kd': kd, 'w': w, 'line': line}


def gen_t(r):
    err, kd = msg(r)
    out, kd2 = msg(r)
    mode = r.random()
    if mode < 0.2:
        err = ''
    elif mode < 0.3:
        err = out = ''
    elif mode < 0.38:
        err = r.choice(['', ' ', '\n', '\t\n '])
    return mk_t(r.random() < 0.08, err, out, kd or kd2)


def gen_s(r):
    return mk_s(st_out(items(r, r.choice([0, 1, 2, 4, 8])), r.random() < 0.8))


def gen_u(r):
    its = items(r, r.choice([0, 1, 3, 6]))
    if r.random() < 0.3:
        its.append(r.choice(['UU', 'AA', 'DD', 'UD', 'DU', 'AU', 'UA', 'U ', ' U', 'MM', 'AD', 'DA']) + ' ' + r.choice(PATHS))
    r.shuffle(its)
    return mk_u(r.random() < 0.25, st_out(its))


def names_out(r, n):
    pool = r.sample(PATHS, min(len(PATHS), 8))
    xs = [r.choice(pool) for _ in range(n)]
    if r.random() < 0.3:
        xs.insert(r.randint(0, len(xs)), '')
    return '\0'.join(xs) + ('\0' if r.random() < 0.7 else '')


def gen_z(r):
    return mk_z(names_out(r, r.choice([0, 1, 3, 6])))


def gen_y(r):
    n = r.choice([0, 1, 3, 29, 30, 31, 35, 40])
    lines = [r.choice([' M ', '?? ', 'MM ', '', 'A  ']) + r.choice(PATHS) if r.random() > 0.1 else '' for _ in range(n)]
    sep = r.choice(['\n', '\r\n', '\n'])
    out = sep.join(lines) + r.choice(['', '\n', '\r\n'])
    if r.random() < 0.1:
        out = out.replace('\n', '\r\n', 1) + '\r'
    return mk_y(out)


def gen_l(r):
    return mk_l(r.random() < 0.6, names_out(r, r.choice([0, 1, 3, 5])), st_out(items(r, r.choice([0, 1, 3, 5])), r.random() < 0.8))


POOL = ['a', 'b', 'c/d', 'e f', 'g/h/i', '한', 'x😀', 'y', 'dir/z', 'Aa', 'aA', 'é']


def gen_o(r):
    k = r.choice([0, 1, 1, 2, 3])
    outs = []
    for _ in range(2 * k):
        xs = [r.choice(POOL) for _ in range(r.choice([0, 1, 3, 6]))]
        outs.append('\0'.join(xs) + r.choice(['', '\0']))
    return mk_o(outs)


NUMS = ['0', '1', '2', '10', '123', '999999999999999']
AB_PLAIN = ['{a} {b}', '{a}\t{b}', ' {a} {b} \n', '{a}\n{b}', '{a}  {b}', '{a} {b} 7', '{a}\r\n{b}\r\n']
AB_ODD = ['', ' ', '1', 'a b', '1 b', 'a 1', '\n', '1,2', '1 -', 'Infinity 1', '1 NaN']
AB_FORMS = ['-1 2', '1 -2', '+1 2', '1e3 2', '0x10 1', '1.5 2', '0b11 1', ' 1_0 2', '1. 2', '.5 2', '0o7 1']


def gen_a(r):
    roll = r.random()
    a, bb = r.choice(NUMS), r.choice(NUMS)
    if roll < 0.55:
        return mk_a(0, r.choice(AB_PLAIN).format(a=a, b=bb))
    if roll < 0.7:
        return mk_a(0, r.choice(AB_ODD))
    if roll < 0.78:
        return mk_a(r.choice([1, 128, 255, -1]), r.choice(AB_PLAIN).format(a=a, b=bb))
    if roll < 0.9:
        return mk_a(0, r.choice(AB_FORMS), 'KD-2')
    return mk_a(0, r.choice(['1234567890123456 1', '1 1234567890123456', '9007199254740991 1', '1 99999999999999999999']), 'KD-4')


def gen_r(r):
    n = r.choice([0, 1, 2, 3, 4, 6])
    return mk_r([(r.random() < 0.8, r.random() < 0.2, r.random() < 0.5, r.random() < 0.85, r.choice([0, 1, 2, 3, 5, 17, 999999999999999]), r.random() < 0.4) for _ in range(n)])


def gen_d(r):
    return mk_d(r.random() < 0.85, r.random() < 0.15, r.random() < 0.3, [(r.random() < 0.7, r.random() < 0.5) for _ in range(r.choice([0, 1, 2, 4]))])


def gen_n(r):
    n = r.choice([0, 1, 2, 4, 6, 9, 14])
    paths = r.sample(PATHS, min(len(PATHS), n))
    seen, entries = set(), []
    for p in paths:
        s = p[:-1] if p.endswith('/') else p
        if s in seen:
            continue
        seen.add(s)
        entries.append((r.choice(['!!', '!!', '??', '??', ' M', 'M ', 'A ', '  ', 'MM']), p, r.random() < 0.4))
    pool = [p[:-1] if p.endswith('/') else p for p in PATHS] + ['lnk', 'sub2/x']
    links = r.sample(pool, r.choice([0, 0, 1, 2, 3]))
    extra = [e[1][:-1] if e[1].endswith('/') else e[1] for e in entries if r.random() < 0.3]
    cap = r.choice([10, 10, 10, 0, 1, 2, 3, 5, 12])
    return mk_n(r.choice([0, 0, 1, 2, 7, 999999999999999]), cap, entries, list(dict.fromkeys(links)), extra, r.sample(pool, r.choice([0, 1])))


def gen_m(r):
    base = r.choice(['main', 'main', 'main', 'dev', '', '한글'])
    has_src = r.random() < 0.85
    src = r.choice([base, base, 'dev', 'other', 'x y']) if has_src else ''
    if has_src and not src:
        src = 'other'
    risks = sorted(r.sample(POOL, r.choice([0, 0, 1, 2, 4, 5, 6, 8])))
    subject = r.choice(['', ' ', 'fix: a', 'add b ', '  lead', 'x' * 250, 'é' * 150, '한글 제목'])
    kd = ''
    if r.random() < 0.08:
        subject = r.choice(UNI_EDGE) + 'subj' + r.choice(UNI_EDGE)
        kd = 'KD-1'
    return mk_m(base, r.random() < 0.9, r.random() < 0.9, r.random() < 0.9, has_src, src, r.random() < 0.15, r.random() < 0.2, risks, r.random() < 0.2,
                r.choice([0, 0, 1, 2, 5]), r.random() < 0.4, r.choice([0, 1, 1, 2]), r.random() < 0.8, subject, r.choice(['feat', 'wt/한', 'fix a']), kd)


def gen_cases():
    r = random.Random(args.seed)
    gens = [gen_t] * 3 + [gen_s] * 3 + [gen_u] * 2 + [gen_z, gen_y, gen_y, gen_l, gen_l, gen_o, gen_o, gen_a, gen_a, gen_a, gen_r, gen_r, gen_d, gen_n, gen_n, gen_n, gen_m, gen_m, gen_m]
    cases = [r.choice(gens)(r) for _ in range(args.random)]
    # boundaries: the 300-unit cut with an astral glyph, three-line tails, 30 summary lines, 100-path chunks, the 5-file overwrite list
    for k in (297, 298, 299, 300, 301, 302):
        for glyph in ('x', '😀', 'é', '한'):
            kd = 'KD-3' if glyph == '😀' else ''
            cases.append(mk_t(False, 'x' * k + glyph + 'tail', '', kd))
            cases.append(mk_t(False, 'x' * (k - 1) + glyph, '', kd))
    for k in (0, 1, 2, 3, 4, 5):
        cases.append(mk_t(False, '\n'.join(f'l{i}' for i in range(k)), 'out'))
        cases.append(mk_t(False, '', '\r\n'.join(f'o{i}' for i in range(k)) + '\r\n'))
    cases += [mk_t(True, 'x', 'y'), mk_t(False, '', ''), mk_t(False, '   ', 'out text'), mk_t(False, '\n\n\n', ''), mk_t(False, 'a\n\n\nb', '')]
    for k in (28, 29, 30, 31, 32):
        cases.append(mk_y('\n'.join(f' M f{i}' for i in range(k)) + '\n'))
    for sz in (4, 5):
        cases.append(mk_o(['\0'.join(f'f{i}' for i in range(sz)), '']))
    cases.append(mk_o(['\0'.join(sorted(POOL[:6])), '\0'.join(sorted(POOL[3:9]))] * 2))
    cases.append(mk_o(['x\0', '', '', 'y\0']))
    for risks in range(0, 9):
        cases.append(mk_m('main', True, True, True, True, 'main', False, False, [f'r{i}' for i in range(risks)], False, 1, False, 1, True, 's', 'feat'))
    for lines, landed in ((0, True), (0, False), (1, True), (3, False)):
        cases.append(mk_m('main', True, True, True, True, 'main', False, False, [], False, lines, landed, 1, True, 'subject', 'feat'))
        cases.append(mk_m('main', True, True, True, True, 'main', False, False, [], True, lines, landed, 2, True, 'subject', 'feat'))
    cases.append(mk_m('main', True, True, True, False, '', True, True, ['a'], True, 0, True, 1, True, 'x', 'feat'))
    cases.append(mk_m('main', True, True, True, True, 'dev', True, True, ['a'], True, 0, True, 1, True, 'x', 'feat'))
    cases.append(mk_m('', True, True, True, True, 'main', False, False, [], False, 0, False, 0, False, '', ''))
    cases.append(mk_m('main', False, False, False, True, 'main', False, False, [], False, 0, False, 0, False, '', ''))
    cases.append(mk_m('main', True, False, False, True, 'main', False, False, [], False, 0, False, 0, False, '', ''))
    cases.append(mk_m('main', True, True, False, True, 'main', False, False, [], False, 0, False, 0, False, '', ''))
    cases.append(mk_m('main', True, True, True, True, 'main', False, False, [], False, 0, False, 1, True, 'é' * 200 + 'tail', 'b'))
    cases.append(mk_m('main', True, True, True, True, 'main', False, False, [], False, 0, False, 1, True, 'x' * 199 + '😀', 'b', 'KD-3'))
    cases.append(mk_a(0, '1 2'))
    cases.append(mk_n(0, 10, [], []))
    cases.append(mk_n(3, 2, [('??', 'a', False), ('!!', 'b', False), (' M', 'c', False)], ['n1', 'n0']))
    cases.append(mk_n(1, 10, [('!!', 'e/', False), ('??', 'x/', False), ('  ', 'p/', False)], [], ['e', 'x', 'p']))
    cases.append(mk_n(0, 10, [('!!', 'k', True), ('!!', 'k2/', True)], ['k'], ['k2']))
    cases.append(mk_n(0, 10, [('??', f'f{i}', False) for i in range(15)], []))
    cases.append(mk_n(0, 10, [('??', 'x😀', False), ('??', 'xＡ', False)], ['Ａb', '😀b'], (), ()))
    cases[-1]['kd'] = 'KD-2'
    cases.append(mk_r([]))
    cases.append(mk_r([(True, True, False, False, 0, False), (True, False, True, True, 0, False)]))
    cases.append(mk_r([(True, False, True, True, 3, False), (True, False, True, True, 3, False)]))
    cases.append(mk_r([(True, False, False, False, 0, True), (False, False, True, True, 1, False), (True, False, True, False, 1, False)]))
    cases.append(mk_d(True, False, False, []))
    return cases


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
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand/wtpreview.rs')))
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
        want, spec_row, kd = e.split('\t')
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
    return ans


def diffs(exe, lane, cases, backend='rust'):
    rows = output(exe, lane, [c['line'] for c in cases])
    return [(i, c['k'], c['want'][:80], r[0][:80]) for i, (c, r) in enumerate(zip(cases, rows))
            if norm(backend, c['k'], c['want']) != norm(backend, c['k'], r[0])]


MUTANTS = {
    'units_astral': ('  if b >= 240 {\n    return 2;\n  }\n  return 1;', '  if b >= 240 {\n    return 1;\n  }\n  return 1;'),
    'units_cont': ('if b >= 128 && b < 192 {', 'if b >= 128 && b < 150 {'),
    'cut_units_lt': ('if units + u <= max {', 'if units + u < max {'),
    'ws_no_cr': ('b == 32 || (b >= 9 && b <= 13)', 'b == 32 || (b >= 9 && b <= 12)'),
    'reason_two_lines': ('if newlines == 3 {\n        start = i + 1;', 'if newlines == 2 {\n        start = i + 1;'),
    'reason_start_in': ('if newlines == 3 {\n        start = i + 1;', 'if newlines == 3 {\n        start = i;'),
    'reason_no_trim_head': ('let mut lo: usize = 0;\n  while lo < n && is_ws(u8(bytes[lo]))\n    invariant lo <= n && n <= usize(len(bytes))\n    decreases n - lo\n  {\n    lo = lo + 1;\n  }\n  let mut hi: usize = n;\n  while hi > lo && is_ws(u8(bytes[hi - 1]))\n    invariant lo <= hi && hi <= n && n <= usize(len(bytes))\n    decreases hi - lo\n  {\n    hi = hi - 1;\n  }\n  // the start',
                            'let mut lo: usize = 0;\n  while false && lo < n && is_ws(u8(bytes[lo]))\n    invariant lo <= n && n <= usize(len(bytes))\n    decreases n - lo\n  {\n    lo = lo + 1;\n  }\n  let mut hi: usize = n;\n  while hi > lo && is_ws(u8(bytes[hi - 1]))\n    invariant lo <= hi && hi <= n && n <= usize(len(bytes))\n    decreases hi - lo\n  {\n    hi = hi - 1;\n  }\n  // the start'),
    'reason_pick_out': ('if len(err) == 0 {\n    return reason_of(out);', 'if len(out) != 0 {\n    return reason_of(out);'),
    'reason_cap_301': ('cut_units(collapsed, 0, usize(len(collapsed)), 300)', 'cut_units(collapsed, 0, usize(len(collapsed)), 301)'),
    'reason_timeout_text': ('"시간이 너무 오래 걸려 멈췄어."', '"시간이 너무 오래 걸려 멈췄어"'),
    'reason_none_text': ('"Git 이 이유를 알리지 않았어."', '"Git 이 이유를 알리지 않았어"'),
    'split_z_empties': ('if i > s && len(res) < 1099511627776 {', 'if len(res) < 1099511627776 {'),
    'split_z_last': ('if i == n || u8(bytes[i]) == 0 {', 'if i < n && u8(bytes[i]) == 0 {'),
    'entry_path_from_2': ('path: piece(item, 3, usize(len(item)))', 'path: piece(item, 2, usize(len(item)))'),
    'entries_min_5': ('if len(item) >= 4 && len(item) <= 1099511627776 && ascii3(item) {', 'if len(item) >= 5 && len(item) <= 1099511627776 && ascii3(item) {'),
    'unmerged_u': ('if u8(b[i]) == 85 {', 'if u8(b[i]) == 86 {'),
    'unmerged_aa': ('(u8(b[0]) == 65 && u8(b[1]) == 65)', '(u8(b[0]) == 65 && u8(b[1]) == 64)'),
    'unmerged_dd': ('(u8(b[0]) == 68 && u8(b[1]) == 68)', '(u8(b[0]) == 68 && u8(b[1]) == 69)'),
    'unresolved_merging': ('  if merging {\n    return true;\n  }\n  let mut i: usize = 0;', '  if false {\n    return true;\n  }\n  let mut i: usize = 0;'),
    'summary_cap_29': ('while i <= n && len(res) < 30', 'while i <= n && len(res) < 29'),
    'summary_keep_cr': ('if i < n && e > s && u8(bytes[e - 1]) == 13 {', 'if false && i < n && e > s && u8(bytes[e - 1]) == 13 {'),
    'summary_empties': ('if e > s {\n        res = vec_push::<String>(move res, piece(out, s, e));', 'if e >= s {\n        res = vec_push::<String>(move res, piece(out, s, e));'),
    'strip_slash_char': ('u8(b[m - 1]) == 47 {\n    return piece(p, 0, m - 1);', 'u8(b[m - 1]) == 46 {\n    return piece(p, 0, m - 1);'),
    'planned_dirty_dups': ('fresh = set_insert::<ref str>(inout seen, vec_get::<String>(dirty, i64(b)));', 'fresh = true;'),
    'planned_listed_dups': ('fresh = set_insert::<ref str>(inout seen, vec_get::<String>(listed, i64(a)));', 'fresh = true;'),
    'risks_desc': ('fn by_path(a: PathKey, b: PathKey) -> i64 {\n  return str_cmp(a.path, b.path);', 'fn by_path(a: PathKey, b: PathKey) -> i64 {\n  return str_cmp(b.path, a.path);'),
    'risks_dups': ('if len(out) == 0 || !string_eq(', 'if true || !string_eq('),
    'nested_desc': ('fn by_nested(a: PathKey, b: PathKey) -> i64 {\n  return str_cmp(a.path, b.path);', 'fn by_nested(a: PathKey, b: PathKey) -> i64 {\n  return str_cmp(b.path, a.path);'),
    'digits_len_16': ('if a == b || b - a > 15 {', 'if a == b || b - a > 16 {'),
    'digits_nine': ('if c < 48 || c > 57 {', 'if c < 48 || c > 56 {'),
    'ab_code': ('if code != 0 {\n    return bad;', 'if code < 0 {\n    return bad;'),
    'ab_swapped': ('AB { ok: true, ahead: u64(ahead), behind: u64(behind) }', 'AB { ok: true, ahead: u64(behind), behind: u64(ahead) }'),
    'remote_tie_le': ('if ok && (!best.found || c < best.count) {', 'if ok && (!best.found || c <= best.count) {'),
    'remote_head_false': ('if m.is_head {\n        ok = true;', 'if m.is_head {\n        ok = false;'),
    'remote_rev_false': ('} else if m.rev_anc {\n        ok = true;', '} else if m.rev_anc {\n        ok = false;'),
    'remote_has_ignored': ('    if m.has {\n      let mut ok', '    if true {\n      let mut ok'),
    'remote_count_ok_ignored': ('if m.count_ok {\n          ok = true;', 'if true {\n          ok = true;'),
    'remote_at_zero': ('best = Best { found: true, count: c, at: k };', 'best = Best { found: true, count: c, at: 0 };'),
    'deletable_base': ('if !has_oid || is_base {', 'if !has_oid {'),
    'deletable_hit_or': ('vec_get::<RemoteHit>(hits, i64(i)).has && vec_get::<RemoteHit>(hits, i64(i)).anc', 'vec_get::<RemoteHit>(hits, i64(i)).has || vec_get::<RemoteHit>(hits, i64(i)).anc'),
    'deletable_merged': ('if merged_eq {\n    return true;', 'if merged_eq {\n    return false;'),
    'clean_space_code': ('if slash && !code_is(e.code, 32, 32) && e.nested_git {', 'if slash && e.nested_git {'),
    'clean_same_slash': ('if !slash && e.same {', 'if e.same {'),
    'clean_ignored_code': ('if code_is(e.code, 33, 33) {', 'if code_is(e.code, 33, 34) {'),
    'clean_untracked_code': ('} else if code_is(e.code, 63, 63) {', '} else if code_is(e.code, 63, 64) {'),
    'clean_lose_unmerged': ('if unmerged > 0 {\n    lose = lose + 1;', 'if unmerged > 5 {\n    lose = lose + 1;'),
    'clean_names_cap0': ('if unmerged > 0 && cap > 0 {', 'if unmerged > 0 {'),
    'clean_nested_dups': ('if !nested_has(nested, e.path, path_end) && len(nested) < 1099511627776 {', 'if len(nested) < 1099511627776 {'),
    'gate_no_base': ('if len(base) == 0 {\n    return Gate::NoBase;', 'if len(base) == 1 {\n    return Gate::NoBase;'),
    'gate_dir': ('if !dir_exists {', 'if dir_exists {'),
    'merge_nothing_or': ('if lines == 0 && landed {', 'if lines == 0 || landed {'),
    'merge_unresolved_kind': ('head = push_row(move head, plain(Problem::Unresolved));', 'head = push_row(move head, plain(Problem::Merging));'),
    'merge_src_eq': ('} else if !string_eq(src, base) {', '} else if string_eq(src, base) {'),
    'merge_dirty_never': ('} else if dirty {', '} else if false {'),
    'merge_more_ge5': ('if len(risks) > 5 {', 'if len(risks) >= 5 {'),
    'merge_more_count': ('more: usize(len(risks)) - 5', 'more: usize(len(risks)) - 4'),
    'first_five_4': ('while i < usize(len(risks)) && i < 5', 'while i < usize(len(risks)) && i < 4'),
    'first_five_sep': ('o = push_text(move o, ", ");', 'o = push_text(move o, ",");'),
    'message_ahead_ge': ('if ahead == 1 && subject_ok && hi > lo {', 'if ahead >= 1 && subject_ok && hi > lo {'),
    'message_cap_201': ('cut_units(subject, lo, hi, 200)', 'cut_units(subject, lo, hi, 201)'),
    'message_subject_ok': ('if ahead == 1 && subject_ok && hi > lo {', 'if ahead == 1 && hi > lo {'),
    'message_suffix': ('" 합치기"', '" 합치기!"'),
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
    h, p = shapes('hand/wtpreview.rs'), shapes('root.pruv')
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
    cells = []
    for tag, n, reps in (('M', 2000, 200), ('L', 20000, 10)):
        its = [r.choice(CODES) + ' ' + f'dir{k % 50}/file{k}.rs' for k in range(n)]
        out = st_out(its)
        cells.append((f'status_{tag}', mk_s(out), reps))
        cells.append((f'unresolved_{tag}', mk_u(False, out), reps))
        names = '\0'.join(f'src/mod{k % 100}/f{k}.rs' for k in range(n)) + '\0'
        cells.append((f'planned_{tag}', mk_l(True, names, st_out(its[: n // 4])), reps))
        cells.append((f'conflict_{tag}', mk_z(names), reps))
        outs = ['\0'.join(f'p/{r.randrange(n)}.txt' for _ in range(n // 2)) + '\0' for _ in range(4)]
        cells.append((f'risks_{tag}', mk_o(outs), reps))
        entries = [(r.choice(['!!', '??', ' M', 'M ']), f'dir{k % 50}/f{k}.rs' if k % 40 else f'sub{k}/', k % 3 == 0) for k in range(n)]
        links = [f'sub{k}' for k in range(0, n, 40)][: max(n // 40, 1)]
        cells.append((f'clean_{tag}', mk_n(3, 10, entries, links[: n // 40 // 2 or 1], [e[1][:-1] for e in entries if e[1].endswith('/')][: n // 80]), reps))
        err = ''.join(f'fatal: line {k} of a long message\n' for k in range(n * 3 if tag == 'L' else n))
        cells.append((f'reason_{tag}', mk_t(False, err[:1048000], ''), reps))
        cells.append((f'summary_{tag}', mk_y('\n'.join(f' M f{k}' for k in range(n)) + '\n'), reps))
    cells.append(('remote_tiny', mk_r([(True, False, True, True, 3, False)] * 5), 20000))
    cells.append(('merge_tiny', mk_m('main', True, True, True, True, 'main', False, True, [f'r{i}' for i in range(8)], False, 3, False, 1, True, 'subject', 'feat'), 20000))
    cells.append(('ahead_tiny', mk_a(0, '12 34\n'), 20000))
    cells.append(('deletable_tiny', mk_d(True, False, False, [(True, False)] * 4), 20000))
    out = []
    for name, cs, n in cells:
        cs['name'] = name
        cs['n'] = n
        out.append((name, cs, n))
    return out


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

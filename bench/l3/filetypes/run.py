"""LMAP-CD runner: generated cases (boundaries + random) judged by Node on the Lair source at cabeafa5
(src/shared/file-types.ts, the whole file) with the spec judge for the known differences (README KD-1, KD-2); hand Rust
and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; perf cells against hand
(file_kind M = 100 names, L = 100,000 names; matches_file_name M = 100 names, L = 10,000 names, the query taken in turn
from an empty, an ASCII, a Korean and a missing one). Every entry takes `str` and returns `String` / bool, so every case
runs on both back ends.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess, unicodedata
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'cabeafa5'
FILE_TYPES = 'src/shared/file-types.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help=f'a folder holding {FILE_TYPES} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/filetypes.rs'

# The whole file at LAIR_COMMIT: 30 lines and a final newline, asserted by line count, the sha256 prefix of each line
# and of the whole text, so a different file cannot pass.
SOURCE_LINES = 31
SOURCE_HASH = 'f17441b0e2fc9135'
FIRST_LINE = "const KIND_BY_EXT: Record<string, string> = {"


def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    s = source_text(FILE_TYPES)
    lines = s.split('\n')
    assert len(lines) == SOURCE_LINES, len(lines)
    assert lines[1] == FIRST_LINE, lines[1][:60]
    assert hashlib.sha256(s.encode()).hexdigest()[:16] == SOURCE_HASH
    print(f'source: {len(lines) - 1} lines of {FILE_TYPES} match {LAIR_COMMIT} (count, line 2, hash)')
    (dst / 'lair.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


EXTS = ['png', 'jpg', 'jpeg', 'gif', 'webp', 'svg', 'bmp', 'ico', 'heic', 'avif', 'tiff', 'tif', 'jfif', 'mp4', 'mov',
        'webm', 'mkv', 'avi', 'm4v', 'ogv', 'mp3', 'wav', 'm4a', 'ogg', 'flac', 'aac', 'opus', 'oga', 'weba', 'md', 'txt',
        'pdf', 'docx', 'doc', 'csv', 'xlsx', 'xls', 'rtf', 'odt', 'ppt', 'pptx', 'js', 'ts', 'jsx', 'tsx', 'py', 'go',
        'rs', 'rb', 'java', 'c', 'cpp', 'h', 'hpp', 'sh', 'zsh', 'bash', 'json', 'yaml', 'yml', 'toml', 'html', 'css',
        'scss', 'sql', 'xml', 'php', 'swift', 'kt', 'dart', 'lua']
assert len(EXTS) == 71
# near misses (one byte off, a prefix, a suffix), other exts, prototype keys (KD-1), non-ASCII (KD-2: Kelvin sign
# U+212A lowers to `k` in the TS only, so `m\u212av` and `\u212at` are a video / code ext there)
OTHER_EXTS = ['', 'pn', 'pngg', 'jpe', 'mp', 'mp44', 'zip', 'tar', 'gz', 'exe', 'bak', 'markdown', 'htm', 'mjs', 'cc',
              'ps1', 'key', 'hwp', 'jsonl', 'docm', 'k', 'image', 'other', ' png', 'png ', 'p ng', 'pdf/', '\\pdf',
              'constructor', 'CONSTRUCTOR', 'Constructor', '__proto__', '__PROTO__', 'toString', 'tostring', 'valueOf',
              'hasOwnProperty', 'm\u212av', '\u212at', '\u212aT', 'PNG\u0130', '\u00c9', '파일', 'ＰＮＧ', 'png😀', '\u0130']
STEMS = ['', 'a', 'report', 'IMG_2041', '결과', '회의록 최종', 'archive.tar', '.hidden', 'x..y', 'ÄBC', 'Straße',
         'İstanbul', 'ΣΊΣΥΦΟΣ', 'K\u212aelvin', '😀', 'dir/file', 'C:\\Users\\a', 'a b', 'MiXeD']
QUERY_WORDS = ['', 'a', 'A', 'rep', 'REPORT', 'Report.PDF', '.pdf', '.', '..', ' ', '결과', '회의', 'ä', 'Ä', 'ß', 'ss',
               'i̇', 'İ', 'σ', 'Σ', 'k', '\u212a', 'img_', 'IMG_2041.JPG', '😀', 'x..y', 'zz-miss', 'tar.gz']


def nfc(s):
    return unicodedata.normalize('NFC', s)


def name_of(r):
    stem = r.choice(STEMS)
    form = r.randint(0, 9)
    ext = r.choice(EXTS) if r.random() < 0.7 else r.choice(OTHER_EXTS)
    if r.random() < 0.3:
        ext = ''.join(ch.upper() if r.random() < 0.5 else ch for ch in ext)
    if form == 0:
        return nfc(stem)
    if form == 1:
        return nfc(stem + '.')
    if form == 2:
        return nfc(stem + '.' + r.choice(EXTS) + '.' + ext)
    if form == 3:
        return nfc(ext)
    return nfc(stem + '.' + ext)


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    fixed = ['', '.', '..', 'a.', '.a', 'png', 'PNG', '.png', 'a.png', 'a.PNG', 'a.PnG', 'a.b.png', 'a.png.', 'a.png.zip',
             'a.tar.gz', 'a.JPEG', 'a.Md', 'a.C', 'a.H', 'a.c++', 'a.constructor', 'constructor', 'CONSTRUCTOR',
             '__proto__', 'x.__proto__', 'x.toString', 'x.hasOwnProperty', 'x.m\u212av', 'x.\u212at', '\u212at',
             'x.ÄBC', 'ÄBC', 'İ', 'x.İ', 'Straße.PDF', '결과.PNG', '결과', '회의록.최종.Docx', '😀.JS', 'a/b.c/d',
             'C:\\Users\\a.TXT', 'a b.pdf ', ' a.pdf', 'a. pdf']
    for e in EXTS:
        fixed += ['x.' + e, 'x.' + e.upper(), 'x.' + e[0].upper() + e[1:], e, 'x.y.' + e, e + '.']
    for e in OTHER_EXTS:
        fixed += ['x.' + e, e]
    for f in fixed:
        f = nfc(f)
        cases += [f'E {hx(f)}', f'K {hx(f)}', f'Q {hx(f)}']
    names = [nfc(n) for n in ['', 'a', 'Report.PDF', '결과 정리.png', 'ÄBC.txt', 'Straße.md', 'İstanbul.jpg', 'ΣΊΣΥΦΟΣ.doc',
                              'K\u212aelvin.kt', '😀 face.png', 'archive.tar.gz', 'x..y', 'IMG_2041.JPG']]
    for n in names:
        for q in QUERY_WORDS:
            cases.append(f'M {hx(n)} {hx(nfc(q))}')
    for i in range(args.random):
        k = i % 4
        if k == 3:
            n = name_of(r)
            if r.random() < 0.5 and n:
                a = r.randint(0, len(n))
                q = n[a:a + r.randint(0, 6)]
                if r.random() < 0.5:
                    q = ''.join(ch.upper() if r.random() < 0.5 else ch.lower() for ch in q)
            else:
                q = r.choice(QUERY_WORDS)
            cases.append(f'M {hx(n)} {hx(nfc(q))}')
        else:
            cases.append(f'{"EKQ"[k]} {hx(name_of(r))}')
    return cases


GLUE_LLVM = 'impl Text for sol::pruv_owned::PruvText { fn text(&self) -> &[u8] { self.as_slice() } }'
GLUE_RUST = ''


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'filetypes', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', GLUE_LLVM if sol['ll'] else GLUE_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps({'cases': cases}))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    raw = p.stdout.split('\n')[:-1]
    assert len(raw) == len(cases), (len(raw), len(cases))
    expect, kd = [], {}
    for cs, line in zip(cases, raw):
        v, _, tag = line.partition('\t')
        if tag:
            kd[f'{tag}:{cs[0]}'] = kd.get(f'{tag}:{cs[0]}', 0) + 1
        expect.append(v)
    print('known differences (spec judge value compared):', dict(sorted(kd.items())))
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    try:
        p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired:
        return None, 'timeout 300 s'
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    per, ones = {}, {}
    for cs, e in zip(cases, expect):
        per[cs[0]] = per.get(cs[0], 0) + 1
        if cs[0] in 'KM':
            ones[f'{cs[0]}={e}'] = ones.get(f'{cs[0]}={e}', 0) + 1
    print('judge results:', dict(sorted(ones.items())))
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, cs, _, _ in diffs:
            by[f'{lane}:{cs[0]}'] = by.get(f'{lane}:{cs[0]}', 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('upper_lo', '  return b >= 65 && b <= 90;\n}', '  return b >= 66 && b <= 90;\n}'),
    ('upper_hi', '  return b >= 65 && b <= 90;\n}', '  return b >= 65 && b <= 89;\n}'),
    ('lower_off', '      res = string_push_char(move res, t[k] + 32);', '      res = string_push_char(move res, t[k] + 31);'),
    ('lower_tail', '  return string_push_str(move res, subview(t, a, hi));', '  return move res;'),
    ('ext_first_dot', '  let mut k: i64 = len(name);\n  while k > 0 && name[k - 1] != 46',
     '  let mut k: i64 = len(name);\n  while k > 1 && name[k - 1] != 46'),
    ('ext_dot_kept', '  return push_lower(string_with_capacity(len(name) - lo), name, lo, len(name));',
     '  return push_lower(string_with_capacity(len(name) - lo + 1), name, lo - 1, len(name));'),
    ('is_no_fold', '    if is_upper(c) {\n      c = c + 32;', '    if is_upper(c) && k > 0 {\n      c = c + 32;'),
    ('is_prefix', '  if len(name) - lo != len(entry) {\n    return false;', '  if len(name) - lo < len(entry) {\n    return false;'),
    ('listed_skip_last', '  while i < len(table)\n', '  while i + 1 < len(table)\n'),
    ('image_entry', '"heic", "avif"', '"heif", "avif"'),
    ('video_entry', '"mkv", "avi"', '"mkv", "av1"'),
    ('audio_entry', '"opus", "oga", "weba"]', '"opus", "oga", "webm"]'),
    ('doc_entry', '"rtf", "odt", "ppt", "pptx"]', '"rtf", "odt", "ppt", "ppt"]'),
    ('code_entry', '"kt", "dart", "lua"', '"kt", "dart", "luA"'),
    ('kind_order', '    return string_from("video");', '    return string_from("audio");'),
    ('kind_other', '  return string_from("other");', '  return string_from("Other");'),
    ('match_empty', '  if len(query) == 0 {\n    return true;', '  if len(query) == 0 {\n    return false;'),
    ('match_raw_query', '  let q: String = normalize_query(query);', '  let q: String = string_from(query);'),
    ('contains_last', '  while at + len(part) <= len(text)\n', '  while at + len(part) < len(text)\n'),
    ('contains_first', '  let mut at: i64 = 0;\n  while at + len(part)', '  let mut at: i64 = 1;\n  while at + len(part)'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    a, b = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    for name, old, new in MUTANTS[a:b]:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<9} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)

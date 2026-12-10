"""LMAP-CP runner: generated cases (boundaries + random) judged by Node on the Lair source at f5eacd9d
(src/documents/versions.ts lines 1, 6-13, 16, 18-22, 24, 30-31 and 33), hand Rust and Pruv compared on rs/rust and
rs/llvm; the hashed text of extractVersionOf is also hashed here (hashlib, the host side) and compared with the Lair
digest; mutants of root.pruv; a structure check; perf cells against hand (extract_version_ok and extract_version_input,
M = 100 texts x1000, L = 100,000 texts). Every entry takes i64 / `str` and returns i64 / bool / `String`, so every case
runs on both back ends.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'f5eacd9d'
SOURCE = 'src/documents/versions.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SOURCE} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/extractver.rs'

# The judged lines at LAIR_COMMIT: (first line, last line, sha256 prefix of the lines joined by '\n' plus a final '\n',
# the first line's text). Each range is asserted by number, text and hash, so a different file cannot pass.
SOURCE_LINES = 34
RANGES = [
    (1, 1, 'e99a245dd6a438bc', "import { createHash } from 'node:crypto';"),
    (6, 13, '24cd305bb107edeb', 'export const PARTS = {'),
    (16, 16, '3777e456bd603c6e', 'export const EXTRACTOR_REVISION = 2;'),
    (18, 22, 'fcb79f585dd0b322', 'export const EXTRACTOR_VERSION = ['),
    (24, 24, 'd7e77fe34e8bcb3e', "export const sha256 = (data: Uint8Array | string): string => createHash('sha256').update(data).digest('hex');"),
    (30, 31, '0738407f5bbd30e8', "export const extractVersionOf = (sourceVersion: string, kind: string, variant = ''): string =>"),
    (33, 33, '8c53aaa5e168d5d8', 'export const VERSION_PATTERN = /^[0-9a-f]{64}$/;'),
]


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
    lines = source_text(SOURCE).split('\n')
    assert len(lines) == SOURCE_LINES, len(lines)
    parts, count = {}, 0
    for a, b, h, first in RANGES:
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (a, b)
        parts[a] = w
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {SOURCE} match {LAIR_COMMIT} (number, first line, hash)')
    # lines 18-22 and 30-31 go inside build(DOC_LIMITS, sha256) with the leading `export ` of their first line
    # removed: DOC_LIMITS is a case param (line 2, the types.ts import, is not copied) and sha256 is the identity
    # (the hashed text) or line 24 (the digest)
    inner = [parts[18][len('export '):], parts[30][len('export '):]]
    (dst / 'lair.ts').write_text('\n\n'.join([
        parts[1], parts[6], parts[16],
        'export function build(DOC_LIMITS, sha256) {\n' + '\n'.join(inner)
        + '\nreturn { EXTRACTOR_VERSION, extractVersionOf };\n}',
        parts[24], parts[33]]) + '\n')
    return dst


# ---------------------------------------------------------------- cases
def fx(s):
    """a text: `~` absent, `-` '', else the hex of its UTF-8 bytes"""
    return '~' if s is None else s.encode('utf-8').hex() or '-'


SAFE = 2 ** 53 - 1
COUNTS = [0, 1, 9, 10, 99, 100, 1500, 15000, 2000, 123456789, 10 ** 15, SAFE - 1, SAFE]
HEX = '0123456789abcdef'
H64 = 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855'
SVS = [None, '', H64, H64.upper(), 'v1', '1700000000000-4096', 'a\nb', '\n', '"x"\\', '😀', '보고서', '\u2028', '\x00', ' ']
KINDS = ['', 'pdf', 'docx', 'xlsx', 'csv', 'txt', 'md', 'image', 'tsv', 'a\nb', '😀']
VARIANTS = [None, '', 'tab', 'comma', 'Sheet1.xlsx', '보고서 2026.xlsx', '\n', 'a;b', '\x1f', ' ']


def gen_cases():
    r = random.Random(args.seed)
    cases = ['C']
    for cc in COUNTS:
        for oc in COUNTS:
            cases.append(f'V {cc} {oc}')
    for sv in SVS[1:]:
        for k in KINDS:
            for v in VARIANTS:
                cc, oc = (1500, 100) if r.random() < 0.7 else (r.choice(COUNTS), r.choice(COUNTS))
                cases.append(f'E {fx(sv)} {fx(k)} {fx(v)} {cc} {oc}')
    # K: 63 / 64 / 65 chars, upper-case, every non-hex ASCII byte at a random place, non-ASCII, a trailing newline
    rh = lambda n: ''.join(r.choice(HEX) for _ in range(n))
    ks = ['', H64, H64.upper(), H64 + '\n', '\n' + H64, H64[:-1], H64 + '0', H64[:63] + 'é', 'g' * 64, '0' * 64, 'f' * 64,
          'a' * 64, '9' * 64, 'F' + H64[1:], H64[:32] + ' ' + H64[33:], '0x' + H64[2:]]
    for n in (0, 1, 32, 62, 63, 64, 65, 66, 128):
        ks.append(rh(n))
    for b in range(128):
        t = list(rh(64))
        t[r.randrange(64)] = chr(b)
        ks.append(''.join(t))
    pieces = list(HEX) + ['A', 'F', 'G', 'g', 'z', ' ', '\n', 'é', '😀', 'ﬀ']
    for _ in range(args.random):
        n = r.choice([63, 64, 64, 64, 65, r.randint(0, 70)])
        t = ''.join(r.choice(HEX) for _ in range(n))
        if r.random() < 0.4 and n:
            i = r.randrange(n)
            t = t[:i] + r.choice(pieces) + t[i + 1:]
        ks.append(t)
    for t in ks:
        cases.append(f'K {fx(t)}')
    for _ in range(args.random // 3):
        rt = lambda: ''.join(r.choice(pieces + ['\n', ';', 'é']) for _ in range(r.randint(0, 6)))
        sv = rt() if r.random() < 0.5 else rh(64)
        v = None if r.random() < 0.2 else rt()
        cases.append(f'E {fx(sv)} {fx(rt())} {fx(v)} {r.randint(0, SAFE)} {r.randint(0, 10 ** r.randint(0, 15))}')
    return cases


OUT_LLVM = 'impl Bytes for sol::pruv_owned::PruvText { fn bytes(&self) -> &[u8] { self.as_slice() } }'
OUT_RUST = ''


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
        extra, err = g.build_llvm_objects(sol['ll'], 'extractver', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUT_LLVM if sol['ll'] else OUT_RUST))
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
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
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
        if cs[0] == 'E':  # the host hashes the text (node:crypto sha256 in Lair, hashlib here)
            h, s = (f'{x} {hashlib.sha256(bytes.fromhex(x)).hexdigest()}' for x in (h, s))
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
        key = f'{cs[0]}={e}' if cs[0] == 'K' else f'{cs[0]}=len {len(e)}' if cs[0] == 'V' else cs[0]
        ones[key] = ones.get(key, 0) + 1
    print('judge results:', dict(sorted(ones.items(), key=lambda kv: -kv[1])[:12]))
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
    ('pdfjs', 'return string_from("6.3.289");', 'return string_from("6.3.28");'),
    ('lang', 'return string_from("kor+eng 4.0.0_best_int");', 'return string_from("kor+eng 4.0.0_best");'),
    ('revision', '  return EXTRACTOR_REVISION;', '  return 3;'),
    ('rev_text', 's = string_push_str(move s, "rev");', 's = string_push_str(move s, "re");'),
    ('ver_order', 's = string_push_str(move s, ";mammoth");\n  s = string_push_str(move s, "1.13.0");',
     's = string_push_str(move s, ";mammoth");\n  s = string_push_str(move s, "9.3.10");'),
    ('chunk_ocr', 's = string_push_int(move s, chunk_chars);', 's = string_push_int(move s, ocr_pages);'),
    ('scan_sep', 's = string_push_str(move s, ";scan");', 's = string_push_str(move s, "scan");'),
    ('drop_sv', '  s = string_push_str(move s, source_version);\n', ''),
    ('kind_variant', '  s = string_push_str(move s, kind);', '  s = string_push_str(move s, variant);'),
    ('nl_sep', '  s = string_push_str(move s, variant);\n  s = string_push_str(move s, "\\n");',
     '  s = string_push_str(move s, variant);\n  s = string_push_str(move s, ";");'),
    ('ok_len', '  if len(s) != 64 {', '  if len(s) < 64 {'),
    ('ok_upper', '(c >= 97 && c <= 102)) {', '(c >= 65 && c <= 102)) {'),
    ('ok_g', '(c >= 97 && c <= 102)) {', '(c >= 97 && c <= 103)) {'),
    ('ok_digit', 'if !((c >= 48 && c <= 57)', 'if !((c >= 48 && c <= 56)'),
    ('ok_all', '      return false;\n    }\n    i = i + 1;', '      return true;\n    }\n    i = i + 1;'),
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

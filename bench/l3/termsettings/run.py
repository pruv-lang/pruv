"""LMAP-CE runner: generated cases (boundaries + random) judged by Node on the Lair source at cabeafa5
(src/logic/terminal-settings.ts, the whole file), hand Rust and Pruv compared on rs/rust; mutants of
root.pruv; a structure check; perf cells against hand (read_terminal_settings, M = 100 saved records x1000, L = 100,000
saved records; looks / themes of 8 names). readTerminalSettings takes `saved` as a host HashMap<String, Field>
(R-6f-17), which rs/llvm refuses (LG16-L1), so cases and perf run on rs/rust only.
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
LAIR_COMMIT = 'cabeafa5'
FILE = 'src/logic/terminal-settings.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
# `saved` is a host HashMap<String, Field> (R-6f-17), which rs/llvm refuses (LG16-L1): rs/rust only
PAIRS = [(cc, b) for cc, b in c.PAIRS if b == 'rust']

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help=f'a folder holding {FILE} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/termsettings.rs'

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 prefix of the lines joined by '\n' plus a final
# '\n', the first line's text). The range is asserted by number, text and hash, so a different file cannot pass.
RANGES = [
    (FILE, 1, 31, '12e4aca73aceab2d', '// 저장된 터미널 설정을 읽는 규칙 한 곳. 화면(renderer/terminal)과 데스크톱 원격 화면 설정(desktop/remote-pc)이 같은 규칙으로 읽도록 모았다.'),
]
EXPORT = 'export { LEGACY_STYLE };\n'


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
    parts, count = [], 0
    for f, a, b, h, first in RANGES:
        lines = source_text(f).split('\n')
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (f, a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (f, a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} range ({FILE}) match {LAIR_COMMIT} (number, first line, hash)')
    (dst / 'lair.ts').write_text('\n'.join(parts) + '\n' + EXPORT)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def st(s):
    return 's' + s.encode('utf-8').hex()


def lst(names):
    return ','.join('x' + n.encode('utf-8').hex() for n in names) if names else '-'


N_OTHERS = 20  # judge.mjs OTHERS
STRS = ['', 'lair', 'Lair', 'lair ', ' lair', 'editor', 'card', 'minimal', 'campbell', 'paper', 'd2coding', 'wt', 'auto',
        'dark', 'mono', 'toString', '__proto__', 'constructor', 'hasOwnProperty', 'valueOf', '0', 'length', '결과', '😀',
        'x' * 100, 'paper\0', 'pape', 'papers', 'zsh', 'pwsh', 'C:\\Windows\\cmd.exe', 'é']
STYLES = ['lair', 'editor', 'card', 'minimal', 'campbell', 'paper', 'd2coding', 'Paper', 'paper ', 'campbel',
          'campbells', 'wt', '', 'toString', '__proto__', 'constructor', 'hasOwnProperty', 'valueOf', '0', 'd2Coding']
LOOKS = ['lair', 'editor', 'card', 'minimal', 'wt', 'd2coding', 'mono', 'retro']
THEMES = ['auto', 'paper', 'dark', 'light', 'solarized', 'nord', 'mono', 'contrast']
LISTS = [[], LOOKS, THEMES, LOOKS + THEMES, [''], ['', 'lair'], ['Lair', 'AUTO'], ['결과', '😀', 'é'], ['x' * 100],
         ['toString', '__proto__'], ['paper', 'paper'], ['card'], ['wt', 'd2coding'], ['auto']]
FONTS = [str(v) for v in (-1, 0, 1, 9, 10, 11, 13, 23, 24, 25, 100, -10, -24, 2 ** 31, 2 ** 53, 2 ** 53 + 1, 2 ** 63 - 1,
                          -2 ** 63)] + ['-0']


def tokens(r, kind_bias=None):
    """a random field token of any kind"""
    k = r.randrange(6)
    if k == 0:
        return r.choice(['u', 'U'])
    if k in (1, 2):
        return st(r.choice(STRS + STYLES))
    if k == 3:
        return 'i' + r.choice(FONTS)
    if k == 4:
        return r.choice(['b0', 'b1'])
    return f'o{r.randrange(N_OTHERS)}'


def any_tokens(strs):
    return ['u', 'U', 'b0', 'b1', 'i13', 'i0', 'o0', 'o1', 'o2', 'o3', 'o4', 'o9', 'o14', 'o15'] + [st(s) for s in strs]


def gen_cases():
    r = random.Random(args.seed)
    cases = ['C']
    cases += ['F i' + f for f in FONTS] + ['F u', 'F U', 'F b0', 'F b1', 'F s', 'F ' + st('13'), 'F ' + st('24')]
    cases += [f'F o{i}' for i in range(N_OTHERS)]
    base = ['u', 'u', 'u', 'u', 'u', 'u']
    # every field alone over every token kind, with the usual lists and with no lists
    for f in range(6):
        for t in any_tokens(STRS if f != 5 else STYLES) + (['i' + v for v in FONTS] if f == 1 else []):
            for lo, th in ((LOOKS, THEMES), ([], []), (LOOKS + THEMES, LOOKS + THEMES)):
                w = list(base)
                w[f] = t
                cases.append('R ' + ' '.join(w) + f' {lst(lo)} {lst(th)}')
    # legacy fallback: look undefined (absent or set) / string / other, style over every key and near miss, theme
    # listed / unlisted / non-string
    for look in ['u', 'U', st('lair'), st('neon'), st(''), 'o0', 'b1', 'i5']:
        for style in [st(s) for s in STYLES] + ['u', 'U', 'o0', 'o15', 'b0', 'i1']:
            for theme in ['u', st('dark'), st('neon'), 'o0']:
                cases.append(f'R u u u {look} {theme} {style} {lst(LOOKS)} {lst(THEMES)}')
    # look / theme membership over the lists
    for lo in LISTS:
        for s in STRS[:16] + ['retro', 'solarized', 'contrast', 'AUTO', '']:
            cases.append(f'R u u u {st(s)} {st(s)} u {lst(lo)} {lst(lo)}')
            cases.append(f'R u u u {st(s)} {st(s)} {st("paper")} {lst(lo)} {lst(lo)}')
    # random records
    for _ in range(args.random):
        w = [tokens(r) for _ in range(6)]
        if r.random() < 0.3:
            w[5] = st(r.choice(STYLES))
        if r.random() < 0.3:
            w[3] = r.choice(['u', 'U'])
        lo = r.choice(LISTS) if r.random() < 0.5 else r.sample(LOOKS + THEMES + STRS, r.randint(0, 8))
        th = r.choice(LISTS) if r.random() < 0.5 else r.sample(LOOKS + THEMES + STRS, r.randint(0, 8))
        cases.append('R ' + ' '.join(w) + f' {lst(lo)} {lst(th)}')
    return cases


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = 'impl Bytes for sol::pruv_owned::PruvText { fn bytes(&self) -> &[u8] { self.as_slice() } }'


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
        extra, err = g.build_llvm_objects(sol['ll'], 'termsettings', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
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
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want[:200], res[lane][:200]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        per[cs[0]] = per.get(cs[0], 0) + 1
    for _, backend in PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs = res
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
    ('key', 'string_from("lair-next.terminal.v1")', 'string_from("lair-next.terminal.v2")'),
    ('font_min', '  return 10;', '  return 9;'),
    ('font_max', '  return 24;', '  return 25;'),
    ('font_kind', 'return kind == INTEGER && value', 'return kind != BOOLEAN && value'),
    ('font_default', '        return f.num;\n      }\n      return 13;', '        return f.num;\n      }\n      return 20;'),
    ('font_absent', '    None => { return 13; }', '    None => { return 10; }'),
    ('composer_default', '  return true;\n}\n\n// TERMINAL_SETTINGS_DEFAULTS.look', '  return false;\n}\n\n// TERMINAL_SETTINGS_DEFAULTS.look'),
    ('composer_kind', 'if f.kind == BOOLEAN {', 'if f.kind != UNDEFINED {'),
    ('shell_kind', 'if f.kind == STRING {\n        return string_from(string_to_str(f.text));\n      }\n      return string_new();',
     'if f.kind != BOOLEAN {\n        return string_from(string_to_str(f.text));\n      }\n      return string_new();'),
    ('shell_key', 'map_get::<String, Field>(saved, "shellId")', 'map_get::<String, Field>(saved, "shellid")'),
    ('legacy_paper', 'string_eq(style, "paper")', 'string_eq(style, "Paper")'),
    ('legacy_d2', 'string_eq(style, "d2coding")', 'string_eq(style, "d2codin")'),
    ('legacy_wt', 'return string_from("wt");', 'return string_from("campbell");'),
    ('legacy_theme', 'return string_from("paper");', 'return string_from("auto");'),
    ('legacy_look_set', 'if look_kind == UNDEFINED && style_kind == STRING {', 'if look_kind != STRING && style_kind == STRING {'),
    ('includes_last', '  while i < len(names)\n', '  while i + 1 < len(names)\n'),
    ('look_no_kind', 'if f.kind == STRING && includes(looks, string_to_str(f.text)) {', 'if includes(looks, string_to_str(f.text)) {'),
    ('legacy_look_absent', 'let mut look_kind: i64 = UNDEFINED;', 'let mut look_kind: i64 = STRING;'),
    ('theme_key', 'map_get::<String, Field>(saved, "theme")', 'map_get::<String, Field>(saved, "look")'),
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
    for _, backend in PAIRS:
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
                print(f"  {lane[:-5]:<6} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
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

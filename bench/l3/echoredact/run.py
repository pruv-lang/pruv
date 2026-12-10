"""LMAP-CM runner: generated cases (boundaries + random) judged by Node on the Lair source at f5eacd9d
(src/backend/schedule-precheck.ts lines 8 and 15-22, src/backend/automation/local-command.ts line 27), hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; perf smoke cells against hand
(redact_command_echo with a short, a long, an absent and an empty command; M = 100 lines, L = 10,000 lines). Every
entry takes `str` and returns i64 / bool / `String`, so every case runs on both back ends.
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
PRECHECK, LOCAL = 'src/backend/schedule-precheck.ts', 'src/backend/automation/local-command.ts'
SOURCES = [PRECHECK, LOCAL]
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help='a folder holding the SOURCES at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/echoredact.rs'

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 prefix of the lines joined by '\n' plus a final
# '\n', the first line's text). Each range is asserted by number, text and hash, so a different file cannot pass.
SOURCE_LINES = {PRECHECK: 27, LOCAL: 172}
RANGES = [
    (LOCAL, 27, 27, 'a9ed2b8b352a7e7c', 'export const SHELL_DIAGNOSTIC = /^\\s*(?:-?(?:\\/[^\\s:]*\\/)?(?:ba|z|da|k|mk|fi|tc|c)?sh|\\(eval\\))(?:\\[\\d+\\])?:/;'),
    (PRECHECK, 8, 8, '0e268a4e9115d2cf', 'export const PRECHECK_TIMEOUT_MS = 60_000;'),
    (PRECHECK, 15, 22, 'eb5c4e30eadee7ea', 'export function redactCommandEcho(text: string, command: string): string {'),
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
    texts = {f: source_text(f).split('\n') for f in SOURCES}
    for f, n in SOURCE_LINES.items():
        assert len(texts[f]) == n, (f, len(texts[f]))
    parts, count = [], 0
    for f, a, b, h, first in RANGES:
        lines = texts[f]
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (f, a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (f, a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {len(SOURCES)} files match {LAIR_COMMIT} (number, first line, hash)')
    # schedule-precheck.ts line 1 (the import) is not copied: line 27 of local-command.ts defines SHELL_DIAGNOSTIC here
    (dst / 'lair.ts').write_text('\n\n'.join(parts) + '\n')
    return dst


# ---------------------------------------------------------------- cases
def fx(s):
    """a text: `-` for '', else the hex of its UTF-8 bytes"""
    return s.encode('utf-8').hex() or '-'


# JS `\s` (and `trim()`): every member, as written in the Lair regex / String.prototype.trim
WS = ['\t', '\n', '\x0b', '\x0c', '\r', ' ', '\u00a0', '\u1680'] + [chr(x) for x in range(0x2000, 0x200b)] + \
     ['\u2028', '\u2029', '\u202f', '\u205f', '\u3000', '\ufeff']
# near misses: not `\s` in JS (U+0085, U+180E, U+200B-200D, U+2060, U+1FFF, U+3001, U+FFFE)
NOT_WS = ['\u0085', '\u180e', '\u200b', '\u200c', '\u200d', '\u2060', '\u1fff', '\u3001', '\ufffe', '\x1c']
SHELLS = ['sh', 'bash', 'zsh', 'dash', 'ksh', 'mksh', 'fish', 'tcsh', 'csh']
NOT_SHELLS = ['ash', 'xsh', 'bsh', 'ssh', 'shh', 's', 'h', 'bas', 'zs', 'mk', 'fi', 'tc', 'pdksh', 'Bash', 'SH', 'yash',
              'cash', 'kash', 'dsh', 'msh', 'fsh', 'tsh']
PATHS = ['', '/', '/bin/', '/usr/bin/', '//', '/a b/', '/a:b/', '/x/y/z/', '/😀/', '/ex\u00a0x/', '/bin/bash/']
TAILS = [':', ': x', '[1]:', '[1234]:', '[]:', '[1]', '[a]:', '[1] :', ' :', '', '[1]:x', '[12', '::', ':\u3000']


def diag_lines():
    v = []
    for sh in SHELLS + NOT_SHELLS:
        for t in TAILS:
            v.append(sh + t)
            v.append('-' + sh + t)
    for path in PATHS:
        for sh in ['bash', 'sh', 'zsh', 'ash', 'csh']:
            for t in [':', '[9]:', ' :', '']:
                v.append(path + sh + t)
                v.append('-' + path + sh + t)
    for t in TAILS:
        v += ['(eval)' + t, '(eval' + t, '(evil)' + t, '( eval)' + t, '-(eval)' + t]
    for w in WS + NOT_WS:
        v += [w + 'bash: x', w + w + 'zsh:1: y', w + '(eval):1: z', w + '-/bin/sh: q', 'bash' + w + ':', '/b' + w + '/sh:']
    v += ['', ':', 'sh', 'sh:', ' sh:', '--sh:', '-', '/', '/sh:', '/x/sh:', 'x/sh:', 'bash: eval: line 1: x',
          '/bin/bash: line 1: x', '/a/b:c/sh:', '/a/sh/x/bash:', '/a/sh:/bash:', 'shsh:', 'bashsh:', 'zshell:']
    return v


SHORTS = ['ls', 'a', '…', 'x y', 'ls -la ~/x', 'echo "hi"', '한글', '😀😀😀😀😀', 'aaaaaaaaaaa', 'é' * 11, '\u00a0x']
# 12 UTF-16 units and around it (an emoji is 2 units, 4 bytes; a Hangul syllable 1 unit, 3 bytes)
EDGES = ['a' * 11, 'a' * 12, 'a' * 13, '😀' * 5 + 'a', '😀' * 6, '😀' * 5 + 'ab', '😀' * 5, '가' * 11, '가' * 12,
         'é' * 12, 'x😀' * 4, 'x😀' * 4 + 'y', 'abcdefghij😀', 'abcdefghi😀']
LONGS = ['curl -fsS https://example.test/health | grep ok', 'echo "hello world" && exit 1',
         'for i in 1 2 3; do echo $i; done', '한국어 명령 줄입니다 길게 씁니다', 'printf "%s\\n" 😀😀😀😀😀😀😀']
MULTI = ['a\nb', 'ls\nls', 'echo one\necho two two two', '\n', 'x\n\ny']


def texts_for(nd, r):
    lines = [nd, '+ ' + nd, 'out: ' + nd + ' done', nd + nd, nd[:-1] if nd else '', 'plain output', 'bash: x: ' + nd,
             '(eval):1: ' + nd, '', 'zsh:1: ' + nd + '\n' + nd, nd.upper(), '한글 출력 😀', '…']
    v = [nd, '', '\n', nd + '\n', '\n' + nd, nd + '\n' + nd]
    for _ in range(6):
        v.append('\n'.join(r.choice(lines) for _ in range(r.randint(0, 6))))
    return v


def gen_cases():
    r = random.Random(args.seed)
    cases = ['T']
    for l in diag_lines():
        cases.append(f'D {fx(l)}')
    pads = ['', ' ', '\t', '\n', '\u3000', '\ufeff', ' \u00a0 ', '\u0085', '\u200b']
    for nd in SHORTS + EDGES + LONGS + MULTI:
        for pad in pads:
            cmd = pad + nd + pad[::-1]
            for t in texts_for(nd, r):
                cases.append(f'R {fx(t)} {fx(cmd)}')
    # empty / white-space-only commands, and absent needles
    for cmd in ['', ' ', '\t\n', '\u3000\ufeff', '\u200b', '\u0085']:
        for t in ['', 'x', 'bash: x\nok', 'ok\n\nok', '\u200b', '\u0085', 'sh:\n\nsh:', '\n\n']:
            cases.append(f'R {fx(t)} {fx(cmd)}')
    pieces = ['a', 'b', ' ', '\n', ':', '/', '-', 'sh', 'bash', 'zsh', '(eval)', '[1]', '…', '😀', '가', '\u00a0',
              '\u3000', '\t', 'é', 'ls', '[', ']', '1']
    rnd = lambda lo, hi: ''.join(r.choice(pieces) for _ in range(r.randint(lo, hi)))
    for _ in range(args.random):
        if r.random() < 0.3:
            cases.append(f'D {fx(rnd(0, 8))}')
            continue
        cmd = rnd(0, 7)
        t = rnd(0, 30)
        if cmd.strip() and r.random() < 0.6:
            k = r.randint(0, len(t))
            t = t[:k] + cmd.strip() + t[k:]
        cases.append(f'R {fx(t)} {fx(cmd)}')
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
        extra, err = g.build_llvm_objects(sol['ll'], 'echoredact', str(out))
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
        if cs[0] == 'R':
            t = cs.split(' ')[1]
            k = 'same' if e == t else 'shorter' if len(e) < len(t) else 'longer'
        else:
            k = e
        ones[f'{cs[0]}={k}'] = ones.get(f'{cs[0]}={k}', 0) + 1
    print('judge results:', dict(sorted(ones.items(), key=lambda kv: -kv[1])))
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
    ('timeout', '  return 60000;', '  return 6000;'),
    ('ws_nbsp', '  if c == 194 && k + 1 < n && b[k + 1] == 160 {', '  if c == 194 && k + 1 < n && b[k + 1] == 133 {'),
    ('ws_200a', '(c2 <= 138 || c2 == 168', '(c2 <= 139 || c2 == 168'),
    ('ws_feff', '  if c == 239 && c1 == 187 && c2 == 191 {', '  if c == 239 && c1 == 187 && c2 == 190 {'),
    ('ws_vt', '  if c == 32 || (c >= 9 && c <= 13) {\n    return 1;', '  if c == 32 || (c >= 9 && c <= 10) {\n    return 1;'),
    ('trim_end_char', '      p = q;\n      end = q;', '      end = p + 1;\n      p = q;'),
    ('trim_end_last', '      p = p + s;\n    } else {', '      p = p + s;\n      end = p;\n    } else {'),
    ('name_mk', '(c == 109 && d == 107)', '(c == 109 && d == 98)'),
    ('name_tc', '(c == 116 && d == 99)', '(c == 116 && d == 116)'),
    ('name_c', '} else if c == 122 || c == 107 || c == 99 {', '} else if c == 122 || c == 107 {'),
    ('tail_digits', '    return r > q + 1 && r + 1 < n', '    return r >= q + 1 && r + 1 < n'),
    ('tail_bracket', '  if q < n && b[q] == 91 {', '  if q < n && b[q] == 40 {'),
    ('eval', 'eq_range(line, p, "(eval)", 0, 6)', 'eq_range(line, p, "(evil)", 0, 6)'),
    ('dash_twice', '  if p < n && line[p] == 45 {\n    p = p + 1;\n  }', '  while p < n && line[p] == 45\n    invariant 0 <= p && p <= n\n    decreases n - p\n  {\n    p = p + 1;\n  }'),
    ('path_first', '        let e2: i64 = shell_name_end(line, q + 1);\n        if e2 >= 0 && colon_tail(line, e2) {\n          return true;\n        }',
     '        let e2: i64 = shell_name_end(line, q + 1);\n        if e2 >= 0 && colon_tail(line, e2) {\n          return true;\n        }\n        return false;'),
    ('path_space', '      if line[q] == 58 || space_len(line, q) > 0 {', '      if line[q] == 58 || line[q] == 32 {'),
    ('path_colon', '      if line[q] == 58 || space_len(line, q) > 0 {', '      if space_len(line, q) > 0 {'),
    ('lead_space', '  let mut p: i64 = skip_space(line, 0);', '  let mut p: i64 = 0;'),
    ('join_first', '      if !first {\n        out = string_push_char(move out, 10);\n      }\n      out = string_push_str(move out, subview(text, ls, le));',
     '      if !first && le > ls {\n        out = string_push_char(move out, 10);\n      }\n      out = string_push_str(move out, subview(text, ls, le));'),
    ('keep_last_line', '  while ls <= n\n    invariant 0 <= ls && ls <= n + 1\n    invariant ls <= n ==> is_char_boundary(text, ls)',
     '  while ls < n\n    invariant 0 <= ls && ls <= n + 1\n    invariant ls <= n ==> is_char_boundary(text, ls)'),
    ('units_astral', '    if c >= 240 {\n      u = u + 1;', '    if c >= 248 {\n      u = u + 1;'),
    ('units_lead', '    if c < 128 || c >= 192 {\n      u = u + 1;', '    if c < 128 || c >= 224 {\n      u = u + 1;'),
    ('limit_12', '  if utf16_units(nd) < 12 {', '  if utf16_units(nd) <= 12 {'),
    ('limit_bytes', '  if utf16_units(nd) < 12 {', '  if len(nd) < 12 {'),
    ('find_last', '  let last: i64 = hi - m;', '  let last: i64 = hi - m - 1;'),
    ('replace_overlap', '    run = i + m;\n    i = find_in(h, run, len(h), nd);', '    run = i + m;\n    i = find_in(h, i + 1, len(h), nd);\n    if i >= 0 && i < run {\n      i = -1;\n    }'),
    ('replace_once', '    run = i + m;\n    i = find_in(h, run, len(h), nd);', '    run = i + m;\n    i = -1;'),
    ('drop_line_find', '    if find_in(h, ls, le, nd) < 0 {', '    if find_in(h, ls, n, nd) < 0 {'),
    ('empty_cmd', '  if a == e {\n    return move kept;', '  if a + 1 >= e {\n    return move kept;'),
    ('no_trim_end', '  let e: i64 = trim_end(command, a);', '  let e: i64 = len(command);'),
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
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<7} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    # the hand's find_byte is the memchr wrapper the Pruv builtin find_byte stands for
    hd = [f for f in hd if f != 'find_byte']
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

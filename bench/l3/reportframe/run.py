"""LMAP-BJ runner: generated cases (boundaries + random) judged by Node on the Lair source at a82308fe, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; perf cells against hand (report_frame
M = 4 KB reply, L = 1 MB reply with the marker near the end, plus a 16,001-unit candidate; judge_run M = 1 run,
L = 10,000 runs). The entries take `str` / i64 / bool and return String / i64 / bool, so every case runs on both back
ends.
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
LAIR_COMMIT = 'a82308fe'
TYPES, CONTRACT = 'src/shared/delegation-types.ts', 'src/backend/delegation/contract.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help=f'a folder holding {TYPES} and {CONTRACT} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/reportframe.rs'

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 prefix of the lines joined by '\n' plus a final
# '\n', the first line's text). Each range is asserted by number, text and hash, so a different file cannot pass.
RANGES = [
    (TYPES, 402, 405, '9ac1eaeed78ccfa0', '/** 작업자 보고 블록 표지(D4). 최종 답 끝에 `<<<LAIR_REPORT v1 실행번호>>>` 줄 + JSON + 끝 표지를 둔다. */'),
    (TYPES, 407, 408, 'bcdd30ea904e9e6b', '/** 보고 읽기 한도(글자 수·개수). 넘으면 자르고 truncated 를 단다. block 은 직렬화한 보고 전체, raw 는 해석을 시도하는 원문 상한. */'),
    (CONTRACT, 13, 15, '4b2feb19d6fbb981', "const REPORT_OUTCOMES: readonly string[] = ['done', 'partial', 'blocked'];"),  # + MISSING_INVALID_CHARS
    (CONTRACT, 134, 148, 'dabc8cb76a395e8a', 'function clip(value: string, max: number): { text: string; cut: boolean } {'),  # clip, stripFence
    (CONTRACT, 150, 264, '26271ca9841e6b52', '/** 최종 답 끝의 보고 블록을 읽는다. 그 실행 번호의 마지막 표지만 본다(큰 글을 정규식으로 훑지 않는다). */'),  # parseReport, runEndOf, judgeRun
]
# spec.ts: the port's rules. KD-1: `trim()` is ASCII 9..13 and 32. KD-2: a clip that cuts a surrogate pair drops the
# lone high half (the port cuts on a char boundary).
ASCII_TRIM = ".replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '')"
SPEC_EDITS = [
    ('value.slice(0, max)', "value.slice(0, max).replace(/[\\uD800-\\uDBFF]$/, '')"),
]


def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def glue(judged):
    # reportFrame = parseReport's own lines from `const whole` to the raw-limit return (the frame before JSON.parse),
    # closed by a return of the parse fields
    lines = judged.split('\n')
    a = lines.index('  const whole = text.trim();')
    b = next(i for i in range(a, len(lines)) if 'REPORT_LIMITS.raw' in lines[i])
    return ('export function reportFrame(text: string, runId: string) {\n' + '\n'.join(lines[a:b + 1]) + '\n'
            "  return { reportState: 'parse', body: whole, json: stripFence(candidate), before, tail, kept: `${before}${tail}`.trim() };\n"
            '}\nexport { clip, stripFence, REPORT_OUTCOMES };\n')


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {f: source_text(f).split('\n') for f in (TYPES, CONTRACT)}
    parts, count = [], 0
    for f, a, b, h, first in RANGES:
        lines = texts[f]
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (f, a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (f, a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {TYPES} and {CONTRACT} match {LAIR_COMMIT} (number, first line, hash)')
    judged = '\n'.join(parts) + '\n'
    s = judged + glue(judged)
    (dst / 'lair.ts').write_text(s)
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    s = s.replace('.trim()', ASCII_TRIM)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def mk(rid):
    return f'<<<LAIR_REPORT v1 {rid}>>>'


END = '<<<END_LAIR_REPORT>>>'
UWS = [' ', '　', '﻿', ' ', '\u0085']


def gen_cases():
    r = random.Random(args.seed)
    cases = ['C']
    cases += [f'E {s}' for s in range(7)]
    for s in ['done', 'partial', 'blocked', 'Done', '', 'done ', 'partia', 'blockedx', 'dône', '완료', 'pending']:
        cases.append(f'O {hx(s)}')
    for end in range(7):
        for rs in range(4):
            for has in (0, 1):
                for ro in range(3):
                    for mc in (0, 1, 2, 5):
                        cases.append(f'J {end} {rs} {has} {ro} {mc}')
    # clip: ASCII / 2-, 3-byte chars / astral pairs at the limit (KD-2), the summary / missing / raw limits
    kv = ['', 'a', 'ab', 'abc', 'abcdef', 'é', 'éé', '한글', '😀', 'a😀', '😀a', '😀😀', 'ab😀', 'é😀한',
          'x' * 299, 'x' * 300, 'x' * 301, 'x' * 299 + '😀', 'x' * 298 + '😀', '한' * 600, '한' * 601, 'é' * 200 + '😀',
          'x' * 16000, 'x' * 16001, 'x' * 15999 + '😀', 'x' * 15998 + '😀']
    for v in kv:
        for m in sorted({0, 1, 2, 3, 4, 5, len(v.encode('utf-16-le')) // 2, len(v.encode('utf-16-le')) // 2 - 1, 200, 300, 600, 16000} - {-1}):
            cases.append(f'K {hx(v)} {m}')
    # stripFence
    sv = ['', '   ', '```', '````', '```json', '```json\n', '```\n{}\n```', '```json\n{"a":1}\n```', '  ```json\n {"a":1} \n```  ',
          '{"a":1}', '{"a":1}```', '```{"a":1}```', '``', '`', 'x```', '```\n```', '```\n\n```\n', '```\nab``\n```',
          '\t\n{"x":"```"}\n', '```json\r\n{"a":1}\r\n```', ' {"a":1} ', '　```json\n{}\n```',
          '```\n {} \n```', '```json\n{"a":"한글"}\n```', '😀```', '```😀\n😀```']
    for v in sv:
        cases.append(f'S {hx(v)}')
    # the frame
    rid = '1787058448-16231'
    js = '{"outcome":"done","summary":"s"}'
    fixed = [
        ('', rid), ('   \n', rid), ('plain answer', rid), ('  plain answer \n', rid),
        (mk(rid), rid), (mk(rid) + js, rid), ('a ' + mk(rid) + '\n' + js + '\n' + END + ' b', rid),
        ('a ' + mk(rid) + '\n```json\n' + js + '\n```\n' + END + '\n tail ', rid),
        (mk(rid) + js + END, rid), ('pre\n' + mk(rid) + '\n' + js, rid),
        (mk(rid) + ' first ' + END + ' mid ' + mk(rid) + ' second ' + END + ' end', rid),
        (END + ' x ' + mk(rid) + ' y', rid), (mk(rid) + END + END, rid), (mk('other') + js + END, rid),
        (mk(rid + '0') + js + END, rid), (mk(rid) + js, rid + '0'), (mk(rid)[:-1] + js, rid),
        ('<<<LAIR_REPORT v1 >>>' + js, ''), ('<<<LAIR_REPORT v1 >>>', ''), (' x <<<LAIR_REPORT v1 >>> ', ''),
        ('a' + mk('한글😀') + js + END + '😀', '한글😀'), (mk('é') + END, 'é'),
        (' ' + mk(rid) + js + END + ' ', rid), ('　answer　', rid), (' ', rid), ('﻿', rid),
        (' \t ' + mk(rid) + ' \n ' + END + ' \r ', rid), ('x' + mk(rid) + ' ' + END + ' y ', rid),
        ('<<<' + mk(rid), rid), (mk(rid) + '<<<END_LAIR_REPORT>>', rid), (mk(rid) + '<<<<END_LAIR_REPORT>>>>', rid),
    ]
    # the raw limit: candidates of 15999 / 16000 / 16001 units (ASCII, 3-byte chars, astral pairs), with and without END
    for cand in ['x' * 15999, 'x' * 16000, 'x' * 16001, 'x' * 15998 + '😀', 'x' * 15999 + '😀', '한' * 16000,
                 '한' * 16001, '😀' * 8000, '😀' * 8000 + 'a', 'é' * 16001]:
        fixed.append(('in ' + mk(rid) + cand + END + ' out', rid))
        fixed.append(('in ' + mk(rid) + cand, rid))
    for t, rr in fixed:
        cases.append(f'P {hx(t)} {hx(rr)}')
    # random: texts from pieces (markers of this and other runs, END, fences, JSON, white space incl. Unicode)
    ids = ['r1', 'r2', '', 'é']
    pieces = ['a', 'answer ', '\n', ' ', '\t', '```', '```json\n', js, '{', '}', 'é', '한', '😀', END, '<<<', '>>>',
              'LAIR_REPORT', ' v1 '] + UWS
    for i in range(args.random):
        rr = r.choice(ids)
        parts = []
        for _ in range(r.randint(0, 12)):
            x = r.random()
            parts.append(mk(rr) if x < 0.12 else mk(r.choice(ids)) if x < 0.18 else r.choice(pieces))
        t = ''.join(parts)
        k = i % 6
        if k < 4:
            cases.append(f'P {hx(t)} {hx(rr)}')
        elif k == 4:
            cases.append(f'S {hx(t)}')
        else:
            cases.append(f'K {hx(t)} {r.randint(0, 12)}')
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
        extra, err = g.build_llvm_objects(sol['ll'], 'reportframe', str(out))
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
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want, tag = e.split('\t')
        if tag != '-':
            kd.append(f'{tag}:{cs[0]}')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want[:200], res[lane][:200]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        per[cs[0]] = per.get(cs[0], 0) + 1
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, kinds = {}, {}
        for lane, cs, _, _ in diffs:
            by[f'{lane}:{cs[0]}'] = by.get(f'{lane}:{cs[0]}', 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('raw_limit', '  return 16000;', '  return 16001;'),
    ('units_astral', '      n = n + 2;', '      n = n + 1;'),
    ('clip_pair', '      if c >= 240 {\n        u = 2;', '      if c >= 250 {\n        u = 2;'),
    ('ws_vt', '  return b == 32 || (b >= 9 && b <= 13);\n}', '  return b == 32 || (b >= 9 && b <= 12);\n}'),
    ('fence_newline', '      lo = hi;\n    } else {', '      lo = lo + 3;\n    } else {'),
    ('fence_close', '  if hi - lo >= 3 && fence_at(raw, hi - 3) {', '  if hi - lo > 3 && fence_at(raw, hi - 3) {'),
    ('first_marker', '  while i > 0\n', '  while i > len(text) - len(needle)\n'),
    ('end_from_zero', '  let end_at: i64 = index_of(text, report_end(), after);', '  let end_at: i64 = index_of(text, report_end(), 0);'),
    ('tail_keeps_end', '    tail_lo = end_at + len(report_end());', '    tail_lo = end_at;'),
    ('kept_join', '  if lo_t == hi_t {\n', '  if lo_t == hi_t + 1 {\n'),
    ('end_running', '  if status == 1 {\n    return 0;', '  if status <= 1 {\n    return 0;'),
    ('judge_missing', '    if reported_outcome == 0 && missing_count > 0 {', '    if reported_outcome == 0 && missing_count > 1 {'),
    ('judge_empty_first', '  if report_state == 2 {\n    return 4;', '  if report_state == 3 {\n    return 4;'),
    ('version', '  return "v1";', '  return "v2";'),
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
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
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

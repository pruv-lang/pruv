"""LMAP-ACX runner: generated and fixed cases judged by Node on the Lair source at dc75b4738
(src/logic/narration.ts), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check
over fns and types; a perf smoke (time, allocations, peak heap, max RSS) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
SRC = 'src/logic/narration.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
sys.path.insert(0, str(HERE.parents[2] / 'tests'))
import llvm_lto

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='2000,20000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/narration.rs'

# The judged lines, by number and sha256 of the lines joined by '\n': `const MARK` to the end of stripMarkers. Lines 1..5
# (comments and imports) and narrationOn / the Activity and Turn folds after line 126 are not loaded.
RANGES = [(6, 126, '53aa4bafda6570f77ad3cc83492634793d9a80cb722db7b35bb785beedf94e89')]

# spec.ts: the port's rules (README KD-1): `trim()` and `\s` are ASCII 9..13 and 32. The edits are keyed by JS syntax
# only: every `<receiver>.trim()` becomes `T(<receiver>)`, every regex `\s` the ASCII class.
ASCII_WS = '[\\t\\n\\v\\f\\r ]'
SPEC_PRELUDE = "const T = (s: string) => s.replace(/^" + ASCII_WS + "+|" + ASCII_WS + "+$/g, '');\n"
TRIM = re.compile(r'\b([A-Za-z_]\w*(?:\[\d+\]|\.at\(-1\)!|\.(?!trim\()\w+)*)\.trim\(\)')


def source_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / SRC).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SRC}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """narration.ts: the judged lines as of LAIR_COMMIT (git show, or --lair-copy); spec.ts: with ASCII trim / \\s."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_text().split('\n')
    parts = []
    for first, last, want in RANGES:
        part = '\n'.join(lines[first - 1:last])
        assert hashlib.sha256(part.encode()).hexdigest() == want, (SRC, first, last)
        parts.append(part)
    s = '\n'.join(parts) + '\n'
    (dst / 'narration.ts').write_text(s)
    s, trims = TRIM.subn(r'T(\1)', s)
    classes = s.count('\\s')
    assert (trims, classes) == (7, 2), ('every Unicode trim / \\s has a spec edit', trims, classes)
    s = s.replace('\\s', ASCII_WS)
    assert '.trim()' not in s
    (dst / 'spec.ts').write_text(SPEC_PRELUDE + s)
    print(f'source: {sum(b - a + 1 for a, b, _ in RANGES)} lines match {LAIR_COMMIT} (number, sha256)')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


M = '› '
UWS = [' ', '　', '﻿', ' ', ' ', ' ']   # JS trim / \s, not ASCII (KD-1)
WORDS = ['파일을 읽었다', 'Checked it', 'done', '본문', 'x', 'a b', '설정', '…', '。', '›', '>', '|']
PUNCT = ['.', '!', '?', '。', '…', ',', ':', '']
LINES = [
    '', ' ', '  ', '\t', '\v', '\f', '\r', ' \t ', M, M.strip(), M + ' ', M + 'x', '›x', ' ' + M + 'x', '\t' + M + 'x',
    M + 'a. › b', 'a. › b', 'a! › b? › c', 'a。 › b', 'a… › b', 'a, › b', 'a. ›b', 'a.  › b', 'a . › b', '. › ',
    '. › . › ', M + '. › ', 'a.› b', M + M + 'x', '> ' + M + 'q', '>' + M, '- ' + M + 'l', '* x', '+ x', '-x',
    '1. ' + M + 'x', '12) x', '123456789. x', '1234567890. x', '1.x', '0) x', '.1 x', '123456789. › x', '1234567890. › x', '12) › x',
    '```', '````', '~~~', '``', '~~', ' ```', '   ```', '    ```', '```ts', '``` ', '```\r', '```x ', '```x ',
    '~~~ x', '`~`', '```` ', '~~~~', '```' + M + 'x', '\t```',
    '| a | b |', '|---|---|', '| :-: | --: |', '|---|', '---|---', '| a |', '|-|', '|--|', ' | a |', ' |---|', 'a | b',
    '| --- | -- |', '|:---:|', '| ::--- |', '|---|\r', '||', '|', '| › x |', M + '| x |',
    ' ', '　x', M + ' ', 'a. ›  ', '|  --- |', '``` ', '```x ',
]


def rand_line(r):
    k = r.random()
    if k < 0.45:
        return r.choice(LINES)
    if k < 0.6:
        return M + r.choice(WORDS) + r.choice(PUNCT)
    if k < 0.75:
        parts = [r.choice(WORDS) + r.choice(PUNCT) for _ in range(r.randint(1, 4))]
        return r.choice(['', M]) + ' › '.join(parts)
    if k < 0.82:
        return r.choice(UWS) * r.randint(1, 2) + r.choice(['', 'x', M])
    if k < 0.9:
        return ''.join(r.choice(['|', '-', ':', ' ', 'a', '\t']) for _ in range(r.randint(1, 8)))
    return r.choice([' ', '', '`', '~']) * r.randint(0, 2) + r.choice(['`', '~']) * r.randint(2, 5) + r.choice(['', ' ', 'x', ' x ', '\t'])


def gen_texts():
    r = random.Random(args.seed)
    texts = [''] + LINES[:]
    pins = [
        M + 'a\n\nbody', 'body\n\n' + M + 'a', 'body\n' + M + 'a\nmore', 'body\n\n\n\n' + M + 'a\n\n\nmore',
        'a\n\n\n\n\nb', '\n\n\na\n\n', ' \n\t\nbody\n \n', 'a\n' + M + 'p\n\n\nb\n\n\n\nc', M + 'p', M + 'p\n', M + 'p\n\n',
        M + 'p\n›', 'body\n›', '›\nbody', 'body\n› ', 'body\n›\n', '```\n' + M + 'x\n```\n' + M + 'y',
        '```\n' + M + 'x', '````\n```\n' + M + 'x\n````\n' + M + 'y', '~~~\n```\n' + M + 'x\n~~~', '```\n \n\n\n\n```',
        '```\n```x\n' + M + 'x\n```', '```\n```  \n' + M + 'x', '```\n```  \n' + M + 'x',
        '| a | b |\n|---|---|\n' + M + 'x | y', '| a | b |\n|---|---|\n' + M + 'x\n' + M + 'y',
        M + 'x | y\n|---|---|', 'a | b\n|---|', '  a | b\n|---|\n' + M + 'c',
        'a. › b\n\n\nc', M + 'a. › b. › c', 'x\n' + M + '\n\ny', '\n' + M + ' \n', M + ' \nx', 'x\n' + M + 'p\n　\ny',
        '```\n' + M + 'x\n```\r\n' + M + 'y', '> q\n' + M + 'p\n- l', '1. x\n' + M + 'y\n10. z',
    ]
    texts += pins
    for _ in range(args.random):
        texts.append('\n'.join(rand_line(r) for _ in range(r.randint(1, 10))))
    return texts


# boundaries the random generator rarely makes (LMAPWXWY-T1)
FIXED = [
    '', M, M.strip(),
    '```\n' + M + 'open', 'body\n```\n' + M + 'open\n\n',
    '```\n~~~\n' + M + 'x\n~~~\n```\n' + M + 'y',
    'a | b\n| --- | --- |\n' + M + 'x | y', 'a | b\n --- | --- \n' + M + 'x | y',
    'a. › b', 'a! › b', 'a? › b', 'a。 › b', 'a… › b',
    '1234567890. x\n' + M + 'p', M + 'p\n\n', 'body\n' + M + 'p\n',
]


def text_cases(t):
    return [{'p': 'S', 's': 0, 't': hx(t)}] + [{'p': 'P', 's': s, 't': hx(t)} for s in (0, 1)]


def gen_cases():
    generated = [cs for t in gen_texts() for cs in text_cases(t)]
    fixed = [cs for t in FIXED for cs in text_cases(t)]
    print(f'cases: {len(generated)} generated + {len(fixed)} fixed')
    return generated + fixed


def harness_line(cs):
    return f"{cs['p']} {cs['s']} {cs['t'] or '-'}"


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra, err = llvm_lto.host_objects(g.RUSTC, clang, sol['ll'], HERE.parents[2] / 'pruvc/runtime.c', str(out), 'gen')
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:                    # only KD-1 (ASCII trim / \s) makes the spec column differ (judge.mjs)
            kd.append(cs['p'])
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, kinds = {}, {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD-1 judged by spec: '
              f'{len(kd)} {kinds}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('fence_min3', '  if j - i < 3 {', '  if j - i < 1 {'),
    ('close_len', 'close.run >= open.run', 'close.run > open.run'),
    ('close_ch', 'close.ch == open.ch &&', 'close.ch >= 0 &&'),
    ('fence_cr', 'if t[k] == 13 || (t[k] == 226', 'if t[k] == 12 || (t[k] == 226'),
    ('list_9', 'd > a && d - a <= 9', 'd > a && d - a <= 10'),
    ('cell_3', '  if hi - lo < 3 {\n    return false;', '  if hi - lo < 2 {\n    return false;'),
    ('next_sep', '|| (!last && is_separator(', '|| (false && is_separator('),
    ('table_reset', '              in_table = false;\n            } else if', '              in_table = in_table;\n            } else if'),
    ('hidden_last', 'streaming && last && b - a == 3', 'streaming && b - a == 3'),
    ('inline_space', 't[k + p] == 32 && is_mark', 't[k + p] == 9 && is_mark'),
    ('from_5', 'from = k + p + 5;', 'from = k + p + 4;'),
    ('ellipsis', 't[i + 2] == 166', 't[i + 2] == 167'),
    ('run_2', '          if run <= 2 {', '          if run <= 3 {'),
    # not a mutant: `if gap {` alone is equivalent, since a gap line pushed before any text is a leading blank line,
    # which the trim after the loop removes either way (README).
    ('near_after', '|| (j < count && is_progress(vec_get::<Item>(items, j)))', '|| (false && j < count)'),
    ('ends_hidden', 'if !is_hidden(item) && !blank_item(text, item) {', 'if !blank_item(text, item) {'),
    ('progress_blank', 'span_ok(text, s, e) && !is_blank(text, s, e) && is_char_boundary', 'span_ok(text, s, e) && is_char_boundary'),
    ('sep_outer', '  if lo < hi && t[lo] == 124 {', '  if false && lo < hi && t[lo] == 124 {'),
    ('hidden_as_body', 'items = vec_push::<Item>(move items, Item::Hidden);', 'items = vec_push::<Item>(move items, Item::Body(a, b, false));'),
    ('fence_none', '  if j - i < 3 {', '  if j - i < 2 {'),
    ('ends_flag', 'if !is_hidden(item) && !blank_item(text, item) {\n      return is_progress(item);', 'if !is_hidden(item) {\n      return is_progress(item) || blank_item(text, item);'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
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
def memory(exe, n, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', str(n), lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (n, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'\nrs/{backend} perf (median ns over {args.rounds} alternating rounds; ratio = Pruv / hand; '
              f'allocs, peak heap B, max RSS KB are Pruv/hand; load {os.getloadavg()[0]:.1f})')
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            rows = {j['lane']: j for j in map(json.loads, p.stdout.splitlines())}
            for lane in [x[:-5] for x in rows if x.endswith('_pruv')]:
                j, h = rows[lane + '_pruv'], rows[lane + '_hand']
                mj, mh = memory(exe, n, lane + '_pruv'), memory(exe, n, lane + '_hand')
                print(f"  {lane:<7} n={n:<6} pruv {j['median_ns']:>11} hand {h['median_ns']:>11} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mj['allocs']}/{mh['allocs']} "
                      f"peak {mj['peak_heap']}/{mh['peak_heap']} rss {mj['rss_kb']}/{mh['rss_kb']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")



def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops, vector reservations and pushes."""
    hand = re.sub(r'(?m)^\s*//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        m = re.search(rf'^(?:pub )?fn {name}\b', src, re.M)
        return src[m.start():src.index('\n}\n', m.start())]

    diffs = 0
    hf, rf = fns(hand), fns(root)
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    for name in hf:
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\bwhile ', r'Vec::with_capacity\(', r'\.push\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\bwhile ', r'vec_reserve::', r'vec_push::|string_push_char\('))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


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

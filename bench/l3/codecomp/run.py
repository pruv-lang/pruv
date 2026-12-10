"""LMAP-FE runner: generated cases (boundaries + random) judged by Node on the exact Lair lines of
src/backend/code-completion.ts at efbc399e (plus PROVIDER_MODEL_NAME and validAccountId), hand Rust and Pruv compared
on rs/rust and rs/llvm; mutants of root.pruv; the fn structure against hand; smoke perf cells against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'efbc399e'
LAIR_FILES = ['src/backend/code-completion.ts', 'src/backend/provider-accounts.ts', 'src/backend/accounts.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)


# ---------------------------------------------------------------- cases
def lair_copy():
    if args.lair_copy:
        return Path(args.lair_copy).resolve()
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr)
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(p.stdout)
    return dst


def check_cuts(lair):
    """LMAP-O form: every piece the judge runs is a run of consecutive lines of one Lair file."""
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), '-', '--print-cuts'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    files = [(lair / f).read_text().split('\n') for f in LAIR_FILES]
    cuts = json.loads(p.stdout)
    for piece in cuts:
        lines = piece.split('\n')
        hit = any(src[i:i + len(lines)] == lines for src in files for i in range(len(src)))
        assert hit, f'judge piece is not a run of Lair lines: {lines[0]}'
    return len(cuts), sum(len(x.split('\n')) for x in cuts)


MARKERS = ['<|fim_prefix|>', '<|fim_suffix|>', '<|fim_middle|>', '<|fim_pad|>', '<|endoftext|>', '<|file_sep|>',
           '<|repo_name|>', '<PRE>', '<SUF>', '<MID>', '<EOT>', '<｜fim▁begin｜>', '<｜fim▁hole｜>', '<｜fim▁end｜>',
           '<｜end▁of▁sentence｜>', '<fim_prefix>', '<fim_suffix>', '<fim_middle>', '<fim_pad>', '<file_sep>']
NEAR = ['<|endoftext|', '|endoftext|>', '<PRE', '<pre>', '<｜fim▁hole', '<fim_pad', '<<EOT>', '<|<|fim_pad|>', '<fim_pa<fim_pad>']
# JS \s / trim set, and a few that are not in it.
SPACES = ['\t', '\x0b', '\x0c', ' ', '\xa0', ' ', ' ', ' ', ' ', ' ', ' ', ' ',
          '　', '﻿']
NOT_SPACES = ['​', '᠎', '\x85', '⁠', '¡', '‧', '‪', '⁞', '、', 'ᚁ']
WORDS = ['return x;', 'x', '}', ')', 'end', '가나', '😀', 'a<b', '<', '>', 'let y = 1;', 'é', '\x00']
ATOMS = MARKERS + NEAR + SPACES + NOT_SPACES + WORDS + ['\n', '\r', '\r\n', '\n\r', '\r\r', '\n\n\n']
URLS = ['http://localhost:11434', 'https://api.example.com/v1', 'http://[::1]:8080/x', 'https://user:pw@h.io:443/a?b#c',
        'http://例え.jp/', 'not a url', '', 'http://', 'file:///tmp/x', 'HTTP://EXAMPLE.COM:80/', 'http://a b', 'mailto:x@y',
        'https://xn--bcher-kva.example/', 'http://1.2.3.4:0', 'http://host:65536']
BASES = [None, '', 'http://localhost:11434', 'https://api.x.ai/v1', 'h', '가', 'http://h/v1/']
DIRECT = ['http://h', 'http://h/', 'http://h/v1', 'http://h/v1/', 'http://h/v12', 'http://h/V1', 'http://h/xv1', ' http://h/v1 ',
          'https://h/api/v1//', 'http://h/v', 'http://h/1', 'https://가.com/v1', 'http://h//v1']
MODELS = ['', 'a', 'A', '0', '_a', '.a', '-a', 'a b', 'qwen2.5-coder:7b', 'org/model[1]', 'a\\b', 'a~b', 'é', 'aé',
          'a' * 128, 'a' * 129, 'z' * 127 + '-', 'K', 'ſ', 'ı', 'a\n', 'a@b', 'a_.:/[]-Z9', '9' * 2]
ACCS = ['acc_0123456789abcdef', 'acc_0123456789ABCDEF', 'acc_0123456789abcde', '', 'acc_0123456789abcdeg', 7]
EXTRA = [None, [], 'x', 1, True, {}]


def rtext(r, lo, hi):
    return ''.join(r.choice(ATOMS) for _ in range(r.randint(lo, hi)))


def rsuffix(r):
    k = r.random()
    if k < 0.15:
        return ''
    if k < 0.3:
        return r.choice(['\n', '\r\n', ' ', '\n \n', ' ', '\r', '\t\r\n'])
    parts = []
    for _ in range(r.randint(1, 4)):
        lead = ''.join(r.choice(SPACES + [' ', '\t']) for _ in range(r.randint(0, 2)))
        body = r.choice(['', '', 'x', '}', 'return x;', '가나', 'a<b', '<EOT>', '  y  ', '​'])
        parts.append(lead + body + ''.join(r.choice([' ', '\t', '']) for _ in range(r.randint(0, 2))))
    return ''.join(p + r.choice(['\n', '\r\n', '\r']) for p in parts[:-1]) + parts[-1]


def with_suffix_line(r, text, suffix):
    """Put the suffix's first line into the text at some spots (followed by LF, end, or something else)."""
    first = next((ln.lstrip() for ln in suffix.replace('\r\n', '\n').replace('\r', '\n').split('\n') if ln.strip()), None)
    if not first or r.random() < 0.3:
        return text
    out = text
    for _ in range(r.randint(1, 3)):
        i = r.randrange(len(out) + 1)
        out = out[:i] + first + r.choice(['\n', '', 'x', ' ', '\r\n']) + out[i:]
    return out


def setting(r):
    if r.random() < 0.05:
        return r.choice([None, [], 'x', 1, True, [{}]])
    v = {}
    if r.random() < 0.95:
        v['enabled'] = r.choice([True, False]) if r.random() < 0.9 else r.choice(EXTRA)
    if r.random() < 0.95:
        v['format'] = r.choice(['suffix', 'qwen', 'codellama', 'deepseek', 'starcoder']) if r.random() < 0.85 else \
            r.choice(['Qwen', 'fim', '', None, 0])
    if r.random() < 0.95:
        if r.random() < 0.06:
            v['source'] = r.choice(EXTRA)
        else:
            s = {}
            if r.random() < 0.93:
                s['model'] = r.choice(MODELS) if r.random() < 0.93 else r.choice(EXTRA)
            if r.random() < 0.95:
                s['kind'] = r.choice(['account', 'address']) if r.random() < 0.9 else r.choice(['Account', '', None, 1])
            if r.random() < 0.8:
                s['accountId'] = r.choice(ACCS)
            if r.random() < 0.8:
                s['baseUrl'] = r.choice(DIRECT + ['', 'ftp://h', 'http://', ' http://h ', 3, None, 'http://a b'])
            v['source'] = s
    return v


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'k': 'h', 'url': u} for u in URLS]
    for e in range(10):
        for kind in range(3):
            for base in BASES:
                for api in (None, 'messages', 'chat_completions', 'responses'):
                    cases.append({'k': 'a', 'e': e, 'kind': kind, 'base': base, 'api': api})
    cases += [{'k': 'd', 'v': v} for v in DIRECT]
    cases += [{'k': 'f', 'kind': k, 'status': s} for k in range(6) for s in (-1, 0, 200, 403, 404, 405, 500)]
    for f in range(5):
        for p, s in (('', ''), ('a', ''), ('', 'b'), ('def f(', '\n  return x'), ('가', '😀'), ('x\r\n', '\r')):
            cases.append({'k': 'b', 'f': f, 'p': p, 's': s})
    for m in MODELS:
        for kind, extra in (('account', {'accountId': ACCS[0]}), ('address', {'baseUrl': 'http://h/v1'})):
            cases.append({'k': 's', 'raw': {'enabled': True, 'format': 'qwen', 'source': {'kind': kind, 'model': m, **extra}}})
    for a in ACCS:
        cases.append({'k': 's', 'raw': {'enabled': False, 'format': 'suffix', 'source': {'kind': 'account', 'model': 'm', 'accountId': a}}})
    # fixed clean_completion boundaries
    base_texts = ['', 'x', '\n', '\r', '\r\n', '\n\r', 'a\rb\r\nc\n', 'x\n\n\n', 'x\n \t\n', 'x \n', 'x \n　',
                  'x\n﻿', '\n\n', ' \n', 'x​\n', 'x\x85\n', 'a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\nm\nn',
                  'a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\n \nm', 'a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl', '\n' * 12 + 'x',
                  'a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\n', 'a\r\nb\r\nc\r\nd\r\ne\r\nf\r\ng\r\nh\r\ni\r\nj\r\nk\r\nl \r\n \r\nm']
    for f in range(5):
        for t in base_texts:
            cases.append({'k': 'c', 'f': f, 't': t, 's': ''})
        for mk in MARKERS + NEAR:
            for t in ('', 'ab', 'ab\n', '가\n'):
                cases.append({'k': 'c', 'f': f, 't': t + mk + 'tail', 's': ''})
                cases.append({'k': 'c', 'f': f, 't': t + mk[:-1], 's': ''})
        for s, t in (('x', 'ax\nx'), ('x', 'xx'), ('x', 'yx'), ('x', 'x '), ('  x', 'ax\n'), ('\n\n  x', 'x\n'),
                     ('\r\n x\r\n', 'y\nx'), (' x', 'x'), ('​x', '​x'), ('}', 'a}\n}'), ('a<b', 'qa<b'),
                     (' \t', 'x'), ('x y', 'x y\nx'), ('xx', 'xxx'), ('xx', 'xxx\n'), ('가', '나가'), ('😀', 'a😀\n'),
                     ('x', 'ab\nx\n\n'), ('x', 'ab \n x'), ('<EOT>', 'a<EOT>'), ('\rx', 'a\rx'), ('x\r', 'ax\r')):
            cases.append({'k': 'c', 'f': f, 't': t, 's': s})
    for _ in range(args.random):
        k = r.random()
        if k < 0.55:
            s = rsuffix(r)
            cases.append({'k': 'c', 'f': r.randrange(5), 't': with_suffix_line(r, rtext(r, 0, 40), s), 's': s})
        elif k < 0.62:
            cases.append({'k': 'b', 'f': r.randrange(5), 'p': rtext(r, 0, 6), 's': rsuffix(r)})
        elif k < 0.9:
            cases.append({'k': 's', 'raw': setting(r)})
        elif k < 0.95:
            cases.append({'k': 'a', 'e': r.randrange(10), 'kind': r.randrange(3), 'base': r.choice(BASES + DIRECT),
                          'api': r.choice([None, 'messages', 'responses'])})
        else:
            # only addresses the host accepts: a refused one never reaches the port (normalizeProviderUrl is host-only)
            cases.append({'k': 'd', 'v': r.choice([d for d in DIRECT if d == d.strip()]) + r.choice(['', '/v1', '/', 'v1', '/x/v1'])})
    return cases


OWNED = ('impl Text for sol::pruv_owned::PruvText { fn text(self) -> String { self.into_string() } }')


def build(backend, src, tag, manifest):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest)])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'codecomp', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'codecomp.rs'))
                       .replace('//@OWNED@', OWNED if 'mod pruv_owned' in Path(built['rs']).read_text() else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def build_backend(backend):
    return build(backend, HERE / 'root.pruv', f'rs_{backend}', HERE / 'pruv.json')


def compare(exe, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    if len(got) != len(expect):
        return None, f'{len(got)} answers for {len(expect)} cases'
    diffs = []
    for i, (e, line) in enumerate(zip(expect, got)):
        h, s = line.split('|')
        for lane, ans in (('hand', h), ('pruv', s)):
            if lane in lanes and ans != e:
                diffs.append((lane, i, e[:80], ans[:80]))
    return diffs, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} pieces, {lines} lines, each a run of lines of the Lair copy at {LAIR_COMMIT}')
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [x.split('\t') for x in p.stdout.splitlines()]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(r[1] for r in rows) + '\n')
    expect = [r[0] for r in rows]
    kinds = {}
    for case, e in zip(cases, expect):
        key = case['k'] + ':' + (e if case['k'] in 'sf' or e[0] == 'E' else e[0] + ('0' if len(e) == 1 else '+'))
        kinds[key] = kinds.get(key, 0) + 1
    print(f'judge: {len(cases)} cases, answers {dict(sorted(kinds.items()))}; no known differences (Lair is the spec)')
    return cases, expect


def show_err(err):
    for e in (err if isinstance(err, list) else [err]):
        print('  ', json.dumps(e)[:400] if not isinstance(e, dict) else
              f"{e.get('line')} {e.get('code')} {e.get('message', '')[:110]} {json.dumps(e.get('counterexample', {}))[:240]}")


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: compile/verify failed:'); failed = True; show_err(err); continue
        diffs, err = compare(exe, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[d[0]] = by.get(d[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for d in diffs[:12]:
            print('  DIFF', d, json.dumps(cases[d[1]], ensure_ascii=False)[:240])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('lone_cr_kept', [('    if text[k] == 13 {\n', '    if text[k] == 13 && k + 1 < n && text[k + 1] == 10 {\n', 1)]),
    ('crlf_two_lf', [('      if k + 1 < n && text[k + 1] == 10 {\n        k = k + 1;', '      if k + 1 < n && text[k + 1] == 9 {\n        k = k + 1;', 1)]),
    ('marker_skip_last', [('  while i < count\n', '  while i + 1 < count\n', 1)]),
    # (top = cut + len(mk) - 2 is an equivalent mutant: every marker's only '<' is byte 0, so no match starts at cut - 1)
    ('marker_unbounded', [('      top = cut + len(mk) - 1;', '      top = len(t);', 1)]),
    ('every_pad_typo', [('    if i == 18 {\n      return "<fim_pad>";', '    if i == 18 {\n      return "<fim_pid>";', 1)]),
    ('first_any_after', [('if after == cut || string_byte(t, after) == 10 {', 'if after == cut || string_byte(t, after) != 0 {', 1)]),
    ('first_not_end', [('if after == cut || string_byte(t, after) == 10 {', 'if string_byte(t, after) == 10 {', 1)]),
    ('lines_13', [('      if lines == max_lines() {', '      if lines == max_lines() + 1 {', 1)]),
    ('no_retrim', [('        cut = trim_end(t, p);', '        cut = p;', 1)]),
    ('trim_no_nbsp', [('  if c == 194 && k + 1 < hi && t[k + 1] == 160 {\n    return 2;', '  if c == 194 && k + 1 < hi && t[k + 1] == 161 {\n    return 2;', 1),
                      ('  if hi - lo >= 2 && t[hi - 2] == 194 && c == 160 {', '  if hi - lo >= 2 && t[hi - 2] == 194 && c == 161 {', 1)]),
    ('grok_any_api', [('  if engine == 1 || (engine == 2 && api_messages) {', '  if engine == 1 || engine == 2 {', 1)]),
    ('model_len_127', [('  if n < 1 || n > 128 {', '  if n < 1 || n > 127 {', 1)]),
    ('stop_qwen_pad', [('    return "<|fim_pad|>";\n  }\n  if format == 2 {\n    if i == 0 {\n      return "<EOT>";',
                        '    return "<|fim_pud|>";\n  }\n  if format == 2 {\n    if i == 0 {\n      return "<EOT>";', 1)]),
    ('empty_suffix_kept', [('    return Some(string_from("\\n"));', '    return Some(string_from(""));', 1)]),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, edits in MUTANTS:
        m = src
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        assert m != src, name
        (mdir / 'root.pruv').write_text(m)
        exe, err = build('rust', mdir / 'root.pruv', f'mut_{name}', mdir / 'pruv.json')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure (fn names and order against hand)
def run_structure():
    pruv = re.findall(r'^(?:pub )?fn (\w+)', (HERE / 'root.pruv').read_text(), re.M)
    hand = re.findall(r'^(?:pub )?fn (\w+)', (HERE / 'hand' / 'codecomp.rs').read_text(), re.M)
    pub_p = re.findall(r'^pub fn (\w+)', (HERE / 'root.pruv').read_text(), re.M)
    pub_h = re.findall(r'^pub fn (\w+)', (HERE / 'hand' / 'codecomp.rs').read_text(), re.M)
    same = pruv == hand and pub_p == pub_h
    print(f'structure: {len(pruv)} fns, {len(pub_p)} pub; diff vs hand = {0 if same else 1}'
          + ('' if same else f'\n  pruv {pruv} {pub_p}\n  hand {hand} {pub_h}'))
    return not same


# ---------------------------------------------------------------- perf (smoke only)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: off ({json.dumps(err)[:160]})'); continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds)], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        rows = {}
        for line in p.stdout.splitlines():
            j = json.loads(line)
            rows[j['lane']] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand)')
        for lane, j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[lane[:-5] + '_hand']
                ok = 'same' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<8} calls={j['n']:<6} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} {ok}")


failed = False
if args.only in (None, 'structure'):
    failed |= run_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)

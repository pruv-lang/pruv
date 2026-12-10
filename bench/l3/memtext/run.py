"""LMAP-R runner: generated cases (boundaries + random) judged by Node on the exact Lair source lines at 657ef63e, hand
Rust and Pruv compared on rs/rust and rs/llvm (every Pruv cell waits on rs/llvm: L-LG11, Option<String> entry results);
mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '657ef63e'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n (bytes) for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the four files at LAIR_COMMIT under src/ (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]

# ---------------------------------------------------------------- the judged Lair lines (exact text at LAIR_COMMIT)
MEMORY, COMMON, PLAN, REG = ('src/backend/migrate/other-tool-memory.ts', 'src/shared/common-memory.ts',
                             'src/backend/plan-files.ts', 'src/desktop/update/registrations.ts')
LINE_BREAK = "const LINE_BREAK = /\\r\\n|\\r|\\n/;"
SECTION_OF = """export function sectionOf(text: string, title: string): string | undefined {
  const wanted = title.trim().toLowerCase();
  let inside = false;
  const out: string[] = [];
  for (const line of text.split(LINE_BREAK)) {
    const trimmed = line.trim();
    let level = 0;
    while (trimmed[level] === '#') level += 1;
    if (level > 0 && level <= 6 && (trimmed[level] === ' ' || trimmed[level] === '\\t')) {
      let name = trimmed.slice(level).trim();
      while (name.endsWith('#')) name = name.slice(0, -1);
      if (inside && level <= 2) break;
      if (!inside && level === 2 && name.trim().toLowerCase() === wanted) { inside = true; continue; }
    }
    if (inside) out.push(line);
  }
  return inside ? out.join('\\n') : undefined;
}"""
NORMALIZE = """export function normalizeMemoryText(text: string): string | undefined {
  const clean = text
    .replace(/\\s*[\\r\\n\\u2028\\u2029]+\\s*/g, ' ')
    // eslint-disable-next-line no-control-regex
    .replace(/[\\u0000-\\u001f\\u007f-\\u009f]/g, '')
    .trim();
  return clean || undefined;
}"""
LAST_PLAN = """export function lastPlanBlock(reply: string): string | undefined {
  let found: string | undefined;
  for (const match of reply.matchAll(/<plan>([\\s\\S]*?)<\\/plan>/g)) if (match[1].trim()) found = match[1].trim();
  return found;
}"""
EXEC_TOKEN = """export function execToken(path: string): string | null {
  if (/["`$\\\\%\\r\\n]/.test(path)) return null;
  return /[\\s'<>~|&;*?#()]/.test(path) ? `"${path}"` : path;
}"""
WANTED = [(MEMORY, [LINE_BREAK, SECTION_OF]), (COMMON, [NORMALIZE]), (PLAN, [LAST_PLAN]), (REG, [EXEC_TOKEN])]

ASCII_WS = '[\\t\\n\\v\\f\\r ]'
# The spec judge: the same lines with the port's rules, each edit made exactly as many times as listed.
TRIM = [('.trim()', '.trimAscii()', 4 + 1 + 2)]                         # sectionOf 4, normalize 1, lastPlanBlock 2
LOWER = [('.toLowerCase()', '.lowerAscii()', 2)]                         # sectionOf 2 (KD-2)
CLASS = [('/\\s*[\\r\\n\\u2028\\u2029]+\\s*/g', f'/[\\t\\n\\v\\f\\r \\u2028\\u2029]*[\\r\\n\\u2028\\u2029]+'
          f'[\\t\\n\\v\\f\\r \\u2028\\u2029]*/g', 1),                    # normalize: \s keeps U+2028 / U+2029 (breaks)
         ("/[\\s'<>~|&;*?#()]/", f"/[\\t\\n\\v\\f\\r '<>~|&;*?#()]/", 1)]  # execToken


def edited(text, edits):
    for old, new, n in edits:
        assert text.count(old) == n, (old, text.count(old), n)
        text = text.replace(old, new)
    return text


def lair_copy():
    """memtext.ts (the lines as written), memtext_spec.ts (ASCII trim / \\s / case, KD-1 + KD-2) and memtext_mixed.ts
    (ASCII trim / \\s only, KD-1) from the four files at LAIR_COMMIT (git show, or --lair-copy)."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    out = []
    for f, wanted in WANTED:
        if args.lair_copy:
            text = (Path(args.lair_copy) / f).read_text()
        else:
            text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                                  check=True).stdout
        lines = text.split('\n')
        for w in wanted:
            n = w.count('\n') + 1
            hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
            assert hits == 1, (f, w[:40], hits)
            out.append(w)
    ts = '\n'.join(out) + '\n'
    (dst / 'memtext.ts').write_text(ts)
    (dst / 'memtext_spec.ts').write_text(edited(ts, TRIM + LOWER + CLASS))
    (dst / 'memtext_mixed.ts').write_text(edited(ts, TRIM + CLASS))
    return dst


# ---------------------------------------------------------------- cases
USP = [' ', ' ', ' ', '　', '﻿', ' ', ' ', '\u0085']   # Unicode \s (and NEL: not \s)
ODD = ['K', 'İ', 'É', 'é', 'ẞ', 'ß', 'ﬀ', 'Σ', '한', '😀', '\u0080', '\u009f']
TITLES = ['Rules', ' rules ', 'RULES', 'rules #', 'Memory Notes', '\tTo do\t', '', ' ', 'a', '#', 'Rules ##', 'key',
          'Key', 'i̇x', 'İx', 'été', 'ÉTÉ', 'rules ', '　rules']


def heading(r, title):
    lvl = r.choice([0, 1, 2, 2, 2, 3, 6, 7, 8])
    sep = r.choice([' ', ' ', '\t', '', '  ', ' ', ' \t'])
    name = r.choice([title, title.upper(), title.lower(), r.choice(TITLES), ''])
    tail = r.choice(['', '', ' ##', '#', ' # ', '##  ', '  ', '\t#'])
    lead = r.choice(['', '', ' ', '\t', '　', '﻿'])
    return lead + '#' * lvl + sep + name + tail


def body(r):
    return r.choice(['', ' ', 'text', '  - item', '#tag', '####### seven', 'x # y', ' ', '\t', 'é', '😀',
                     '  ## indented', 'a b', '\u0085', 'plain line'])


def doc(r, title):
    out = []
    for _ in range(r.randint(0, 9)):
        out.append(heading(r, title) if r.random() < 0.45 else body(r))
        out.append(r.choice(['\n', '\n', '\r\n', '\r', '\r\r\n', '\n\r', '']))
    return ''.join(out)


def mem(r):
    pieces = [' ', '\t', '\n', '\r', '\r\n', '\v', '\f', ' ', ' ', ' ', '　', '﻿', '\u0000',
              '\u0007', '\u001f', '\u007f', '\u0080', '\u0085', '\u009f', ' ', 'a', 'word', 'é', '😀', 'Ā', 'Â']
    return ''.join(r.choice(pieces) for _ in range(r.randint(0, 10)))


def plan(r):
    pieces = ['<plan>', '</plan>', '<plan>', '</plan>', '<plan', 'plan>', '</plan', '<<plan>>', ' ', '\n', '\t', 'x',
              'step', ' ', '　', 'é', '<', '>', '/', '<PLAN>']
    return ''.join(r.choice(pieces) for _ in range(r.randint(0, 9)))


def path(r):
    pieces = ['/', 'opt', 'Lair', ' ', '\t', ' ', '　', 'é', '😀', '-', '.', '_'] + list("\"`$\\%\r\n'<>~|&;*?#()") \
        + ['a', 'b', 'bin', '[', ']', '{', '}', '!', '=', '+', ',', '@', '^', ':']
    return ''.join(r.choice(pieces) for _ in range(r.randint(0, 8)))


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # sectionOf: hand-picked boundaries, then random documents
    fixed = [('', 'Rules'), ('', ''), ('## Rules', 'rules'), ('## Rules', ''), ('##', ''), ('## ', ''), ('##\t', ''),
             ('## Rules\n', 'Rules'), ('## Rules\r\nbody\r\n## Next', 'Rules'), ('## Rules\rbody\r# Top', 'Rules'),
             ('## Rules\nx\n### Sub\ny\n## Next\nz', 'RULES'), ('##Rules\nx', 'Rules'), ('## Rules ##\nx', 'rules'),
             ('## Rules #\t#\nx', 'Rules'), ('  ## Rules  \nx\n  # Top', 'Rules'), ('####### Rules\nx', 'Rules'),
             ('## Key\nx', 'key'), ('## KEY\nx', 'Key'), ('## Été\nx', 'été'),
             ('## İx\nx', 'i̇x'), ('　## Rules\nx', 'Rules'), ('## Rules\nx', 'Rules'),
             ('## Rules \nx', 'Rules'), ('## Rules\n\n\n', 'Rules'), ('## Rules\r\n\r\n', 'Rules'),
             ('## A\n## Rules\nx\n## Rules\ny', 'Rules'), ('## Rules\nx\n#######\ny', 'Rules'), ('## Rules\nx\n#\ty', 'Rules'),
             ('## #\nx', ''), ('## ##\nx', ''), ('## Rules\n# ', 'Rules'), ('## Rules\n#', 'Rules')]
    for text, title in fixed:
        cases.append({'p': 'S', 'text': text, 'title': title})
    for _ in range(args.random):
        title = r.choice(TITLES)
        cases.append({'p': 'S', 'text': doc(r, title.strip() or 'Rules'), 'title': title})
    # normalizeMemoryText
    for t in ['', ' ', '\n', 'a', ' a ', 'a\nb', 'a \r\n b', 'a b', 'a   b', 'a\tb', 'a\u0000b', 'a\u0085b',
              'a\u009fb', 'a b', ' a ', 'a \nb', 'a\n b', '﻿a', 'a　', '\u0080', 'Â\u0080',
              'a \u0007\n b', 'a\u0007 \n b', '\u0001\n', ' ', ' ', 'a\u000bb', 'a\u000b\nb', 'x \u0007']:
        cases.append({'p': 'M', 'text': t})
    for _ in range(args.random):
        cases.append({'p': 'M', 'text': mem(r)})
    # lastPlanBlock
    for t in ['', '<plan></plan>', '<plan>x</plan>', '<plan> x </plan>', '<plan>a</plan><plan>b</plan>',
              '<plan>a</plan><plan> </plan>', '<plan><plan>x</plan></plan>', '<plan>x', 'x</plan>', '<plan>x</plan',
              '<plan> </plan>', '<plan> x　</plan>', '<plan>\n1\n</plan>tail<plan>', '<plan></plan></plan>',
              '<plan>a</plan>b</plan>', '<PLAN>x</PLAN>', '<plan>é</plan>', '<plan>﻿</plan><plan>y</plan>']:
        cases.append({'p': 'P', 'text': t})
    for _ in range(args.random):
        cases.append({'p': 'P', 'text': plan(r)})
    # execToken
    for t in ['', '/usr/bin/lair', '/opt/Lair Preview/lair', '/a\tb', '/a b', '/a　b', '/a b', '/a"b', '/a`b',
              '/a$b', '/a\\b', '/a%b', '/a\rb', '/a\nb', "/a'b", '/a<b', '/a>b', '/a~b', '/a|b', '/a&b', '/a;b', '/a*b',
              '/a?b', '/a#b', '/a(b', '/a)b', '/a b$', '/é', '/😀', '/a[b]', '/a\u000bb', '/a\u000cb']:
        cases.append({'p': 'E', 'text': t})
    for _ in range(args.random):
        cases.append({'p': 'E', 'text': path(r)})
    return cases


def hx(s):
    return s.encode().hex() or '-'


def harness_line(cs):
    if cs['p'] == 'S':
        return f"S {hx(cs['text'])} {hx(cs['title'])}"
    return f"{cs['p']} {hx(cs['text'])}"


# ---------------------------------------------------------------- build
WAIT = '''pub fn section_of(_t: &str, _u: &str) -> Option<String> { Some(String::from("wait")) }
pub fn normalize_memory_text(_t: &str) -> Option<String> { Some(String::from("wait")) }
pub fn last_plan_block(_t: &str) -> Option<String> { Some(String::from("wait")) }
pub fn exec_token(_t: &str) -> Option<String> { Some(String::from("wait")) }
'''
WAIT_SHOW = 'S' + b'wait'.hex()


def build(backend, src, tag, flags=None):
    """Returns (exe, err, waits). On rs/llvm the Option<String> entries are codegen/unsupported_type (L-LG11): every Pruv
    cell waits, the hand lane still runs."""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, flags or FLAGS)
    waits = False
    if built['rc']:
        errs = built['errors']
        e0 = errs[0] if isinstance(errs, list) and errs else {}
        if backend == 'llvm' and e0.get('stage') == 'codegen' and e0.get('code') == 'unsupported_type' \
                and e0.get('backend', 'llvm') == 'llvm':
            waits = True
            (out / 'wait.rs').write_text(WAIT)
            sol = str(out / 'wait.rs')
        else:
            return None, errs or built['stderr'], False
    else:
        sol = built['rs']
    extra = []
    if built['ll'] and not waits:
        extra, err = g.build_llvm_objects(built['ll'], 'memtext', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol)
                       .replace('@HAND@', str(HERE / 'hand' / 'memtext.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None, waits


def is_ascii(cs):
    return all(ord(ch) < 128 for k in ('text', 'title') for ch in cs.get(k, ''))


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = [line.split('|') for line in p.stdout.splitlines()]
    assert len(expect) == len(cases)
    # The spec judge only changes Unicode rules: on ASCII input the three columns must agree (a judge-copy check).
    bad = [cs for cs, (ts, sp, mx) in zip(cases, expect) if is_ascii(cs) and not ts == sp == mx]
    assert not bad, bad[:3]
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def kd_of(ts, sp, mx):
    """None when TS and the spec agree; KD-1 (Unicode whitespace) when the trim / \\s edit alone explains it; KD-2
    (Unicode case) when the toLowerCase edit alone does; KD-1+2 when both are needed."""
    if ts == sp:
        return None
    if mx == sp:
        return 'KD-1'
    if mx == ts:
        return 'KD-2'
    return 'KD-1+2'


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    if len(got) != len(cases):
        return None, f'{len(got)} answers for {len(cases)} cases'
    diffs, kd, waits = [], {}, 0
    for cs, (ts, sp, mx), line in zip(cases, expect, got):
        h, s = line.split('|')
        k = kd_of(ts, sp, mx)
        if k:
            key = f"{k}/{cs['p']}"
            kd[key] = kd.get(key, 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if lane == 'pruv' and s == WAIT_SHOW and sp != WAIT_SHOW:
                waits += 1
                continue
            if res[lane] != sp:
                diffs.append((lane, cs, sp, res[lane]))
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err, _ = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, waits = res
        by = {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}/{cs['p']}"] = by.get(f"{lane}/{cs['p']}", 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; known differences judged by '
              f'spec: {dict(sorted(kd.items()))}; Pruv cells waiting (L-LG11): {waits}', flush=True)
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('section_stop_lt2', 'if inside && level <= 2 {', 'if inside && level < 2 {'),
    ('section_open_le2', '!inside && level == 2 &&', '!inside && level <= 2 &&'),
    ('section_level1_body', 'level > 0 && level <= 6 &&', 'level > 1 && level <= 6 &&'),
    ('section_no_tab', '(text[ta + level] == 32 || text[ta + level] == 9)', '(text[ta + level] == 32)'),
    ('section_crlf_two_lines', '      a = b + 2;', '      a = b + 1;'),
    ('section_keep_hash', 'while nb > na && text[nb - 1] == 35', 'while nb > na && text[nb - 1] == 36'),
    ('join_no_space', "      out = string_push_char(move out, ' ');\n", ''),
    ('join_cr_not_break', 'if is_break(text, j) {', 'if is_break(text, j) && text[j] != 13 {'),
    ('controls_c1_only', '    if w > 0 {', '    if w > 1 {'),
    ('normalize_no_trim_end', 'let hi: i64 = trim_end(c, lo, len(c));', 'let hi: i64 = len(c);'),
    ('plan_first', '    if lo < hi {\n      found = true;', '    if lo < hi && !found {\n      found = true;'),
    ('plan_overlap', '    i = k + 7;', '    i = i + 6;'),
    ('exec_allow_pct', '    if exec_bad(path[i]) {', '    if exec_bad(path[i]) && path[i] != 37 {'),
    ('exec_no_quote_end', "  out = string_push_char(move out, '\"');\n  return Some(move out);", '  return Some(move out);'),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        (mdir / 'root.pruv').write_text(src.replace(old, new))
        exe, err, _ = build('rust', mdir / 'root.pruv', f'mut_{name}', ['--manifest', str(mdir / 'pruv.json')])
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
        exe, err, waits = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        if waits:
            print(f'\nrs/{backend} perf: waits (L-LG11, Option<String> entry results are codegen/unsupported_type)')
            continue
        rows = {}
        for n in args.sizes.split(','):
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
                assert j['check'] == h['check'], (lane, n)
                print(f"  {lane[:-5]:<10} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}")


failed = False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)

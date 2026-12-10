"""Claude line decisions, pinned Lair judge, Rust/LLVM differential cases, mutants and perf."""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, platform, random, re, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR_COMMIT = '8bd72631'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help='a folder holding the SOURCES files at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

if args.rounds < 1 or args.random < 0 or any(cell not in ('M', 'L') for cell in args.cells.split(',')):
    ap.error('expected positive rounds, nonnegative random count and comma-separated M/L cells')
WORK.mkdir(exist_ok=True)
g, _ = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/claudehead.rs'



# The ranges below are emitted verbatim. The wrappers only supply names and observe state.
CLAUDE = 'src/backend/engine-import/claude.ts'
TAIL = 'src/backend/engine-import/tail.ts'
SOURCES = {
    TAIL: (530, [
        (106, 108, '758b5798c746a2ff', 'export function record('),
        (110, 112, '88de0b0715384d83', 'export function str('),
        (114, 117, '5a5013f65a442658', '/** 한 줄 JSON 을 객체로'),
        (119, 129, 'd3ddcf6d7e4ca266', '/** 초·밀리초 숫자나'),
        (131, 134, '8a8233913ef5ee91', '/** 줄바꿈을 공백으로 접고'),
    ]),
    CLAUDE: (252, [
        (18, 23, 'cc66a71fba544dc2', '/** 모델이 쓰지 않고'),
        (25, 32, '1d3d20746ed2e72e', '/**'),
        (34, 38, '1e3467654d3a204b', '/** 경로의 영숫자 아닌'),
        (40, 42, 'f5d40e814f81d321', 'function plainName('),
        (67, 71, '73d981619cccd284', '/** 엔진이 넣은 줄인가'),
        (73, 89, 'e3aff2e377a1b9b9', '/** user 줄에서 사람이'),
        (91, 91, '7ba538a82f21a4b6', 'export interface Head'),
        (93, 108, 'a0423212fec2b84c', '/** 머리 64KB 에서'),
        (110, 117, '4e5e7136c26f9cdd', '/** 엔진이 붙인 제목 줄'),
        (119, 131, 'c2a5d6ad6d29f544', 'function tailInfo('),
        (224, 225, '0715395c42be2513', '      const found = titleOf(entry);'),
        (228, 237, '5d540af5c4e17b94', "      if (entry.type !== 'assistant'"),
    ]),
}


def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text(encoding='utf-8')
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, encoding='utf-8',
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    dst.mkdir(exist_ok=True)
    parts = ['type RecordValue = Record<string, unknown>;']
    count = 0
    for f, (n, ranges) in SOURCES.items():
        lines = source_text(f).split('\n')
        assert len(lines) == n, (f, len(lines), n)
        for a, b, h, first in ranges:
            assert 1 <= a <= b < n, (f, a, b)
            w = '\n'.join(lines[a - 1:b])
            assert lines[a - 1].startswith(first), (f, a, lines[a - 1])
            assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (f, a, b)
            if f == CLAUDE and a == 224:
                w = """export function titleTakeCase(row: RecordValue, titleRank: number): boolean {
  let title: string | undefined;
  for (const entry of [row]) {
""" + w + """
  }
  return title !== undefined;
}
"""
            if f == CLAUDE and a == 228:
                w = """export function assistantCase(flags: number, modelId: unknown): number {
  let read = false;
  let model: string | undefined;
  const collector = { answer(_value: string, _at: string | undefined) {} };
  const row = {
    type: flags & 1 ? 'assistant' : 'user',
    isSidechain: flags & 2 ? true : flags & 8 ? 'true' : false,
    isApiErrorMessage: flags & 4 ? true : flags & 16 ? 1 : false,
    message: { model: modelId, get content() { read = true; return 'content'; } },
  };
  for (const entry of [row]) {
""" + w + """
  }
  return read ? (model === undefined ? 1 : 2) : 0;
}
"""
            parts.append(w)
            count += b - a + 1
    parts.append('export { droppedUser, plainName, engineLine, humanText, titleOf, tailInfo };')
    print(f'source: {count} lines in {sum(len(r) for _, r in SOURCES.values())} ranges of {len(SOURCES)} files match '
          f'{LAIR_COMMIT} (number, first line, hash)')
    (dst / 'lair.ts').write_text('\n\n'.join(parts) + '\n', encoding='utf-8')
    return dst


# ---------------------------------------------------------------- cases
def fx(s):
    """Encode a UTF-8 string as a single protocol word."""
    return s.encode('utf-8').hex() or '-'


def optional(s):
    if s is None:
        return '~'
    return fx(s) if isinstance(s, str) else '?'


SPACES = [chr(x) for x in range(9, 14)] + [' ', '\u00a0', '\u1680'] + [chr(x) for x in range(0x2000, 0x200b)] + [
    '\u2028', '\u2029', '\u202f', '\u205f', '\u3000', '\ufeff',
]
NEAR = ['\u0085', '\u180e', '\u200b', '\u2060', '\u00a1', '\u1681', '\u2027', '\u202a', '\u3001', '\ufefe']
INTERRUPT = '[Request interrupted by user]'
TOOL_INTERRUPT = '[Request interrupted by user for tool use]'
TASK_OPEN, TASK_CLOSE = '<task-notification>', '</task-notification>'
TASK = TASK_OPEN + TASK_CLOSE


def human(flags, content):
    if isinstance(content, str):
        return f'{flags} s {fx(content)}'
    if isinstance(content, list):
        fields = [f'{flags} b {len(content)}']
        for item in content:
            fields.append(f'1 {fx(item)}' if isinstance(item, str) else str(item))
        return ' '.join(fields)
    return f'{flags} {"m" if content is None else "n"}'


def head_row(cwd, entry, flags, content):
    return f'+ {optional(cwd)} {optional(entry)} {human(flags, content)}'


def title_row(kind, first, second):
    return f'{kind} {optional(first)} {optional(second)}'


def tail_row(kind, first, second, timestamp=0):
    return f'+ {title_row(kind, first, second)} {timestamp}'


def seq(op, rows):
    return ' '.join([op, str(len(rows)), *rows])


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    def add(op, *words):
        cases.append(' '.join([op, *(str(w) for w in words)]))

    for mask in range(64):
        add('S', mask)
    for sp in SPACES + NEAR:
        user = f'"type"{sp}:{sp}"user"'
        tool = f'"content"{sp}:{sp}[{sp}{{{sp}"type"{sp}:{sp}"tool_result"'
        for head in (user, f'"type":"user",{tool}', f'{user},"isMeta"{sp}:{sp}true',
                     f'{user},"isSidechain"{sp}:{sp}true', user + ',' + tool):
            add('D', fx(head))
        for t in ('', sp, sp + 'a', 'a' + sp, 'a' + sp + '😀', sp + INTERRUPT + sp, sp + TASK + sp):
            for max_units in (0, 1, 2, 3, 120):
                add('O', max_units, fx(t))
            for flags in (1, 9):
                add('E', flags >> 3, fx(t))
                add('U', human(flags, t))
            add('P', fx('/A9/한é😀'), fx(t))
            add('I', title_row(1, t, 'fallback'))

    raw_heads = [
        '', '"type":"user', '"type":', '"type":"user"', '{"nested":{"type":"user"}}',
        r'{"note":"\"type\":\"user\""}', r'{"type":"user","note":"\"isMeta\":true"}',
        '"type":"user","isMeta":trueish', '"type":"user","isSidechain":trues',
        '"type":"user","isMeta":false', '"type":"user","isSidechain":"true"',
        '"type":"user","content":[{"nested":{},"type":"tool_result"}]',
        '"type":"user","content":[{"brace":"{","type":"tool_result"}]',
        '"type":"user","content":[{"type":"text"},{"type":"tool_result"}]',
        '"type":"user","content":[],"content":[{"type":"tool_result"',
        '"type":"user","content":[{"type":"tool_result',
        '"type":"user","content":[{"type":"tool_result","nested":{}}',
        '"type":"user","content":[}', '"type":"user","content":[',
    ]
    for head in raw_heads:
        add('D', fx(head))
    for n in range(128):
        for name in (chr(n), f'a{chr(n)}b'):
            add('N', fx(name))
            add('P', fx(name), '~')
    for name in ('', '.', '..', '...', '한글😀', '＿', '.hidden', 'a..b', 'a/😀', 'a\\😀', 'a\0😀'):
        add('N', fx(name))

    contents = [
        '', '😀', INTERRUPT, TOOL_INTERRUPT, TASK, TASK_OPEN + '\n😀\n' + TASK_CLOSE,
        TASK_OPEN, TASK_CLOSE, TASK + 'x', '[Request interrupted by user!]','x' + INTERRUPT,
        [], [0, 3, 4], ['', '', 'x', ''], ['x', 'y'], ['\ufeff', '\u3000'],
        [0, 'x', 3, 'y', 4], [2, 'x'], ['x', 2], ['x', 2, 'y'], [2], ['', INTERRUPT, ''],
        [TASK_OPEN, 'inner', TASK_CLOSE], None, 17,
    ]
    for flags in range(64):
        for content in contents:
            add('U', human(flags, content))
            if isinstance(content, str):
                add('E', int(bool(flags & 8)), fx(content))
        for model in (None, 12, '', '<synthetic>', '<synthetic>x', '<synthetix>', ' ', 'abcdefghijk', '모델😀'):
            add('A', flags, optional(model))

    titles = (None, 1, '', '\ufeff\u3000', '\u0085', ' x ', 'same', '😀', 'a' * 119 + '😀b')
    for kind in (-1, 0, 1, 2, 3, 4):
        for first in titles:
            for second in titles:
                add('I', title_row(kind, first, second))
                for rank in (0, 1, 2, 3, 4):
                    add('V', rank, title_row(kind, first, second))
    for prefix in ('a' * 118, 'a' * 119, 'a' * 120, '가' * 119):
        for max_units in (118, 119, 120, 121, 122):
            add('O', max_units, fx(prefix + '😀 tail'))
    for ranks in ([], [0], [-1, -2], [1], [1, 2, 2, 1], [3, 2, 3], [-(2**63), 2**63 - 1, 2**63 - 1]):
        add('R', *ranks)
    for rows in ([], ['!', '?'], [head_row('', '', 1, 'a' * 119 + '😀b'), head_row('later', 'later', 1, 'later')],
                 [head_row(None, 3, 1, ['text', 2]), head_row('', None, 1, ['','title','']),
                  head_row('later', '', 9, TASK)]):
        cases.append(seq('H', rows))
    for rows in ([], ['!', '?'], [tail_row(1, 'a' * 119 + '😀b', None), tail_row(2, 'later', None)],
                 [tail_row(1, 'first', None), tail_row(1, ' ', 'last'), tail_row(3, 'other', None)]):
        cases.append(seq('T', rows))

    pool = SPACES + NEAR + ['a', 'Z', '0', '.', '/', '\\', '\0', 'é', '한', '😀', '\U0010ffff']
    def rnd(n=15):
        return ''.join(r.choices(pool, k=r.randrange(n + 1)))

    def str_value():
        return r.choice((None, 2, '', rnd()))

    def user_content():
        return r.choice((rnd(), r.choice((INTERRUPT, TASK, TOOL_INTERRUPT, None, 17)),
                         [r.choice((rnd(), 0, 2, 3, 4, '')) for _ in range(r.randrange(8))]))

    for i in range(args.random):
        k = i % 11
        flags = r.randrange(64)
        if k == 0:
            head = r.choice(raw_heads)
            ws = r.choice(SPACES + NEAR)
            head = head.replace(':', f'{ws}:{ws}').replace('[', '[' + ws)
            if head and r.randrange(3) == 0:
                head = head[:r.randrange(len(head) + 1)]
            add('D', fx(rnd() + head + rnd()))
        elif k == 1:
            add('P', fx(rnd(35)), optional(r.choice((None, '', r.choice(SPACES), rnd()))))
        elif k == 2:
            add('N', fx(rnd()))
        elif k == 3:
            t = r.choice((rnd(), INTERRUPT, TOOL_INTERRUPT, TASK_OPEN + rnd() + TASK_CLOSE))
            ws = r.choice(SPACES + NEAR)
            add('E', flags % 2, fx(ws + t + ws))
        elif k == 4:
            add('U', human(flags, user_content()))
        elif k == 5:
            rows = [r.choice(('!', '?', head_row(str_value(), str_value(), r.randrange(64), user_content())))
                    for _ in range(r.randrange(8))]
            cases.append(seq('H', rows))
        elif k == 6:
            rows = [r.choice(('!', '?', tail_row(r.randrange(4), str_value(), str_value(), r.randrange(1_000_000))))
                    for _ in range(r.randrange(10))]
            cases.append(seq('T', rows))
        elif k == 7:
            add('I', title_row(r.randrange(5), str_value(), str_value()))
        elif k == 8:
            add('A', flags, optional(r.choice((None, 5, '', '<synthetic>', rnd()))))
        elif k == 9:
            add('R', *r.choices((-4, -1, 0, 1, 2, 2, 3, 3, 4), k=r.randrange(15)))
        else:
            add('O', r.randrange(30), fx(rnd(40)))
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
        extra, err = g.build_llvm_objects(sol['ll'], 'claudehead', str(out))
        if err:
            return None, err
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUT_LLVM if sol['ll'] else OUT_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        return None, p.stderr[-3000:]
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.txt')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    lines = p.stdout.split('\n')[:-1]
    assert len(lines) == len(cases), (len(lines), len(cases))
    ts = [x.split('|')[0] for x in lines]
    expect = [x.split('|')[1] for x in lines]
    kd = [(cs, t, e) for cs, t, e in zip(cases, ts, expect) if t != e]
    print(f'judge: {len(cases)} cases, {len(kd)} where the spec column differs from the TS (KD-1)')
    for d in kd[:3]:
        print('  KD-1', d)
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
    per = {}
    for cs, e in zip(cases, expect):
        k = cs.split(' ')[0]
        per[k] = per.get(k, 0) + 1
    print('judge results:', len(set(expect)), 'distinct texts')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, cs, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed




# ---------------------------------------------------------------- mutants
MUTANTS = [
    ('one_cut_equal', 'if units + u > max {', 'if units + u >= max {'),
    ('one_empty', '  return move out;\n}\n\nfn trim_start', '  return string_new();\n}\n\nfn trim_start'),
    ('space_feff', '(c == 239 && d == 187 && e == 191) {', '(c == 239 && d == 187 && e == 190) {'),
    ('reverse_width', 'if space_at(s, end - w) == w {', 'if w == 1 && space_at(s, end - w) == w {'),
    ('project_empty', '  return move out;\n}\n\npub fn plain_name', '  return string_new();\n}\n\npub fn plain_name'),
    ('project_astral', '      if c >= 240 {\n        out = string_push_char(move out, 45);\n      }', ''),
    ('project_no_fixed', '  if from < usize(len(fixed)) {', '  if false && from < usize(len(fixed)) {'),
    ('plain_false', '  return true;\n}\n\n// LGCF-E1:', '  return false;\n}\n\n// LGCF-E1:'),
    ('plain_nul', 'if b[i] == 0 || b[i] == 47 || b[i] == 92', 'if b[i] == 47 || b[i] == 92'),
    ('engine_no_task', 'origin_is_task && n >= 39', 'origin_is_task && n >= 40'),
    ('engine_false', '  return (n == 29 && lit_at(text, a, "[Request interrupted by user]"))\n    || (n == 42 && lit_at(text, a, "[Request interrupted by user for tool use]"))\n    || (origin_is_task && n >= 39 && lit_at(text, a, "<task-notification>")\n      && lit_at(text, end - 20, "</task-notification>"));', '  return false;'),
    ('drop_false', '  return find_pair(head,', '  return false && find_pair(head,'),
    ('drop_meta', '    && !find_pair(head, "\\"isMeta\\"", "true")', ''),
    ('drop_nested', 'while k < usize(len(t)) && b[k] != 123 && b[k] != 125', 'while k < usize(len(t)) && b[k] != 125'),
    ('human_string_false', '  return is_user && !is_meta && !is_side', '  return false && is_user && !is_meta && !is_side'),
    ('human_blocks_empty', '  return Human { found: true, text: move out };', '  return Human { found: false, text: string_new() };'),
    ('human_blocks_tool', '    if kinds[i] == 2 { return Human', '    if kinds[i] == 3 { return Human'),
    ('human_blocks_join', 'out = string_push_str(move out, "\\n\\n");', 'out = string_push_str(move out, "\\n");'),
    ('head_no_stop', '    bits = bits + 8;', '    bits = bits + 0;'),
    ('title_no_fallback', '  if trim_start(second) < usize(len(second)) {', '  if false && trim_start(second) < usize(len(second)) {'),
    ('title_tie', '  return rank > 0 && rank >= current;', '  return rank > 0 && rank > current;'),
    ('tail_empty', '  return pick;\n}', '  return -1;\n}'),
    ('assistant_ignore_error', '    if !api_error { return 0; }', '    return 0;'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    a, b = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    selected = MUTANTS[a:b]
    for name, old, _ in selected:
        assert src.count(old) == 1, name
    for name, old, new in selected:
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if isinstance(err, list):
            status = f'rejected ({err[0].get("code")})'
        elif err:
            status = f'ERROR ({err[:200]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'].startswith(('SURVIVED', 'ERROR')) for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        rows = {}
        for n in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); failed = True; break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        host = f'{platform.system()} {platform.machine()}'
        label = 'smoke, PC Linux' if platform.system() == 'Linux' else 'smoke, local'
        print(f'\nrs/{backend} perf, {label}, host {host} '
              f'(median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                failed |= j['check'] != h['check']
                print(f"  {lane[:-5]:<9} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")

    return failed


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
    failed |= run_perf()
sys.exit(1 if failed else 0)

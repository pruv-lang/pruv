"""LMAP-DG / LMAP-YU runner: generated cases (the count, the group order, every table row, both run lists, both menu
modes, every id and unknown ids for the lookup, fixed control-character cases) judged by Node on the Lair source at
dc75b4738 (src/shared/commands.ts, line 5 stubbed), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of
root.pruv; a structure check; perf cells (index and menu M / L, ai M) against hand: time, allocations, peak heap,
max RSS. LAIR_REPO names the Lair checkout.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells a,b] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, statistics, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='index-M,index-L,menu-M,menu-L,ai-M',
                help='perf cells: M is 10,000 calls a round, L 1,000,000')
ap.add_argument('--lair-copy', help='a folder holding src/shared/commands.ts at LAIR_COMMIT, same relative path '
                '(lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/cmdtable.rs'

# ---------------------------------------------------------------- the lair copy
CMD = 'src/shared/commands.ts'
WHOLE = (CMD, 349, '833f9eb2861d9855')            # line count and sha256 prefix of the text
STUB_LINE = (5, "import { CAPTURE_DEFAULT_KEYS } from './keybindings';",
             "const CAPTURE_DEFAULT_KEYS = { capture: 'capture-key', record: 'record-key' };")


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    path, n, sha = WHOLE
    s = source_text(path)
    assert s.count('\n') == n and s.endswith('\n'), (path, s.count('\n'))
    assert hashlib.sha256(s.encode()).hexdigest()[:16] == sha, (path, hashlib.sha256(s.encode()).hexdigest()[:16])
    lines = s.split('\n')
    ln, old, new = STUB_LINE
    assert lines[ln - 1] == old, (path, ln, lines[ln - 1])
    lines[ln - 1] = new
    (dst / 'commands.ts').write_text('\n'.join(lines))
    print(f'source: {LAIR_COMMIT} {path} {n} lines (sha256 {sha}), line {ln} stubbed')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def table_ids():
    """the id table read back from the hand (the judge checks every row against Lair through the T cases)"""
    block = re.search(r'let ids: \[&str; \d+\] = \[(.*?)\];', HAND.read_text(), re.S).group(1)
    return re.findall(r'"([^"]*)"', block)


def near(s, r):
    """one byte off: each position changed, dropped; one added at each end and inside; case flips; spacing"""
    out = []
    for i in range(len(s)):
        out.append(s[:i] + chr(ord(s[i]) ^ 1) + s[i + 1:])
        out.append(s[:i] + s[i + 1:])
    out += [s + 'x', 'x' + s, s + ' ', ' ' + s, s + '\0', s.upper(), s[:1].upper() + s[1:], s + 'é', s[:-1] + 'é']
    out += [s[:k] for k in range(1, len(s))]                  # prefix-only
    i = r.randrange(len(s) + 1)
    out.append(s[:i] + r.choice('-.az19') + s[i:])
    return out


INHERITED = ['toString', '__proto__', 'constructor', 'hasOwnProperty', 'valueOf', 'isPrototypeOf',
             'propertyIsEnumerable', 'toLocaleString', '__defineGetter__', '__lookupGetter__', '__defineSetter__',
             '__lookupSetter__', 'length', 'prototype', 'name']
ODD = ['', ' ', '-', 'role:undo', 'role:minimize', 'desktop.menu.workspaces', 'go', 'view', 'screen', 'main', 'window',
       'data', 'closed', 'workspace-', 'workspace-0', 'workspace-10', 'settings\n', '😀', 'é', '한글', 'quit\0',
       'tool-ask-auto', 'tool-ask-ask', 'pane-set-0', 'pane-set-10', 'desktop.menu.paneSets']
# fixed cases: every control character and a few odd ones, alone and at either end of every id
FIXED = [chr(k) for k in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']


def gen_cases():
    r = random.Random(args.seed)
    ids = table_ids()
    names = ids + INHERITED + ODD
    for s in ids:
        names += near(s, r)
    cases = [{'p': 'N'}, {'p': 'G'}, {'p': 'A', 'runs': 'Screen'}, {'p': 'A', 'runs': 'Main'},
             {'p': 'M', 'mode': 'Local'}, {'p': 'M', 'mode': 'Remote'}]
    cases += [{'p': 'T', 'i': i} for i in range(len(ids))]
    cases += [{'p': 'I', 'name': hx(n)} for n in names]
    alpha = 'abcdefghijklmnopqrstuvwxyz-._ ' + 'AZ09é😀'
    pool = ids + INHERITED
    for _ in range(args.random):
        k = r.random()
        if k < 0.4:
            n = r.choice(pool)
            if r.random() < 0.7:
                n = r.choice(near(n, r))
        elif k < 0.7:
            n = r.choice(pool) + r.choice(pool) if r.random() < 0.5 else r.choice(pool)[:r.randint(0, 6)]
        else:
            n = ''.join(r.choice(alpha) for _ in range(r.randint(0, 30)))
        cases.append({'p': 'I', 'name': hx(n)})
    fixed = [''] + FIXED + [t for s in ids for ch in FIXED for t in (s + ch, ch + s)]
    cases += [{'p': 'I', 'name': hx(n)} for n in fixed]
    print(f'fixed cases: {len(fixed)}')
    return cases


def harness_line(cs):
    p = cs['p']
    return {'N': 'N', 'G': 'G'}.get(p) or f"{p} {cs.get('i', cs.get('name', cs.get('runs', cs.get('mode'))))}"


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = 'impl Text for sol::pruv_owned::PruvText { fn text(&self) -> &[u8] { self.as_slice() } }'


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
        extra, err = g.build_llvm_objects(sol['ll'], 'cmdtable', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if extra else ''))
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
    rows = p.stdout.split('\n')[:-1]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    by_p = {}
    found = 0
    for cs, row in zip(cases, rows):
        by_p[cs['p']] = by_p.get(cs['p'], 0) + 1
        found += cs['p'] == 'I' and row != 'None'
    print(f'judge: {len(cases)} cases {by_p}; lookups found {found}, unknown {by_p["I"] - found}; {p.stderr.strip()}')
    return cases, rows


def compare(exe, cases, rows, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-800:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, row, line in zip(cases, rows, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != row:
                diffs.append((lane, cs, row, res[lane]))
    return diffs, None


def run_cases(cases, rows):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, rows)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, _, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for lane, cs, row, got in diffs[:10]:
            print('  DIFF', lane, harness_line(cs)[:60], 'want', row[:120], 'got', got[:120])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
# (name, fn, edit): the edit changes the text of that one fn of root.pruv
def swap(old, new):
    def edit(block):
        assert block.count(old) == 1, (old, block.count(old))
        return block.replace(old, new)
    return edit


def resub(pattern, new):
    def edit(block):
        out, n = re.subn(pattern, new, block)
        assert n == 1, (pattern, n)
        return out
    return edit


def flip(k):
    """element k of the fn's [bool; N] table"""
    def edit(block):
        head, rest = block.split('= [\n', 1)
        body, tail = rest.split('\n  ];', 1)
        words = list(re.finditer(r'\b(true|false)\b', body))
        w = words[k]
        body = body[:w.start()] + ('false' if w.group() == 'true' else 'true') + body[w.end():]
        return head + '= [\n' + body + '\n  ];' + tail
    return edit


def old_row(block):
    """tool-ask-auto kept as a row: it sits before notify-os-on again and later ids move up"""
    block = resub(r'"notify-os-on",', '"tool-ask-auto", "notify-os-on",')(block)
    last = re.findall(r'"[^"]*"', block.split('= [', 1)[1].split('];', 1)[0])[-1]
    head, tail = block.split('];', 1)
    k = head.rindex(last)
    return head[:k] + head[k + len(last):].lstrip(',') + '];' + tail


MUTANTS = [
    ('count_179', 'command_count', swap('ensures result == 180\n{\n  return 180;', 'ensures result == 179\n{\n  return 179;')),
    ('group_name', 'group_name', swap('"settings"', '"setting"')),
    ('id_entry', 'command_id', swap('ids[i]', 'ids[179 - i]')),
    ('index_skip_last', 'command_index', swap('while i < 180', 'while i < 179')),
    ('index_next', 'command_index', swap('Some(i)', 'Some(i / 2)')),
    ('group_first', 'command_group', swap('if i < 31', 'if i < 30')),
    ('runs_29', 'command_runs', flip(29)),
    ('web_first', 'command_web', flip(0)),
    ('ai_first', 'command_ai', swap('return Ai::View;', 'return Ai::Closed;')),
    ('hidden_first', 'command_guest_hidden', swap('return i == 28;', 'return i == 0;')),
    ('run_by_none', 'commands_run_by', swap('while i < 180', 'while i < 0')),
    ('dedup_off', 'add_new', swap('== c {', '== c + 1000 {')),
    ('walk_skip_low', 'walk', swap('if c >= 0 {', 'if c >= 5 {')),
    ('menu_mode', 'menu_command_ids', swap('mode == Mode::Local', 'mode == Mode::Remote')),
    ('menu_order', 'menu_command_ids', swap('found = walk(file, move found);\n  found = walk(edit, move found);',
                                            'found = walk(edit, move found);\n  found = walk(file, move found);')),
    ('old_row_tool_ask', 'command_index', old_row),
    ('old_ask_ai_closed', 'command_ai', resub(r'\b47 \| ', '')),
    ('old_pane_set_owner', 'command_key_owner_renderer', flip(82)),
    ('old_pane_set_web', 'command_web', flip(82)),
    ('no_pane_set_sub', 'menu_command_ids', resub(r',\s*'.join(str(k) for k in range(82, 91)), ', '.join(['-1'] * 9))),
]


def mutate(src, fn, edit):
    m = re.search(r'^(?:pub )?fn %s\(.*?^}\n' % fn, src, re.M | re.S)
    block = edit(m.group())
    assert block != m.group(), fn
    return src[:m.start()] + block + src[m.end():]


def run_mutants(cases, rows):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    sel = MUTANTS
    if args.mutants:
        a, b = args.mutants.split(':')
        sel = MUTANTS[int(a or 0):int(b) if b else None]
    for name, fn, edit in sel:
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(mutate(src, fn, edit))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, rows, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
RSS_WRAPPER = ('import resource,subprocess,sys; c=subprocess.run(sys.argv[1:]); '
               'print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); sys.exit(c.returncode)')


def run_perf():
    scale = 1 if sys.platform == 'darwin' else 1024
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'rs/{backend} perf (smoke; {args.rounds} alternating process pairs; time = ns per round; ratio = Pruv / hand)')
        for cell in args.cells.split(','):
            name, size = cell.split('-')
            got = {'hand': [], 'pruv': []}
            for r in range(args.rounds):
                for lane in ('hand', 'pruv') if r % 2 == 0 else ('pruv', 'hand'):
                    p = subprocess.run([sys.executable, '-c', RSS_WRAPPER, str(exe), 'perf', lane, name, size],
                                       capture_output=True, text=True, timeout=3600, check=True)
                    ns, allocs, peak, check = map(int, p.stdout.split())
                    got[lane].append((ns, allocs, peak, int(p.stderr.split()[-1]) * scale, check))
            h, s = got['hand'], got['pruv']
            ratios = [b[0] / max(a[0], 1) for a, b in zip(h, s)]
            ns = [statistics.median(x[0] for x in v) for v in (h, s)]
            rss = [statistics.median(x[3] for x in v) for v in (h, s)]
            same = {x[4] for x in h} == {x[4] for x in s}
            print(f'  {cell:<8} hand {ns[0]:.0f} pruv {ns[1]:.0f} ratio {statistics.median(ratios):.3f} '
                  f'({min(ratios):.3f}-{max(ratios):.3f}); allocs {h[0][1]}/{s[0][1]} peak {h[0][2]}/{s[0][2]}; '
                  f'max RSS ratio {rss[1] / rss[0]:.3f} ({rss[0]:.0f}/{rss[1]:.0f}){"" if same else "  CHECK MISMATCH"}',
                  flush=True)


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {[(a, b) for a, b in zip(pv, hd) if a != b][:5]}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, rows = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, rows)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, rows)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)

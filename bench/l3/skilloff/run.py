"""LMAP-VG differential cases, mutation checks, and performance smoke (Lair src/backend/lair-custom-skills.ts)."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import shutil
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = 'afb593333'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
SKILLS = 'src/backend/lair-custom-skills.ts'
ACCOUNTS = 'src/backend/accounts.ts'
RANGES = [
    (SKILLS, 43, 43, 'a34d339a5ec7d641ba7cc56f90d21fd53a8aebeaed063794bffc2aed8723080a'),
    (SKILLS, 531, 538, '25a513ea59aa22180f0c39dbf088502f280a74f623c680ed4a03c0b23e886141'),
    (SKILLS, 601, 665, '43cb9ad295c05d3e2c88b5470d0ab791eb71be41977afe1b4207fa09dcd54df5'),
    (ACCOUNTS, 10, 10, '45be5b8c7109f11ad7c91c90c310440f0637188edd99e4cd82e355df9de41af1'),
    (ACCOUNTS, 13, 13, 'fb363bae53fb067cd90838aad0e0259b59430a5b64700f6f643f64c31e2608a6'),
]
PREFIX = "import { basename, dirname, resolve } from 'node:path';"
EXPORTS = 'export { handledAccountCopies };'
PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/skilloff.rs'),
}


def command(argv, **kwargs):
    result = subprocess.run([str(arg) for arg in argv], text=True, encoding='utf-8',
                            capture_output=True, timeout=1200, **kwargs)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} exit {result.returncode}\n{result.stdout[-2000:]}{result.stderr[-2000:]}')
    return result


def source(copy, path):
    if copy:
        return (copy / path).read_text(encoding='utf-8')
    if not LAIR.is_dir():
        raise RuntimeError(f'Lair checkout missing at {LAIR}. Pass --lair-copy DIR with {path} from {COMMIT}.')
    return command(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}']).stdout


def oracle(work, copy):
    files = {path: source(copy, path).split('\n') for path in (SKILLS, ACCOUNTS)}

    def block(path, first, last, digest):
        text = '\n'.join(files[path][first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{path}:{first}-{last} differs from Lair {COMMIT}')
        return text

    blocks = [PREFIX] + [block(*r) for r in RANGES] + [EXPORTS]
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


# ---- case generation
RUN = '/w/run'
# Absolute, normalised project paths: in the run folder (same, a parent) or not (siblings, a prefix trap, a child).
PROJECTS = ['/w/run', '/w', '/w/run2', '/w/other', '/x', '/w/run/sub', '/', '/w/r']
DESTS = ['/home/u/.claude/skills/a', '/h/skills/x', '/skills/x', '/x', '/', '//', '//x', '///x/y', 'x', 'x/y', 'x/y/z',
         '', '/a/b/', '/a//b//', '/한/스킬/폴더', '.', '..', '/a/./b', 'a//', '//a/b', '/a/b/c/d', '/😀/s/k']
VALID = ['acc_' + format(k * 0x1111111111111 + 0xabc, '016x')[-16:] for k in range(6)]
INVALID = ['acc_ABCDEF0123456789', 'acc_0123', 'x', 'acc_0123456789abcdeg', 'accX0123456789abcdef', ' acc_0123456789abcdef']
NAMES = ['skill-a', 'skill-b', 'skill-c', '', '한글', 'a|b', 'skill-a ']


def in_run(project, run):
    return run is not None and project is not None and (run.startswith(project + '/') or project == run)


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def record(i, global_=None):
        accounts = rng.sample(VALID + INVALID, rng.choice([0, 0, 1, 2, 3, 5]))
        has_project = rng.random() < 0.8
        return {
            'id': rng.choice([f'r{i}', f'r{i}', 'dup', 'id|x', '아이디', '']),
            'folder': rng.choice(['skill', 'my.skill', 'a-b_c', '폴더']),
            'claude': rng.choice(DESTS) if rng.random() < 0.85 else None,
            'enabled': rng.random() < 0.35,
            'global': rng.random() < 0.5 if global_ is None else global_,
            'codex': rng.random() < 0.6,
            'project': rng.choice(PROJECTS) if has_project else None,
            'blank': not has_project and rng.random() < 0.5,
            'key': rng.choice(NAMES + [None, None]),
            'cpath': rng.choice(['/c/a/SKILL.md', '/c/b', '', None]),
            'copies': [[a, rng.choice(DESTS)] for a in accounts],
            'empty_copies': rng.random() < 0.2,
        }

    def names_for(recs):
        if rng.random() < 0.15:
            return None
        dests = [r['claude'] for r in recs if r['claude'] is not None] + [d for r in recs for _, d in r['copies']]
        pool = dests + rng.sample(DESTS, 3)
        return [[rng.choice(pool), rng.choice(NAMES)] for _ in range(rng.randrange(0, 2 * len(pool) + 2))]

    def add(op, recs, **fields):
        cases.append({'op': op, 'recs': recs, **fields})

    def pick_account():
        return rng.choice(VALID + VALID + INVALID + [''])

    # fixed: one record per flag combination, each op and option shape
    for enabled in (False, True):
        for global_ in (False, True):
            for claude in (None, '/h/a/skills/s'):
                for project in (None, '/w/run', '/w', '/w/run2'):
                    for key in (None, '', 'k'):
                        r = {'id': 'r0', 'folder': 'f', 'claude': claude, 'enabled': enabled, 'global': global_,
                             'codex': True, 'project': project, 'blank': project is None, 'key': key, 'cpath': '/c',
                             'copies': [[VALID[0], '/h/b/skills/s'], [VALID[1], '/h/c/skills/s'], [INVALID[0], '/h/d/skills/s']],
                             'empty_copies': False}
                        names = [['/h/a/skills/s', 'cur'], ['/h/b/skills/s', 'k'], ['/h/c/skills/s', 'other']]
                        for account in (VALID[0], VALID[1], VALID[2], INVALID[0], ''):
                            add('P', [r], account=account, handled=[f'r0|{VALID[2]}'])
                        for scoped in (False, True):
                            for run in (None, RUN):
                                for account in (None, '', VALID[0], VALID[1], INVALID[0]):
                                    add('T', [r], scoped=scoped, run=run, account=account)
                        for run in (None, RUN):
                            for engine in (None, 'claude', 'codex'):
                                for account in (None, VALID[0], VALID[1], INVALID[0]):
                                    add('K', [r], run=run, engine=engine, account=account, names=names)
                            add('K', [r], run=run, engine=None, account=VALID[0], names=None)
    # dirname of every dest shape (global, unscoped: every copy)
    for dest in DESTS:
        r = {'id': 'g', 'folder': 'f', 'claude': dest, 'enabled': False, 'global': True, 'codex': False, 'project': None,
             'blank': False, 'key': None, 'cpath': None, 'copies': [[VALID[0], dest + '/z'], [INVALID[1], 'q' + dest]],
             'empty_copies': False}
        add('T', [r], scoped=False, run=None, account=None)
    # dedupe: stored keys, names of the home copy and the account copy, repeats across records
    dd = [{'id': f'r{i}', 'folder': 'f', 'claude': f'/h/{i}/skills/s', 'enabled': False, 'global': i % 2 == 0, 'codex': False,
           'project': RUN, 'blank': False, 'key': ['a', 'b', 'a', None][i], 'cpath': None,
           'copies': [[VALID[0], f'/acc/{i}/skills/s']], 'empty_copies': False} for i in range(4)]
    for names in ([['/h/0/skills/s', 'a'], ['/acc/0/skills/s', 'b'], ['/h/1/skills/s', 'c'], ['/h/3/skills/s', 'c']],
                  [['/h/0/skills/s', 'x'], ['/h/0/skills/s', 'y'], ['/acc/2/skills/s', 'y'], ['/h/2/skills/s', 'y']],
                  [['/acc/0/skills/s', ''], ['/h/0/skills/s', ''], ['/h/1/skills/s', 'b']]):
        for account in (None, VALID[0], VALID[1]):
            add('K', dd, run=RUN, engine=None, account=account, names=names)
    # handled keys
    for handled in ([], ['r0|' + VALID[0]], ['r0|' + VALID[1], 'r2|' + VALID[1]], ['r0', '|' + VALID[1], 'r0|' + VALID[1] + ' ']):
        for account in (VALID[0], VALID[1], ''):
            add('P', dd, account=account, handled=handled)
    fixed = len(cases)
    for _ in range(count):
        n = rng.choice([0, 1, 2, 3, 5, 8])
        recs = [record(i) for i in range(n)]
        op = rng.choice('PTK')
        if op == 'P':
            account = pick_account()
            pool = [f"{r['id']}|{a}" for r in recs for a in VALID[:3] + [account]] + ['x|y', account, '|' + account]
            handled = [rng.choice(pool) for _ in range(rng.randrange(0, 6))]
            add('P', recs, account=account, handled=handled)
        elif op == 'T':
            scoped = rng.random() < 0.7
            run = RUN if rng.random() < 0.8 else None
            account = rng.choice([None, pick_account()])
            add('T', recs, scoped=scoped, run=run, account=account)
        else:
            run = RUN if rng.random() < 0.8 else None
            engine = rng.choice([None, 'claude', 'codex'])
            account = rng.choice([None, None] + VALID + INVALID[:3] + [rng.choice(VALID)])
            add('K', recs, run=run, engine=engine, account=account, names=names_for(recs))
    return cases, fixed


def harness_line(case):
    def text(value):
        return value.encode().hex() or '-'

    def opt(value):
        return '~' if value is None else text(value)

    # T: in_run needs scope.runDir (none -> false). K: in_run is taken against Lair's runReal =
    # resolve(runProjectPath ?? ''), the host cwd when there is no run folder (RUN stands in for it), so `run_set`
    # alone carries the skip. P ignores it.
    run = case.get('run') if case['op'] == 'T' else (case['run'] or RUN) if case['op'] == 'K' else None
    fields = [case['op'], len(case['recs'])]
    for r in case['recs']:
        project = r['project'] or None
        fields += [text(r['id']), text(r['folder']), opt(r['claude']), int(r['enabled']), int(r['global']), int(r['codex']),
                   opt(project), int(in_run(project, run)), opt(r['key']), opt(r['cpath']), len(r['copies'])]
        for account, dest in r['copies']:
            fields += [text(account), text(dest)]
    if case['op'] == 'P':
        fields += [text(case['account']), len(case['handled']), *map(text, case['handled'])]
    elif case['op'] == 'T':
        fields += [int(case['scoped']), opt(case['account'])]
    else:
        pairs = case['names'] or []
        fields += [int(case['run'] is not None), case['engine'] or '-', opt(case['account']), len(pairs)]
        for dest, name in pairs:
            fields += [text(dest), text(name)]
    return ' '.join(map(str, fields)) + '\n'


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    expected = command(['node', HERE / 'judge.mjs', pinned, data]).stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'Node produced {len(expected)} answers for {len(cases)} cases')
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}', flush=True)
    return cases, expected, [harness_line(case) for case in cases]


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(work, name, g2, piece, backend=None, root_path=None):
    spec = PIECES[piece]
    dest = work / f'{name}_{piece}'
    dest.mkdir()
    root_path = root_path or HERE / spec['root']
    extra = ['--cfg', 'lane_hand']
    solution = HERE / spec['hand']
    if backend:
        result = g2.compile_pruv('rs', str(root_path), str(dest), backend, [
            '--manifest', str(root_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        extra = []
        if backend == 'llvm':
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto
            extra = llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g2.RUSTC)
            extra += ['--cfg', 'lane_llvm']
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / spec['harness']).read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', '--check-cfg', 'cfg(lane_hand,lane_llvm)', harness, '-o', runner, *extra])
    return runner, None


def compare(exes, name, judged):
    cases, expected, wire = judged
    answers = [None] * len(cases)
    for piece, exe in exes.items():
        out = command([exe, 'cases'], input=''.join(wire)).stdout.splitlines()
        if len(out) != len(cases):
            raise RuntimeError(f'{name}/{piece}: {len(out)} output lines for {len(cases)} cases')
        answers = out
    errors = [(i, case, want, got) for i, (case, want, got) in enumerate(zip(cases, expected, answers)) if got != want]
    for i, case, want, got in errors[:3]:
        at = next((k for k, (x, y) in enumerate(zip(want, got)) if x != y), min(len(want), len(got)))
        print(f'{name} case {i} {repr(case)[:400]}: from {at}: expected ...{want[max(0, at - 20):at + 120]!r}, '
              f'got ...{got[max(0, at - 20):at + 120]!r}')
    print(f'{name}: {len(cases)} cases, {len(errors)} differences', flush=True)
    return bool(errors)



MUTANTS = [
    ('hex_digit_hi', 'root', '(c >= 48 && c <= 57) || (c >= 97 && c <= 102);', '(c >= 48 && c <= 56) || (c >= 97 && c <= 102);'),
    ('id_len', 'root', '  if len(value) != 20 {', '  if len(value) != 19 {'),
    ('id_prefix', 'root', 'value[3] != 95 {', 'value[3] != 96 {'),
    ('id_loop_end', 'root', '  while k < 20\n', '  while k < 19\n'),
    ('copy_hi_clamp', 'root', '  let mut hi: usize = r.copy_hi;\n  if hi > len(copies) {\n    hi = len(copies);\n  }\n  let mut c: usize = r.copy_lo;\n  while c < hi\n    invariant hi <= len(copies)\n    decreases hi - c\n  {\n    let item: ref Copy = vec_get::<Copy>(copies, c);\n    if',
     '  let mut hi: usize = r.copy_hi;\n  if hi > len(copies) {\n    hi = len(copies);\n  }\n  let mut c: usize = r.copy_lo + 1;\n  while c < hi\n    invariant hi <= len(copies)\n    decreases hi - c\n  {\n    let item: ref Copy = vec_get::<Copy>(copies, c);\n    if'),
    ('copy_found', 'root', '      return i64(c);', '      return -1;'),
    ('acct_global', 'root', '  if !r.global {\n    return -1;', '  if r.global && false {\n    return -1;'),
    ('acct_valid', 'root', 'if len(a) > 0 && valid_account_id(a) {', 'if len(a) > 0 {'),
    ('pend_global', 'root', 'if r.global && has_claude && copy_of', 'if has_claude && copy_of'),
    ('pend_claude', 'root', 'if r.global && has_claude && copy_of', 'if r.global && copy_of'),
    ('pend_copy', 'root', 'copy_of(r, copies, account) < 0 &&', 'copy_of(r, copies, account) < 1 &&'),
    ('pend_sep', 'root', 'key = string_push_str(move key, "|");', 'key = string_push_str(move key, ":");'),
    ('pend_reset', 'root', '      key = string_truncate(move key, 0);\n', ''),
    ('pend_handled', 'root', 'if !set_contains::<ref str>(seen, key) {', 'if true {'),
    ('pend_handled_first', 'root', 'let mut h: usize = 0;', 'let mut h: usize = 1;'),
    ('dir_empty', 'root', '  if n == 0 {\n    return -1;', '  if n == 0 {\n    return 1;'),
    ('dir_trail', 'root', '      if !matched {', '      if true {'),
    ('dir_root_only', 'root', '    if root {\n      return 1;', '    if root {\n      return -1;'),
    ('dir_double', 'root', '  if root && end == 1 {\n    return 2;', '  if root && end == 1 {\n    return 1;'),
    ('dir_walk_first', 'root', '  while i >= 1\n', '  while i >= 2\n'),
    ('grand_once', 'root', '  let f: i64 = dir_end(dest, usize(e));', '  let f: i64 = e;'),
    ('grand_dot', 'root', '  if f < 0 {\n    return string_from(".");', '  if f < 0 {\n    return string_from("");'),
    ('target_root', 'root', 'root: string_from(project), folder', 'root: string_from(dest), folder'),
    ('target_folder', 'root', 'Target { dest: string_from(dest), root: grand_dir(dest), folder: string_from(folder) }',
     'Target { dest: string_from(dest), root: grand_dir(dest), folder: string_from(dest) }'),
    ('tgt_enabled', 'root', 'let keep: bool = !r.enabled && (r.global || (has_project && (!scoped || r.in_run)));',
     'let keep: bool = (r.global || (has_project && (!scoped || r.in_run)));'),
    ('tgt_project', 'root', '(r.global || (has_project && (!scoped', '(r.global || ((!scoped'),
    ('tgt_scope', 'root', '(!scoped || r.in_run)', '(r.in_run)'),
    ('tgt_account', 'root', '              if c >= 0 {\n                let item', '              if c >= 1 {\n                let item'),
    ('tgt_all_copies', 'root', '                out = push_target(move out, item.dest, true, "", r.folder);\n                c = c + 1;',
     '                c = c + 1;'),
    ('tgt_global_copies', 'root', '          if r.global {\n            if scoped {', '          if true {\n            if scoped {'),
    ('name_empty', 'root', '&& len(vec_get::<String>(name_key, usize(k))) > 0 {', '&& len(vec_get::<String>(name_key, usize(k))) >= 0 {'),
    ('name_dedupe', 'root', '        if !found {', '        if true {'),
    ('names_index', 'root', 'vec_get::<String>(name_dest, k), i64(k));', 'vec_get::<String>(name_dest, k), i64(0));'),
    ('names_last_dropped', 'root', '  if len(name_key) < n {\n    n = len(name_key);\n  }', '  if len(name_key) < n {\n    n = len(name_key);\n  }\n  if n > 0 {\n    n = n - 1;\n  }'),
    ('eng_codex', 'root', 'if e == Engine::Codex { want_claude = false; }', 'if e == Engine::Claude { want_claude = false; }'),
    ('eng_claude', 'root', 'if e == Engine::Claude { want_codex = false; }', 'if e == Engine::Codex { want_codex = false; }'),
    ('key_enabled', 'root', 'let keep: bool = !r.enabled && (r.global || (run_set', 'let keep: bool = (r.global || (run_set'),
    ('key_run_set', 'root', '(run_set && has_project && r.in_run)', '(has_project && r.in_run)'),
    ('key_in_run', 'root', '(run_set && has_project && r.in_run)', '(run_set && has_project)'),
    ('key_global', 'root', 'let keep: bool = !r.enabled && (r.global || (run_set', 'let keep: bool = !r.enabled && (false || (run_set'),
    ('key_stored_empty', 'root', '                if len(key) > 0 {', '                if len(key) >= 0 {'),
    ('key_home_name', 'root', '            claude = push_name(move claude, names, name_key, dest);\n', ''),
    ('key_copy_name', 'root', '            if c >= 0 {\n              claude', '            if c >= 1 {\n              claude'),
    ('key_codex_flag', 'root', 'if want_codex && r.codex {', 'if want_codex {'),
    ('key_codex_empty', 'root', '            if len(p) > 0 {\n              codex', '            if len(p) >= 0 {\n              codex'),
]


def mutants(work, g2, judged, selected):
    failed = False
    for name, piece, before, after in MUTANTS:
        if selected and name not in selected:
            continue
        original = (HERE / PIECES[piece]['root']).read_text(encoding='utf-8')
        if original.count(before) != 1:
            raise RuntimeError(f'{name}: expected a unique mutation site')
        dest = work / ('source_' + name)
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(original.replace(before, after), encoding='utf-8')
        shutil.copyfile(HERE / PIECES[piece]['manifest'], dest / 'pruv.json')
        exe, error = build(work, 'mutant_' + name, g2, piece, 'rust', root)
        if error:
            killed = isinstance(error, list) and all(
                e.get('stage') in ('proof', 'verify') and e.get('code') not in ('timeout', 'verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
            print(f'{name}: {"killed by verifier" if killed else "build failed"} {error}', flush=True)
        else:
            killed = compare({piece: exe}, name, judged)
            print(f'{name}: {"killed by cases" if killed else "SURVIVED"}', flush=True)
        failed |= not killed
    return failed


def smoke(executables, args):
    rows = {lane: {} for lane in executables}
    rss = {lane: [] for lane in executables}
    linux = sys.platform.startswith('linux')
    mac = sys.platform == 'darwin'
    # On macOS, use a fresh parent per measurement so RUSAGE_CHILDREN is local
    # to this lane. /usr/bin/time -l needs sysctl access on this platform.
    rss_child = ('import resource,subprocess,sys; '
                 'child=subprocess.run(sys.argv[1:]); '
                 'print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); '
                 'sys.exit(child.returncode)')
    clock = ['/usr/bin/time', '-v'] if linux else [sys.executable, '-c', rss_child] if mac else []
    lanes = list(executables)
    for repetition in range(args.k):
        for lane in (lanes if repetition % 2 == 0 else lanes[::-1]):
            peak = 0
            for exe in executables[lane].values():
                result = command([*clock, exe, 'smoke', args.rounds])
                for line in result.stdout.splitlines():
                    row = json.loads(line)
                    rows[lane].setdefault(row['cell'], []).append(row)
                if clock:
                    pattern = r'Maximum resident set size \(kbytes\):\s+(\d+)' if linux else r'(?m)^(\d+)$'
                    match = re.search(pattern, result.stderr)
                    if not match:
                        raise RuntimeError(f'{lane}: max RSS was unavailable')
                    peak = max(peak, int(match[1]) * (1024 if linux else 1))
            rss[lane].append(peak)

    def metrics(lane, cell):
        reps = rows[lane][cell]
        if len(reps) != args.k or len({rep['check'] for rep in reps}) != 1:
            raise RuntimeError(f'{lane}: incomplete or inconsistent {cell} results')
        return (statistics.median(rep['ns'] for rep in reps), statistics.median(rep['allocs'] for rep in reps),
                statistics.median(rep['heap'] for rep in reps), reps[0]['check'])

    if any(set(cells) != set(rows['hand']) for cells in rows.values()) or not rows['hand']:
        raise RuntimeError('missing or inconsistent smoke cells')
    print(f'Smoke K={args.k}, {args.rounds} rounds per process. Time ns / allocs / peak live heap B per round.')
    failed = False
    for cell in rows['hand']:
        hand = metrics('hand', cell)
        columns = [f'{cell:<20} hand={hand[0]:.0f}/{hand[1]:.0f}/{hand[2]:.0f}']
        for lane in lanes[1:]:
            ns, allocations, heap, check = metrics(lane, cell)
            columns.append(f'{lane}={ns:.0f}/{allocations:.0f}/{heap:.0f} ({ns/max(hand[0], 1):.3f}x)'
                           + (' GAP' if ns / max(hand[0], 1) > 1.0 else ''))
            if check != hand[3]:
                columns.append('CHECK MISMATCH')
                failed = True
        print('  '.join(columns))
    if clock:
        base = max(rss['hand'])
        print(f'Max RSS B  hand={base}  ' + '  '.join(
            f'{lane}={max(rss[lane])} ({max(rss[lane])/max(base, 1):.3f}x)' for lane in lanes[1:]))
    else:
        print('Max RSS unavailable on this platform')
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    mode.add_argument('--smoke', action='store_true', help='run only performance cells')
    parser.add_argument('--lair-copy', type=Path, help=f'Lair source folder at {COMMIT}')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=10000)
    parser.add_argument('--k', type=int, default=3)
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--mutant', action='append', choices=[row[0] for row in MUTANTS])
    args = parser.parse_args()
    if args.random < 0 or args.k < 1 or args.rounds < 1:
        parser.error('--random must be nonnegative and --k/--rounds positive')
    run_cases = args.only in (None, 'cases') and not args.smoke
    run_mutants = args.only in (None, 'mutants') and not args.smoke
    run_perf = args.smoke or args.only in (None, 'perf')
    with TemporaryDirectory(dir=HERE, prefix='.skilloff-') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        judged = judge(work, args) if run_cases or run_mutants else None
        executables = {}
        failed = False
        if run_cases or run_perf:
            g2 = load_module('g2', REPO / 'bench/g2/run.py')
            executables['hand'] = {piece: build(work, 'hand', g2, piece)[0] for piece in PIECES}
            if run_cases:
                failed |= compare(executables['hand'], 'hand', judged)
        common = load_module('common', HERE.parent / 'supervisor/common.py')
        g2, _ = common.configure(work)
        g2.RUSTC = os.environ.get('RUSTC') or g2.RUSTC
        for _, backend in common.PAIRS:
            if backend == 'llvm' and not (run_cases or run_perf):
                continue
            lane = 'rs/' + backend
            try:
                built = {}
                for piece in PIECES:
                    exe, error = build(work, backend, g2, piece, backend)
                    if error:
                        print(f'{lane}/{piece}: compile/verify failed {error}', flush=True)
                        failed = True
                        break
                    built[piece] = exe
                else:
                    executables[lane] = built
                    if run_cases or (run_mutants and backend == 'rust'):
                        failed |= compare(built, lane, judged)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{lane}: {error}', file=sys.stderr, flush=True)
                failed = True
        if run_mutants and 'rs/rust' in executables and not failed:
            failed |= mutants(work, g2, judged, args.mutant)
        if run_perf and executables:
            failed |= smoke(executables, args)
        return int(failed)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))

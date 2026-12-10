"""LMAP-ER runner: generated cases (boundaries + random) judged by Node on the exact Lair lines of
src/backend/app-action-catalog.ts at 5ee126a9 (as written and with the README KD rules), hand Rust and Pruv compared on
rs/rust and rs/llvm; mutants of root.pruv; the structure check against hand; the smoke perf cells.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '5ee126a9'
SRC = 'src/backend/app-action-catalog.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=7)
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT = HERE / 'root.pruv'


# ---------------------------------------------------------------- lair copy + cut check (LMAP-O)
def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    (dst / 'src/backend').mkdir(parents=True)
    if args.lair_copy:
        text = (Path(args.lair_copy) / SRC).read_text()
    else:
        text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SRC}'], capture_output=True, text=True,
                              check=True).stdout
    (dst / SRC).write_text(text)
    return dst


def check_cuts(lair):
    """every piece the judge runs is a run of whole lines of the Lair copy."""
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), '-', '--print-cuts'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    lines = (lair / SRC).read_text().split('\n')
    pieces = json.loads(p.stdout)
    for piece in pieces:
        pl = piece.split('\n')
        ok = any(lines[i:i + len(pl)] == pl for i in range(len(lines) - len(pl) + 1))
        assert ok, piece[:120]
    print(f'cuts: {len(pieces)} pieces, each a run of lines of {SRC} at {LAIR_COMMIT}')


# ---------------------------------------------------------------- cases
CHANNELS = ['request', 'changes', 'bridge', 'project-files', 'common-memory', 'memory', 'common-rules', 'project-rules',
            'comments', 'coedit', 'notes', 'boards', 'history', 'app', 'screen']
ODD_CH = ['zzz', '', 'Request', 'toString']
VIEW = ['list', 'read', 'get', 'search', 'tree', 'locate', 'find', 'status', 'preview', 'quick', 'open']
KINDS = VIEW + [v + 'x' for v in VIEW] + ['lis', 're', 'ge', 'Xlist', 'opener', 'search-files', 'searchSessions',
         'sessionTurns', 'sessionturns', 'check-ignored', 'scripts', 'exists', 'exist', 'script', 'write', 'save', '',
         'toString', 'constructor', '__proto__', 'hasOwnProperty', '목록']
WORLD_KINDS = ['list', 'write', 'save', 'searchSessions', 'read', 'toString', 'note-save', 'status']


def world(r):
    w = {}
    for ch in ('request', 'comments', 'coedit'):
        t = {}
        for k in r.sample(WORLD_KINDS, r.randint(0, 5)):
            v = r.choice(['view', 'change', 'admin'])
            t[k] = {'access': v} if ch == 'request' else v
        w[ch] = t
    for ch in ('notes', 'boards', 'history', 'app'):
        w[ch] = {f'lair:{k}': r.choice(['view', 'change']) for k in r.sample(WORLD_KINDS, r.randint(0, 5))}
    return w


def g_index(r):
    pool = ['a.b', 'a.c', 'request.list', 'x', '', '한.글', 'A.B', 'toString', 'a.b ']
    names = [r.choice(pool) for _ in range(r.choice([0, 1, 2, 3, 5, 8]))]
    return {'k': 'I', 'v': {'names': names, 'name': r.choice(pool + ['missing'])}}


def g_summary(r):
    def opt():
        x = r.random()
        return None if x < 0.25 else '' if x < 0.4 else 'text' if x < 0.75 else 'MISSING'
    v = {'name': r.choice(['request.list', 'app.x', '']), 'lang': r.choice(['ko', 'en', 'ja'])}
    for k in 'deo':
        x = opt()
        if x != 'MISSING':
            v[k] = x
    return {'k': 'S', 'v': v}


def g_base(r, ch=None, kind=None):
    return {'k': 'B', 'w': world(r), 'v': {'channel': ch if ch is not None else r.choice(CHANNELS + ODD_CH),
                                            'kind': kind if kind is not None else r.choice(KINDS + WORLD_KINDS)}}


def g_grade(r):
    v = {'name': r.choice(['screen.view-open', 'request.list', 'abc', 'x' * 7]), 'channel': r.choice(CHANNELS + ['screen'] * 4 + ODD_CH),
         'kind': r.choice(KINDS + WORLD_KINDS)}
    x = r.random()
    if x < 0.85:
        v['ai'] = r.choice(['view', 'setting', 'read', 'change', 'closed', '', 'View', 'low', None, 5, True])
    return {'k': 'G', 'w': world(r), 'v': v}


ONAMES = ['screen.view-open', 'screen.', 'request.task-dry-run', 'request.task-dry', 'request.account-reset-credit',
          'history.remove-unused-files', 'history.other', 'app.capture-shortcut-set', 'app.set-close-behavior',
          'app.link-handler-set', 'app.records-import', 'app.remove-restore-leftover', 'app.remote-device-rename',
          'app.remote-device-view-only', 'app.remote-device-revoke', 'app.remote-screen-off', 'app.remote-screen-kick',
          'app.remote-host-rename', 'app.remote-tailscale-serve', 'app.remote-device-revoke-all', 'app.remote-device',
          'coedit.push', 'coedit.save', 'coedit.reload', 'project-rules.write', 'memory.write', 'memory.forget',
          'common-rules.save', 'common-rules.resolve', 'project-files.trash', 'project-files.rename', 'project-files.x',
          'boards.board-move', 'boards.board-attach', 'boards.x', 'changes.commit', 'notes.note-save', 'Screen.x', '']
OWORDS = ['done', 'applied', 'nothing', 'cleaned', 'undone', 'discarded', 'merged', 'synced', 'rechecked', 'written',
          'trashed', 'updated', 'pass', 'scheduled', 'pending', 'accepted', 'blocked', 'stale', 'skipped', 'held',
          'refused', 'conflict', 'sync-conflict', 'partial', 'recovery-needed', 'failed', 'fail', 'rolled-back', 'unknown',
          'reset', 'nothingToReset', 'noCredit', 'alreadyRedeemed', 'unsupported', 'busy', 'unavailable', 'Done', '',
          'other', 'started']
CODES = ['hidden', 'blocked', 'target-not-visible', 'not-ready', 'no-window', 'remote-denied', 'closed', 'unconfirmed',
         'failed', '', 'Hidden']
NAN = '__NaN__'


def num(r):
    return r.choice([0, 1, 2, -1, 0.5, -0.5, NAN, '3', None, True])


def lst(r):
    return r.choice([[], [1], [1, 2], 'x', None, {}, {'a': 1}])


def g_outcome(r):
    x = r.random()
    if x < 0.04:
        return {'k': 'O', 'v': {'name': r.choice(ONAMES), 'result': r.choice([None, 1, 'done', [], [{'outcome': 'failed'}], True])}}
    rec = {}
    def maybe(key, gen, p=0.3):
        if r.random() < p:
            rec[key] = gen()
    maybe('ok', lambda: r.choice([False, True, 0, None]), 0.25)
    maybe('code', lambda: r.choice(CODES + [3, None]), 0.5)
    maybe('status', lambda: r.choice(['started', 'accepted', 'done', '', 1]), 0.4)
    maybe('partial', lambda: r.choice([True, False, 1, 'true']), 0.3)
    maybe('error', lambda: r.choice(['', 'boom', None, False, True, 0, {'m': 1}, []]), 0.3)
    maybe('enabled', lambda: r.choice([True, False, 1]))
    maybe('registered', lambda: r.choice([True, False, 0]))
    maybe('record', lambda: r.choice([{'enabled': True, 'registered': False}, {'enabled': True}, {'registered': False},
                                      {'enabled': 1, 'registered': False}, 'x', None]), 0.2)
    maybe('supported', lambda: r.choice([True, False, None]))
    maybe('isDefault', lambda: r.choice([True, False, 0]))
    maybe('failedCount', lambda: num(r))
    maybe('failed', lambda: lst(r))
    maybe('removed', lambda: num(r))
    maybe('imported', lambda: num(r))
    maybe('accepted', lambda: r.choice([True, False, None]))
    maybe('conflict', lambda: r.choice([True, False, None, 0, 'x', {}]))
    maybe('consent', lambda: r.choice([[], ['a'], 'x', None]))
    maybe('results', lambda: r.choice([[], [{'action': 'skipped'}], [{'action': 'same'}, {'action': 'drift'}], [None, 'x'],
                                       [{'action': 'written'}, {}], [{'action': 3}], 'x', {'action': 'drift'}]), 0.25)
    maybe('trashed', lambda: r.choice([True, False, None, 1]))
    maybe('trash', lambda: r.choice([None, {}, 'x', 0]))
    maybe('comments', lambda: r.choice([{'failed': True}, {'failed': 1}, {}, None, 'x']), 0.2)
    for a, b in (('conflictCount', 'conflicts'), ('appliedCount', 'applied'), ('skippedCount', 'skipped'), ('addedCount', 'added')):
        maybe(a, lambda: num(r), 0.35)
        maybe(b, lambda: lst(r), 0.35)
    maybe('save', lambda: r.choice([{'kind': 'conflict'}, {'kind': 'saved'}, {'kind': 1}, None, 'conflict']), 0.2)
    maybe('outcome', lambda: r.choice(OWORDS + [None, 3, {'x': 1}, 'toString', '__proto__', 'constructor',
                                                'hasOwnProperty', 'valueOf']), 0.6)
    return {'k': 'O', 'v': {'name': r.choice(ONAMES), 'result': rec}}


# findAppActions
QWORDS = ['list', 'read', 'session', 'task', 'rename', 'cancel', 'delegation', 'board', 'move', 'note', 'save', 'file',
          'trash', 'memory', 'rule', 'open', 'theme', 'a', 'e', 'set', '한글', 'ä', 'Ä', 'LIST', 'Task', 'x', 'commit']
DELIMS = [' ', ' ', ',', '.', ';', ':', '/', "'", '"', '(', ')', '\t', '\n', '·', ' ', '　', ' ',
          ' ', ' ', ' ', '﻿', ' ', ' ', '​', '¶', '-', '--', '_']


def g_query(r):
    x = r.random()
    if x < 0.08:
        return ''.join(r.choice(DELIMS[:21]) for _ in range(r.randint(0, 3)))
    parts = []
    for _ in range(r.randint(1, 4)):
        w = r.choice(QWORDS)
        y = r.random()
        if y < 0.3:
            w = w + '-' + r.choice(QWORDS)
        elif y < 0.38:
            w = '-' + w if r.random() < 0.5 else w + '-'
        elif y < 0.44:
            w = w + '-' + w
        parts.append(w)
        parts.append(r.choice(DELIMS) if r.random() < 0.4 else ' ')
    if r.random() < 0.3:
        parts.insert(0, r.choice(DELIMS))
    return ''.join(parts)


def g_entry(r, used):
    while True:
        ch = r.choice(CHANNELS + CHANNELS + ['zzz'])
        kind = r.choice(QWORDS[:17] + ['x']) + (('-' + r.choice(QWORDS[:17])) if r.random() < 0.6 else '')
        if r.random() < 0.06:
            kind = kind.capitalize()
        name = f'{ch}.{kind}' if r.random() < 0.9 else f'{ch}.{kind}.{r.choice(QWORDS[:5])}'
        if name not in used:
            used.add(name)
            break
    e = {'name': name, 'channel': ch, 'kind': kind,
         'params': {'properties': {k: {} for k in r.sample(['path', 'sessionId', 'Title', 'boardId', 'fileName', 'listKey'],
                                                          r.randint(0, 3))}}}
    if r.random() < 0.5:
        e['doc'] = r.choice(['', 'Read the session list.', 'Move a board item', 'trash a file', '메모 저장'])
    if ch == 'screen' and r.random() < 0.7:
        e['ai'] = r.choice(['view', 'setting', 'read', 'change', 'x'])
    return e


def g_find(r, n=None, query=None):
    used = set()
    cat = [g_entry(r, used) for _ in range(n if n is not None else r.choice([0, 1, 2, 3, 4, 6, 8, 12, 20]))]
    w = world(r)
    texts = ['세션 목록을 읽는다', 'list the sessions', 'Cancel a delegation', 'note save', 'rename the file', '',
             'Move board items', 'theme open', 'Ändern der Liste', 'ärger ÄRGER']
    w['desc'] = {'ko': {}, 'en': {}}
    w['english'] = {}
    w['described'] = []
    for e in cat:
        if r.random() < 0.4:
            w['desc']['ko'][e['name']] = r.choice(texts)
        if r.random() < 0.3:
            w['desc']['en'][e['name']] = r.choice(texts)
        if r.random() < 0.3:
            w['english'][e['name']] = r.choice(texts)
        if r.random() < 0.4:
            w['described'].append(e['name'])
    limit = r.choice([20, 20, 1, 2, 3, 0, -2, 2.5, 100, len(cat), max(len(cat) - 1, 0)])
    return {'k': 'F', 'w': w, 'v': {'catalog': cat, 'query': g_query(r) if query is None else query, 'lang': 'ko', 'limit': limit}}


def edge_cases(r):
    E = []
    # action_index: duplicates (the Map keeps the last), empty list, empty name
    E += [{'k': 'I', 'v': {'names': n, 'name': q}} for n, q in [([], ''), (['a', 'a'], 'a'), (['a', 'b', 'a', 'b'], 'b'),
                                                               (['', ''], ''), (['a'], 'A'), (['a.b'], 'a.b ')]]
    # summary: every presence pattern in ko / en
    for lang in ('ko', 'en'):
        for bits in range(27):
            v = {'name': 'n', 'lang': lang}
            for k, b in zip('deo', (bits % 3, bits // 3 % 3, bits // 9)):
                if b == 1:
                    v[k] = ''
                elif b == 2:
                    v[k] = 't'
            E.append({'k': 'S', 'v': v})
    # base: every channel x every kind
    for ch in CHANNELS + ODD_CH:
        for k in KINDS:
            E.append(g_base(r, ch, k))
    # outcome: every screen code on a failed screen action, every result-action mix on common-rules
    for name in ('screen.view-open', 'screen.'):
        for code in CODES + [3, None]:
            for ok in (False, True, 0):
                E.append({'k': 'O', 'v': {'name': name, 'result': {'ok': ok, 'code': code}}})
    for name in ('common-rules.save', 'common-rules.resolve'):
        for res in ([], [{'action': 'same'}], [{'action': 'drift'}], [{'action': 'skipped'}], [{'action': 'same'}, {'action': 'drift'}],
                    [None, {'action': 'drift'}], [{'action': 'drifted'}], 'x'):
            for consent in (None, [], ['a']):
                rec = {'results': res}
                if consent is not None:
                    rec['consent'] = consent
                E.append({'k': 'O', 'v': {'name': name, 'result': rec}})
    # find: the empty-query round robin over full channel lists, limits around the total
    for n in (0, 1, 15, 16, 31, 45):
        for lim in (1, 15, 16, n, n + 1, 0):
            E.append(g_find(r, n, ''))
            E[-1]['v']['limit'] = lim
    for q in ['list', 'list-list', 'cancel-delegation', 'a-b-a', '-', '--', 'list list', 'LIST', 'Ä', 'ä',
              'read·list', 'read list', 'read​list', 'read¶list', '﻿note']:
        for _ in range(6):
            E.append(g_find(r, 12, q))
    return E


def gen_cases():
    r = random.Random(args.seed)
    cases = edge_cases(r)
    gens = [(g_index, 1), (g_summary, 1), (g_base, 2), (g_grade, 2), (g_outcome, 6), (g_find, 6)]
    pool = [g for g, k in gens for _ in range(k)]
    cases += [r.choice(pool)(r) for _ in range(args.random)]
    return cases


# ---------------------------------------------------------------- build / compare
def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, [])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'actcatalog', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/actcatalog.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    check_cuts(lair)
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [e.split('\t') for e in p.stdout.split('\n')[:-1]]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(x[2] for x in rows) + '\n')
    kinds = {}
    for cs in cases:
        kinds[cs['k']] = kinds.get(cs['k'], 0) + 1
    print(f'judged: {len(cases)} cases {kinds}')
    return cases, [(x[0], x[1]) for x in rows]


def kd_of(cs):
    return 'KD-1' if cs['k'] == 'O' else 'KD-2' if cs['k'] == 'F' else 'KD-?'


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], {}
    for cs, (ts, want), line in zip(cases, expect, got):
        h, s = line.split('\t')
        if ts != want:
            kd[kd_of(cs)] = kd.get(kd_of(cs), 0) + 1
        for lane, v in (('hand', h), ('pruv', s)):
            if lane in lanes and v != want:
                diffs.append((lane, cs, want, v))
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
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences; judged by spec (ts != spec): {kd}')
        for d in diffs[:10]:
            print('  DIFF', d[0], 'want', d[2][:200], 'got', d[3][:200], json.dumps(d[1], ensure_ascii=False)[:700])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv: old, new, count)
MUTANTS = [
    ('find_always_empty', [('  while r < len(order) && r < max\n', '  while r < 0 && r < max\n', 1),
                           ('    while round < total && len(out) < max && more\n', '    while round < 0 && len(out) < max && more\n', 1)]),
    ('summary_english_in_ko', [('  if !ko && has_english {', '  if has_english {', 1)]),
    ('view_row', [('    return "locate";', '    return "locale";', 1)]),
    ('bridge_kind', [('string_eq(kind, "sessionTurns")', 'string_eq(kind, "sessionTurn")', 1)]),
    ('outcome_row', [('    return "rolled-back";', '    return "rolled_back";', 1)]),
    ('outcome_value', [('  if i < 16 {', '  if i < 15 {', 1)]),
    ('screen_row', [('    return "no-window";', '    return "no_window";', 1)]),
    ('partial_row', [('    return "app.remote-screen-kick";', '    return "app.remote-screen-kik";', 1)]),
    ('order_error_before_partial', [('  if f[2] == 1 && in_partial_actions(name) {\n    return 4;\n  }\n  if error_failed(f[3], error) {\n    return 5;\n  }\n',
                                     '  if error_failed(f[3], error) {\n    return 5;\n  }\n  if f[2] == 1 && in_partial_actions(name) {\n    return 4;\n  }\n', 1)]),
    ('order_failed_before_saves', [('  let save_verdict: i64 = saves_code(name, f, save_kind, actions);\n  if save_verdict >= 0 {\n    return save_verdict;\n  }\n  if f[11] > 0 || f[12] > 0 {\n    return 5;\n  }\n',
                                    '  if f[11] > 0 || f[12] > 0 {\n    return 5;\n  }\n  let save_verdict: i64 = saves_code(name, f, save_kind, actions);\n  if save_verdict >= 0 {\n    return save_verdict;\n  }\n', 1)]),
    ('history_removed', [('    if f[13] == 1 {', '    if f[13] != 2 {', 1)]),
    ('count_class_zero', [('  if list_len > 0 {', '  if list_len >= 0 {', 1)]),
    ('drift_word', [('"drift")', '"drifted")', 1)]),
    ('middle_dot', [('q[i + 1] == 160 || q[i + 1] == 183', 'q[i + 1] == 160', 1)]),
    ('segment_weight', [('    part = part + 5;', '    part = part + 4;', 1)]),
    ('rr_no_advance', [('            out = vec_push::<i64>(move out, vec_get::<i64>(sorted, p));\n            p = p + 1;\n',
                        '            out = vec_push::<i64>(move out, vec_get::<i64>(sorted, p));\n', 1)]),
    ('rr_described_last', [('key[e] = (14 - channels[e]) * 2 + described[e];', 'key[e] = (14 - channels[e]) * 2 + 1 - described[e];', 1)]),
    ('hit_count_rule', [('          hit = hit + count;', '          hit = hit + 1;', 1)]),
    ('score_no_described', [('score[e] = total + hit * 3 + described[e];', 'score[e] = total + hit * 3;', 1)]),
    ('words_not_counted', [('          while u < t && !counted\n', '          while u < 0 && !counted\n', 1)]),
    ('tie_break', [('      return x[i] > y[i];', '      return x[i] < y[i];', 1)]),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, edits in MUTANTS:
        s = src
        for old, new, n in edits:
            assert s.count(old) == n, (name, old)
            s = s.replace(old, new)
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(s)
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code else f'BROKEN ({str(err)[:80]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- structure (fn names, order, while / if / vec counts)
def run_structure():
    hand = (HERE / 'hand/actcatalog.rs').read_text()
    root = ROOT.read_text()
    hf = re.findall(r'^(?:pub )?fn (\w+)', hand, re.M)
    rf = re.findall(r'^(?:pub )?fn (\w+)', root, re.M)
    diffs = 0 if hf == rf else 1
    print(f'fns: hand {len(hf)}, root {len(rf)}, same names and order: {hf == rf}')

    def body(src, name):
        i = src.index(f'fn {name}(')
        ends = [x for x in (src.find('\nfn ', i + 1), src.find('\npub fn ', i + 1), src.find('\n// ----', i + 1)) if x > 0]
        return src[i:min(ends) if ends else len(src)]
    for f in hf:
        hb, rb = body(hand, f), body(root, f)
        h = (len(re.findall(r'\bwhile\b', hb)), len(re.findall(r'\bif\b', hb)),
             len(re.findall(r'Vec::new\(\)|vec!\[', hb)))
        r = (len(re.findall(r'\bwhile\b', rb)), len(re.findall(r'\bif\b', rb)),
             len(re.findall(r'vec_new::|\balloc\(', rb)))
        if h != r:
            print(f'  {f}: hand while/if/vecs {h}, root {r}')
            diffs += 1
    print(f'structure diff vs hand: {diffs}')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds)], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        rows = {}
        for line in p.stdout.splitlines():
            j = json.loads(line)
            rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} n={n:<7} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only == 'structure':
    sys.exit(1 if run_structure() else 0)
g, run = c.configure(WORK)
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only is None:
    failed |= run_structure()
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)

"""LMAP-VM differential cases, mutation checks, and performance smoke."""
import argparse
from datetime import datetime, timedelta, timezone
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
COMMIT = 'b62841135'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
# Exact Lair lines (path, first, last, sha256 of the lines joined with '\n').
RANGES = [
    ('src/backend/schedules.ts', 793, 883, 'c20d4121bee19e1bcb2c1c4bc72fbb03c8d6a4eceb933f4827a296da851bc271'),
    ('src/backend/schedule-credit-stop.ts', 60, 82, 'b6b852e9e781696b761657ab511e23278ee9e7ce45954e38a70a1c6b968e17e6'),
    ('src/logic/start-engine-pick.ts', 9, 28, '3e6f83127107c22da54f0e568e946197866f9ed520cc800c4de1dc5c073f37a8'),
    ('src/logic/role-policy-core.ts', 97, 102, '3e980762d8d651ff2a1aa23d12766e0fcddca4dae0e07e03f260c0c2c6837d40'),
]
PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/schedauto.rs'),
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
    files = {}
    blocks = []
    for path, first, last, digest in RANGES:
        if path not in files:
            files[path] = source(copy, path).split('\n')
        text = '\n'.join(files[path][first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{path}:{first}-{last} differs from Lair {COMMIT}')
        blocks.append(text)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


# ---------------------------------------------------------------- cases
NOW = 1_765_000_000_000
MODELS = ['opus', 'sonnet', 'haiku', 'gpt-5.5', 'gpt-5.5-mini', 'fable', 'luna', 'grok-4', 'Opus', 'ÄRGER', '', 'max-1', 'MİNİ', 'HAI\u212aU', 'Split-Pro']
ACCOUNTS = [None, None, 'a@x', 'b', '', 'é', 'default']
STEP_ACCOUNTS = [None, None, None, 'a@x', 'default', 'b', '']
REASONS = ['no-model', 'limit', 'model-limit']
SCOPES = [None, 'Fable', 'opus', '']
RESETS = [None, NOW - 3_600_000, NOW, NOW + 1, NOW + 60_000, NOW + 3_600_000, NOW + 86_400_000]


def engine_off():
    return {'on': False, 'defaultModel': 'sonnet', 'preferred': None, 'models': [], 'avail': [], 'cands': []}


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def pick(values):
        return rng.choice(values)

    def avail(model, p_blocked):
        blocked = rng.random() < p_blocked
        return {'model': model, 'found': rng.random() < 0.88, 'account': pick(ACCOUNTS), 'blocked': blocked,
                'switched': None if rng.random() < 0.6 else {'from': pick(ACCOUNTS), 'reason': pick(REASONS), 'scope': pick(SCOPES)},
                'by': None if rng.random() < 0.45 else {'reason': pick(REASONS), 'scope': pick(SCOPES)},
                'resetAt': pick(RESETS)}

    def cand(account, rows):
        def flags():
            n = rows if rng.random() < 0.9 else rng.randrange(rows + 1)
            return [rng.random() < 0.6 for _ in range(n)]
        return {'account': account, 'unusable': rng.random() < 0.15, 'metered': rng.random() < 0.1, 'credits': rng.random() < 0.5,
                'creditUse': rng.random() < 0.4, 'resetOffered': rng.random() < 0.4, 'alonePref': flags(), 'aloneOther': flags()}

    def engine(p_blocked):
        off = rng.random() < 0.25
        if off and rng.random() < 0.5:
            return engine_off()
        models = [pick(MODELS) for _ in range(rng.randrange(5))]
        rows = [avail(m, p_blocked) for m in rng.sample(MODELS, rng.randrange(len(MODELS) + 1))]
        accounts = [None, *[pick(['a@x', 'b', '', 'é', 'default', 'c']) for _ in range(rng.randrange(4))]] if rng.random() < 0.9 else \
            [pick(ACCOUNTS) for _ in range(rng.randrange(4))]
        # An off engine keeps its facts half the time, so isEngineOn is what skips it.
        return {'on': not off, 'defaultModel': pick(MODELS), 'preferred': pick([None, None, 'a@x', 'b', '', 'zz']), 'models': models,
                'avail': rows, 'cands': [cand(a, len(rows)) for a in accounts]}

    def random_case():
        p_blocked = pick([0.0, 0.3, 0.6, 0.9, 1.0])
        tier = None if rng.random() < 0.5 else rng.randrange(3)
        return {
            'input': {'engine': rng.randrange(10), 'model': pick(MODELS), 'effort': pick([None, '', 'high']),
                      'account': pick(['auto', 'auto', 'auto', 'auto', None, 'a@x']), 'script': rng.random() < 0.3, 'tier': tier,
                      'startFallback': pick([None, None, True, False])},
            'target': None if rng.random() < 0.35 else {'engine': None if rng.random() < 0.2 else rng.randrange(10), 'model': pick(MODELS),
                                                        'effort': pick([None, 'low', '']), 'account': pick(ACCOUNTS)},
            'defaultEngine': rng.randrange(10), 'scheduleEngine': None if rng.random() < 0.5 else rng.randrange(10),
            'startFallback': rng.random() < 0.6,
            'order': [[rng.randrange(10), pick(MODELS), pick(STEP_ACCOUNTS)] for _ in range(rng.randrange(9))],
            'engines': [engine(p_blocked) for _ in range(10)],
        }

    # --- fixed grid: codex (0) blocked on every model, claude (1) open, grok (2) blocked with remedies, gemini (7) off.
    def grid_engines():
        engines = [engine_off() for _ in range(10)]
        both = [None, 'a@x', 'b']

        def cands(rows):
            return [{'account': a, 'unusable': a == 'b', 'metered': False, 'credits': True, 'creditUse': a == 'a@x', 'resetOffered': a is None,
                     'alonePref': [True] * rows, 'aloneOther': [k % 2 == 0 for k in range(rows)]} for a in both]
        engines[0] = {'on': True, 'defaultModel': 'opus', 'preferred': 'a@x', 'models': ['opus', 'haiku', 'sonnet'],
                      'avail': [{'model': m, 'found': True, 'account': 'a@x', 'blocked': True, 'switched': None,
                                 'by': None if m == 'sonnet' else {'reason': 'model-limit', 'scope': 'opus'}, 'resetAt': NOW + 60_000 * (k + 1)}
                                for k, m in enumerate(['sonnet', 'opus', 'haiku'])],
                      'cands': cands(3)}
        engines[1] = {'on': True, 'defaultModel': 'sonnet', 'preferred': None, 'models': ['haiku', 'opus'],
                      'avail': [{'model': m, 'found': True, 'account': None if m == 'sonnet' else 'a@x', 'blocked': False,
                                 'switched': {'from': 'b', 'reason': 'limit', 'scope': None} if m == 'opus' else None, 'by': None, 'resetAt': None}
                                for m in ['sonnet', 'opus', 'haiku']],
                      'cands': cands(3)}
        engines[2] = {'on': True, 'defaultModel': 'grok-4', 'preferred': None, 'models': ['grok-4'],
                      'avail': [{'model': 'grok-4', 'found': True, 'account': None, 'blocked': True, 'switched': None, 'by': None, 'resetAt': None}],
                      'cands': cands(1)}
        return engines

    for account in ('auto', None, 'a@x'):
        for target in (None, {'engine': 0, 'model': 'sonnet', 'effort': 'low', 'account': 'a@x'},
                       {'engine': None, 'model': 'opus', 'effort': None, 'account': 'b'}, {'engine': 1, 'model': 'sonnet', 'effort': None, 'account': None}):
            for script in (False, True):
                for tier in (None, 1, 2):
                    for sf in (None, True, False):
                        for fallback in (True, False):
                            for order in ([[2, 'grok-4', None], [1, 'opus', 'default'], [1, 'sonnet', None]],
                                          [[1, 'opus', 'a@x'], [0, 'opus', None], [2, 'grok-4', 'b']], []):
                                cases.append({'input': {'engine': 0, 'model': 'sonnet', 'effort': 'high', 'account': account, 'script': script,
                                                        'tier': tier, 'startFallback': sf},
                                              'target': target, 'defaultEngine': 0, 'scheduleEngine': None if tier != 2 else 2,
                                              'startFallback': fallback, 'order': order, 'engines': grid_engines()})
    fixed = len(cases)
    for _ in range(count):
        cases.append(random_case())
    return cases, fixed


def harness_line(case):
    def text(value):
        return value.encode().hex() or '-'

    def opt(value):
        return '~' if value is None else text(value)

    def onum(value):
        return '~' if value is None else str(value)

    def flag(value):
        return str(int(bool(value)))

    def avail(a):
        sw = a['switched']
        by = a['by']
        return ' '.join([text(a['model']), flag(a['found']), opt(a['account']), flag(a['blocked']),
                         *(['1', opt(sw['from']), str(REASONS.index(sw['reason'])), opt(sw['scope'])] if sw else ['0']),
                         *(['1', str(REASONS.index(by['reason'])), opt(by['scope'])] if by else ['0']), onum(a['resetAt'])])

    def cand(c):
        return ' '.join([opt(c['account']), *[flag(c[k]) for k in ('unusable', 'metered', 'credits', 'creditUse', 'resetOffered')],
                         str(len(c['alonePref'])), *map(flag, c['alonePref']), str(len(c['aloneOther'])), *map(flag, c['aloneOther'])])

    def engine(e):
        return ' '.join([flag(e['on']), text(e['defaultModel']), opt(e['preferred']), str(len(e['models'])), *map(text, e['models']),
                         str(len(e['avail'])), *map(avail, e['avail']), str(len(e['cands'])), *map(cand, e['cands'])])

    i = case['input']
    t = case['target']
    fields = [i['engine'], text(i['model']), opt(i['effort']), opt(i['account']), flag(i['script']), onum(i['tier']),
              '~' if i['startFallback'] is None else flag(i['startFallback']),
              *(['1', onum(t['engine']), text(t['model']), opt(t['effort']), opt(t['account'])] if t else ['0']),
              case['defaultEngine'], onum(case['scheduleEngine']), flag(case['startFallback']), len(case['order']),
              *[f'{e} {text(m)} {opt(a)}' for e, m, a in case['order']], *map(engine, case['engines'])]
    return ' '.join(map(str, fields)) + '\n'


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', HERE / 'judge.mjs', pinned, data, '--count'], env={**os.environ, 'TZ': 'UTC'})
    expected = result.stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'Node produced {len(expected)} answers for {len(cases)} cases')
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}; {result.stderr.strip()} '
          f'(cases where JS and the KD spec disagree)', flush=True)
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
    extra = []
    solution = HERE / spec['hand']
    if not backend:
        extra = ['--cfg', 'lane_hand']
    if backend:
        result = g2.compile_pruv('rs', str(root_path), str(dest), backend, [
            '--manifest', str(root_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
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
    command([rustc, '-O', '--edition', '2021', harness, '-o', runner, *extra])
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
        print(f'{name} case {i} {repr(case)[:240]}: expected {repr(want)[:240]}, got {repr(got)[:240]}')
    print(f'{name}: {len(cases)} cases, {len(errors)} differences', flush=True)
    return bool(errors)


MUTANTS = [
    ('same_login_vs_id', 'root', '        Some(y) => { return false; },\n        None => { return true; },', '        Some(y) => { return true; },\n        None => { return true; },'),
    ('pref_same_source', 'root', 'if src == src_same() { return same_account(c.account, same); }', 'if src == src_same() { return same_account(c.account, e.preferred); }'),
    ('pref_step_login', 'root', '        None => { return false; },\n      }\n    }\n  }\n  return is_login(c.account);', '        None => { return true; },\n      }\n    }\n  }\n  return is_login(c.account);'),
    ('kept_fixed', 'root', 'return !c.unusable && (!fixed || is_preferred(c, src, same, e, accounts, has, s));', 'return !c.unusable;'),
    ('kept_unusable', 'root', 'return !c.unusable && (!fixed || is_preferred(c, src, same, e, accounts, has, s));', 'return !fixed || is_preferred(c, src, same, e, accounts, has, s);'),
    ('remedy_codex_only', 'root', 'if eng_code(engine) != 0 { return move out; }', 'if eng_code(engine) != 2 { return move out; }'),
    ('remedy_metered', 'root', '&& !c.unusable && !c.metered {', '&& !c.unusable {'),
    ('remedy_credit_dedupe', 'root', 'let credits: bool = !has_remedy(out, c.account, true) && c.credits', 'let credits: bool = c.credits'),
    ('remedy_credit_use', 'root', '&& c.credits && !c.credit_use;', '&& c.credits;'),
    ('remedy_reset_dedupe', 'root', 'let reset: bool = !has_remedy(out, c.account, false) && c.reset_offered;', 'let reset: bool = c.reset_offered;'),
    ('remedy_alone_pref', 'root', '{ alone = alone_at(c.alone_pref, row); }', '{ alone = alone_at(c.alone_other, row); }'),
    ('remedy_alone', 'root', 'if (credits || reset) && alone {', 'if credits || reset {'),
    ('remedy_code_kind', 'root', 'if is_credit(r.code) == credit && same_account(r.account, account)', 'if same_account(r.account, account)'),
    ('remedy_account', 'root', 'if is_credit(r.code) == credit && same_account(r.account, account)', 'if is_credit(r.code) == credit'),
    ('engine_on', 'root', '  if !e.on { return None; }', '  if false { return None; }'),
    ('step_model', 'root', 'return try_model(e, vec_get::<Step>(order, s).model, engine,', 'return try_model(e, base_model, engine,'),
    ('fixed_has', 'root', 's < len(accounts) && vec_get::<bool>(has, s);', 's < len(accounts);'),
    ('fixed_tier', 'root', 'let fixed: bool = !has_tier && step_set &&', 'let fixed: bool = step_set &&'),
    ('src_same_tier', 'root', 'if has_same && !has_tier { src = src_same(); }', 'if has_same { src = src_same(); }'),
    ('src_default', 'root', 'if fixed && !string_eq(vec_get::<String>(accounts, s), "default") { src = src_step(); }', 'if fixed { src = src_step(); }'),
    ('any_kept', 'root', '  if !any_kept { return None; }', ''),
    ('found', 'root', '      if !a.found { return None; }', ''),
    ('refresh_once', 'root', '        refresh_checked = true;\n', ''),
    ('refresh_fixed', 'root', 'if !refresh_checked && !fixed && len(rf)', 'if !refresh_checked && len(rf)'),
    ('effort_plain', 'root', '      if plain { effort = copy_opt(base_effort); }', '      effort = copy_opt(base_effort);'),
    ('switched_choice', 'root', '        if a.switched {', '        if false {'),
    ('switched_to', 'root', 'to: copy_opt(a.account), reason: a.sw_reason', 'to: None, reason: a.sw_reason'),
    ('earliest_min', 'root', 'Some(m) => { if x < m { return Some(x); } return Some(m); },', 'Some(m) => { if x > m { return Some(x); } return Some(m); },'),
    ('all_known', 'root', '        None => { bl.all_known = false; },', '        None => {},'),
    ('first_blocked_kept', 'root', '      if !bl.some {\n        bl.some = true;', '      if true {\n        bl.some = true;'),
    ('blocked_from_set', 'root', '        bl.from_set = !fixed;', '        bl.from_set = false;'),
    ('blocked_from_value', 'root', '        if !fixed { bl.from = preferred_copy(src, same, e); }', ''),
    ('blocked_by_reason', 'root', 'if a.by { bl.reason = a.by_reason; bl.scope', 'if a.by { bl.scope'),
    ('first_schedule_engine', 'root', '      Some(e) => { first = e; },', '      Some(e) => {},'),
    ('first_tier_default', 'root', '    first = default_engine;\n', ''),
    ('fallback_flag', 'root', '  if has_sf { fallback = sf; }', ''),
    ('fallback_tier', 'root', '  if has_tier || (original_blocked && fallback) {', '  if original_blocked && fallback {'),
    ('fallback_blocked', 'root', '  if has_tier || (original_blocked && fallback) {', '  if has_tier || fallback {'),
    ('rewrite_choice', 'root', '              if original_blocked {\n                next.choice', '              if false {\n                next.choice'),
    ('rewrite_from_engine', 'root', 'next.choice = Some(Choice { engine: first, to_engine', 'next.choice = Some(Choice { engine: next.engine, to_engine'),
    ('rewrite_to', 'root', 'from_set: bl.from_set, from: copy_opt(bl.from), to_set: true, to: copy_opt(next.account),', 'from_set: bl.from_set, from: copy_opt(bl.from), to_set: false, to: None,'),
    ('mark_missing', 'root', '              let old: StepPick = replace(inout picks[i], StepPick::Missing);\n', '              going = false;\n'),
    ('reset_all_known', 'root', '  if bl.all_known { reset = bl.earliest; }', '  reset = bl.earliest;'),
    ('end_remedies', 'root', '  start.remedies = move remedies;\n', ''),
    ('auto_word', 'root', 'Some(a) => { return string_eq(a, "auto"); },', 'Some(a) => { return string_eq(a, "aut"); },'),
    ('pinned_same', 'root', '    if has_same { return Picked { way: Way::PinnedSame,', '    if false { return Picked { way: Way::PinnedSame,'),
    ('same_script', 'root', 'let has_same: bool = has_target && !script;', 'let has_same: bool = has_target;'),
    ('usable_unusable', 'root', 'if same_account(k.account, t_account) && !k.unusable { usable = true; }', 'if same_account(k.account, t_account) { usable = true; }'),
    ('usable_account', 'root', 'if same_account(k.account, t_account) && !k.unusable { usable = true; }', 'if !k.unusable { usable = true; }'),
    ('same_default_codex', 'root', '  let mut same_engine: Eng = Eng::Codex;', '  let mut same_engine: Eng = Eng::Claude;'),
    ('nothing_pinned', 'root', '    Way::Nothing => { got.way = Way::PinnedSame; },', '    Way::Nothing => {},'),
    ('same_effort', 'root', 'same_engine, t_model, t_effort, move refresh);', 'same_engine, t_model, in_effort, move refresh);'),
    ('tier_cheap_word', 'root', '"terra", "small", "lite"]', '"terra", "small", "lit"]'),
    ('tier_lead', 'root', '  if lead {\n    let got', '  if false {\n    let got'),
    ('tier_filter', 'root', 'if tier_of(vec_get::<String>(e.models, i)) == want && !(lead', 'if !(lead'),
    ('tier_walk_return', 'root', '      match got { Some(x) => { return Some(x); }, None => {} }\n    }\n    i = i + 1;', '    }\n    i = i + 1;'),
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
        columns = [f'{cell:<24} hand={hand[0]:.0f}/{hand[1]:.0f}/{hand[2]:.0f}']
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
    with TemporaryDirectory(dir=HERE, prefix='.schedauto-') as directory:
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

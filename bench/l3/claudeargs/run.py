"""LMAP-UK runner: generated cases (boundaries + random) judged by Node on Lair src/backend/claude-cli.ts at e462eb0f9,
hand Rust and Pruv compared on rs/rust (rs/llvm is off: see README); mutants of root.pruv; the fn structure against hand;
a smoke perf cell (M/L trees) against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'e462eb0f9'
LAIR_FILES = ['src/backend/claude-cli.ts', 'src/backend/local-context.ts', 'src/shared/web-sources.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='20000,200000', help='calls of the M and L perf cells')
ap.add_argument('--backends', default='rust,llvm')
ap.add_argument('--only-mutants', help='comma list of mutant names')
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


UUID = '123e4567-e89b-12d3-a456-426614174000'
MODELS = ['default', 'haiku', 'sonnet', 'opus', 'claude-haiku-4-5', 'claude-opus-5-5', 'x', 'haiku ', '가']
MODES = [None, 'research', 'plan', 'work']
THREADS = [None, '', UUID, 'x']
EFFORTS = [None, '', 'high', 'low']
REWINDS = [None, '', 'msg-1']
SPEC_MODELS = ['', 'a', '-a', '_a', 'a' + 'b' * 127, 'a' + 'b' * 128, 'a b', 'a\n', 'Opus-4.5', '\u00e9', 'a[b]/c:d._-', 'a]', 'a\\b', 'A1', '9', '0.1', 'a\u017f', 'a\u212a', 'a/', 'default', 'a@b', 'a,b']
SPEC_THREADS = [None, '', UUID, UUID.upper(), UUID[:-1], UUID + '0', UUID + '\n', UUID.replace('-', '_'), UUID[:8] + UUID[9:], 'g' + UUID[1:], UUID[:-1] + 'G', ' ' + UUID, '\u0661' + UUID[1:], 'x']
SCRATCHES = [None, '', '/s', ' ']
SITES_POOL = ['b.com', 'B.com', 'a.b.com', 'c.org', 'x.b.com', '\u00e9.com', '']
HOSTS = [None, '', 'b.com', 'a.b.com', 'xb.com', '.b.com', 'B.COM', 'a.B.Com', 'a.b.com.', 'c.org', 'sub.c.org', '\u00e9.com', 'x.\u00e9.com', 'b.co', 'bb.com', 'a.a.b.com']
TOOLS = ['WebSearch', 'WebFetch', 'Other', '', 'websearch', 'WebSearch ']
ARGP = ['-p', '--resume', '--resume-session-at', '--fork-session', '--model', 'sonnet', '--effort', 'high', 'x', '', '--resume=x', '--FORK-SESSION']
PATHS = ['/a', '/b/c', 'rel', '', 'C:\\x', '/', '/' + 'a' * 4095, '/' + 'a' * 4096, '/\u0000x', '/x\u0000', '/' + '\U0001f600' * 2047, '/' + '\U0001f600' * 2048, '/' + '\u00e9' * 2047, '/' + '\u00e9' * 2048, '/a b', '//', './x', '~/x']
KINDS = [None, 'User', 'Project', 'Local', 'Managed', 'AutoMem', 'Other', 'user', 'constructor', 'toString', '__proto__', 'hasOwnProperty', 'x' * 40, 'x' * 41,
         '\U0001f600' * 20, '\U0001f600' * 21, '\u00e9' * 39 + '\U0001f600', 'x' * 39 + '\U0001f600', '', ' ', 'User ', '\u00e9' * 41]


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for web in (False, True):
        for part in (False, True):
            cases.append({'k': 'TL', 'webOff': web, 'part': part})
    for m in MODES:
        for e in range(32):
            cases.append({'k': 'CA', 'model': 'haiku', 'thread': UUID, 'mode': m, 'effort': 'high', 'eph': bool(e & 1), 'part': bool(e & 2), 'userMcp': bool(e & 4),
                          'webOff': bool(e & 8), 'fork': bool(e & 16), 'rewind': 'msg-1'})
            cases.append({'k': 'CA', 'model': 'default', 'thread': None, 'mode': m, 'effort': None, 'eph': bool(e & 1), 'part': bool(e & 2), 'userMcp': bool(e & 4),
                          'webOff': bool(e & 8), 'fork': bool(e & 16), 'rewind': None})
    for _ in range(args.random // 2):
        cases.append({'k': 'CA', 'model': r.choice(MODELS), 'thread': r.choice(THREADS), 'mode': r.choice(MODES), 'effort': r.choice(EFFORTS), 'eph': r.random() < .3,
                      'part': r.random() < .3, 'userMcp': r.random() < .5, 'webOff': r.random() < .3, 'fork': r.random() < .3, 'rewind': r.choice(REWINDS)})
    for tool in TOOLS:
        for host in HOSTS:
            for _ in range(3):
                cases.append({'k': 'WV', 'tool': tool, 'host': host, 'sites': [r.choice(SITES_POOL) for _ in range(r.randint(0, 4))]})
    for _ in range(args.random // 6):
        cases.append({'k': 'WV', 'tool': r.choice(TOOLS), 'host': r.choice(HOSTS), 'sites': [r.choice(SITES_POOL) for _ in range(r.randint(0, 6))]})
    for _ in range(args.random // 6):
        cases.append({'k': 'FA', 'args': [r.choice(ARGP) for _ in range(r.randint(0, 12))]})
    cases += [{'k': 'FA', 'args': a} for a in ([], ['--resume'], ['--resume', 'x'], ['--resume-session-at'], ['-p', '--resume-session-at'], ['--fork-session'], ['--resume', '--fork-session'], ['--resume', '--resume', 'a', 'b'])]
    cases.append({'k': 'RC', 'hasList': False, 'items': []})
    cases.append({'k': 'RC', 'hasList': False, 'items': [{'p': '/a', 't': 'User'}, None, {'p': '/b', 't': 'x'}]})
    cases.append({'k': 'RC', 'hasList': True, 'items': []})
    for n in (99, 100, 101, 105):
        cases.append({'k': 'RC', 'hasList': True, 'items': [{'p': f'/f{i}', 't': 'User'} for i in range(n)]})
        cases.append({'k': 'RC', 'hasList': True, 'items': [{'p': 'rel', 't': 'User'}] * 100 + [{'p': '/late', 't': 'User'}] * (n - 99)})
    for p in PATHS:
        for t in KINDS:
            cases.append({'k': 'RC', 'hasList': True, 'items': [{'p': p, 't': t}]})
    for _ in range(args.random // 6):
        cases.append({'k': 'RC', 'hasList': True, 'items': [None if r.random() < .1 else {'p': r.choice(PATHS + [None]), 't': r.choice(KINDS)} for _ in range(r.randint(0, 8))]})
    for m in SPEC_MODELS:
        for t in SPEC_THREADS:
            cases.append({'k': 'SC', 'model': m, 'thread': t, 'eph': r.random() < .5, 'scratch': r.choice(SCRATCHES)})
    for _ in range(args.random // 6):
        cases.append({'k': 'SC', 'model': r.choice(SPEC_MODELS + ['sonnet'] * 6), 'thread': r.choice(SPEC_THREADS), 'eph': r.random() < .5, 'scratch': r.choice(SCRATCHES)})
    for e in range(2):
        for scratch in SCRATCHES:
            for th in (None, '', UUID):
                cases.append({'k': 'SC', 'model': 'sonnet', 'thread': th, 'eph': bool(e), 'scratch': scratch})
    for part in (False, True):
        for relays in (False, True):
            for mode in MODES:
                for eph in (False, True):
                    cases.append({'k': 'RO', 'part': part, 'relays': relays, 'mode': mode, 'eph': eph})
    for part in (False, True):
        for light in (False, True):
            for fo in ([], ['/f'], ['/f', '/g h', '\u00e9']):
                cases.append({'k': 'LT', 'folders': fo, 'part': part, 'light': light})
    for _ in range(args.random // 12):
        cases.append({'k': 'LT', 'folders': [r.choice(PATHS[:4] + ['/x', '']) for _ in range(r.randint(0, 40))], 'part': r.random() < .5, 'light': r.random() < .5})
    for tk in [None, 0, 1, 9, 10, 11, 967, 150000, 99999, 999999, 1000000000, 999999999999, 1000000000000] + [r.randint(0, 10 ** 12) for _ in range(40)] + [r.randint(0, 10 ** 5) for _ in range(40)]:
        cases.append({'k': 'CW', 'tokens': tk})
    return cases


def build(backend, src, tag, manifest):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest)])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'claudeargs', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'claudeargs.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def build_backend(backend):
    return build(backend, HERE / 'root.pruv', f'rs_{backend}', HERE / 'pruv.json')


def compare(exe, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1800)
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
                diffs.append((lane, i, e, ans))
    return diffs, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} piece, {lines} lines, a run of lines of the Lair copy at {LAIR_COMMIT}')
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [x.split('\t') for x in p.stdout.splitlines()]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(r[2] for r in rows) + '\n')
    expect = [r[0] for r in rows]
    kds = {}
    for case, (s, l, _) in zip(cases, rows):
        if s != l:
            kds[case['k']] = kds.get(case['k'], 0) + 1
    assert set(kds) <= {'RC'}, f'spec and Lair differ outside KD-1/2 (readContextUsage): {kds}'
    kinds = {}
    for case, e in zip(cases, expect):
        key = case['k'] + ':' + e[:1]
        kinds[key] = kinds.get(key, 0) + 1
    print(f'judge: {len(cases)} cases, answers by kind {dict(sorted(kinds.items()))}; spec vs Lair (KD-1/2, readContextUsage only) {kds}')
    return cases, expect


def show_err(err):
    for e in (err if isinstance(err, list) else [err]):
        print('  ', json.dumps(e)[:400] if not isinstance(e, dict) else
              f"{e.get('line')} {e.get('code')} {e.get('message', '')[:110]} {json.dumps(e.get('counterexample', {}))[:240]}")


def run_cases(cases, expect):
    failed = False
    for backend in args.backends.split(','):
        try:
            exe, err = build_backend(backend)
        except RuntimeError as e:
            if backend != 'llvm':
                raise
            print('rs/llvm: compiles, but the harness does not link: records with Vec params are PruvOwned there (ArgOpts / MemIn); cells off, see README / GAPS'); continue
        if err:
            if backend == 'llvm':
                code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
                print(f'rs/llvm: off (compile rejected: {code}); see README / GAPS'); show_err(err); continue
            print(f'rs/{backend}: compile/verify failed:'); failed = True; show_err(err); continue
        diffs, err = compare(exe, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[d[0]] = by.get(d[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by} (ports judged against spec)')
        for d in diffs[:12]:
            print('  DIFF', d[0], d[1], json.dumps(cases[d[1]], ensure_ascii=False)[:300], '\n     want', d[2][:200], '\n     got ', d[3][:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('tool_web_always', [('  v = push_tool(move v, "WebFetch", !web_off);', '  v = push_tool(move v, "WebFetch", true);', 1)]),
    ('tool_search_inverted', [('  v = push_tool(move v, "WebSearch", !web_off);', '  v = push_tool(move v, "WebSearch", web_off);', 1)]),
    ('tool_skill_always', [('  v = push_tool(move v, "Skill", !participant);', '  v = push_tool(move v, "Skill", true);', 1)]),
    ('tool_ask_web_off', [('  v = push_tool(move v, "AskUserQuestion", !participant);', '  v = push_tool(move v, "AskUserQuestion", !web_off);', 1)]),
    ('tool_order_swap', [('  v = push_tool(move v, "Glob", true);\n  v = push_tool(move v, "Grep", true);', '  v = push_tool(move v, "Grep", true);\n  v = push_tool(move v, "Glob", true);', 1)]),
    ('tool_csv_no_comma', [('    if i > 0 {\n      s = string_push_str(move s, ",");\n    }', '', 1)]),
    ('args_plan_as_manual', [('  if plan { v = push_s(move v, "plan"); } else { v = push_s(move v, "manual"); }', '  v = push_s(move v, "manual");', 1)]),
    ('args_plan_research', [('      plan = m == Mode::Plan;', '      plan = m == Mode::Plan || m == Mode::Research;', 1)]),
    ('args_readonly_plan_only', [('      read_only = m == Mode::Research || m == Mode::Plan;\n      plan', '      read_only = m == Mode::Plan;\n      plan', 1)]),
    ('args_strict_always', [('  if !(o.user_mcp && !read_only && !o.ephemeral && !o.participant) {', '  if true {', 1)]),
    ('args_strict_no_participant', [('  if !(o.user_mcp && !read_only && !o.ephemeral && !o.participant) {', '  if !(o.user_mcp && !read_only && !o.ephemeral) {', 1)]),
    ('args_strict_no_ephemeral', [('  if !(o.user_mcp && !read_only && !o.ephemeral && !o.participant) {', '  if !(o.user_mcp && !read_only && !o.participant) {', 1)]),
    ('args_default_model_sent', [('  if !string_eq(model, "default") {', '  if true {', 1)]),
    ('args_haiku_any_mode', [('    if plan && string_eq(model, "haiku") {', '    if string_eq(model, "haiku") {', 1)]),
    ('args_haiku_id', [('v = push_s(move v, "claude-haiku-4-5"); }', 'v = push_s(move v, "claude-haiku-4"); }', 1)]),
    ('args_effort_empty_ok', [('      if len(e) > 0 {\n        v = push_s(move v, "--effort");', '      if true {\n        v = push_s(move v, "--effort");', 1)]),
    ('args_ephemeral_dropped', [('  if o.ephemeral {\n    v = push_s(move v, "--no-session-persistence");\n  }', '', 1)]),
    ('args_resume_empty_ok', [('      if len(t) > 0 {\n        v = push_s(move v, "--resume");', '      if true {\n        v = push_s(move v, "--resume");', 1)]),
    ('args_rewind_without_thread', [('        match o.rewind_at {\n          Some(r) => {\n            if len(r) > 0 {\n              v = push_s(move v, "--resume-session-at");\n              v = push_s(move v, r);\n            }\n          },\n          None => {}\n        }\n        if o.fork {\n          v = push_s(move v, "--fork-session");\n        }\n      }', '        if o.fork {\n          v = push_s(move v, "--fork-session");\n        }\n        match o.rewind_at {\n          Some(r) => {\n            if len(r) > 0 {\n              v = push_s(move v, "--resume-session-at");\n              v = push_s(move v, r);\n            }\n          },\n          None => {}\n        }\n      }', 1)]),
    ('args_fork_outside_thread', [('        if o.fork {\n          v = push_s(move v, "--fork-session");\n        }\n      }\n    },', '      }\n      if o.fork {\n        v = push_s(move v, "--fork-session");\n      }\n    },', 1)]),
    ('args_prompt_before_settings', [('  v = push_s(move v, "--settings");\n  v = push_s(move v, settings);', '  v = push_s(move v, "--settings");\n  v = push_s(move v, prompt);', 1)]),
    ('fp_resume_keeps_value', [('      i = i + 2;\n    } else if', '      i = i + 1;\n    } else if', 1)]),
    ('fp_fork_keeps', [('    } else if string_eq(vec_get::<String>(args, i), "--fork-session") {\n      i = i + 1;', '    } else if false {\n      i = i + 1;', 1)]),
    ('fp_rewind_kept', [('|| string_eq(vec_get::<String>(args, i), "--resume-session-at") {', '|| false {', 1)]),
    ('web_search_pass', [('    return Verdict::Scope;', '    return Verdict::Pass;', 1)]),
    ('web_empty_host_ok', [('      if len(h) > 0 && host_within(h, sites) {', '      if host_within(h, sites) {', 1)]),
    ('web_no_sites_pass', [('      if len(h) > 0 && host_within(h, sites) {', '      if len(h) > 0 && (len(sites) == 0 || host_within(h, sites)) {', 1)]),
    ('rc_kind_user_project', [('  if string_eq(t, "Project") { return 1; }', '  if string_eq(t, "Project") { return 0; }', 1)]),
    ('rc_kind_automem', [('  if string_eq(t, "AutoMem") { return 4; }', '  if string_eq(t, "AutoMem") { return 5; }', 1)]),
    ('rc_cap_101', [('  while i < len(items) && i < 100', '  while i < len(items) && i < 101', 1), ('invariant 0 <= i && i <= len(items) && i <= 100 &&', 'invariant 0 <= i && i <= len(items) && i <= 101 &&', 1)]),
    ('rc_relative_ok', [('p[0] == 47 && ', '', 1)]),
    ('rc_path_4097_ok', [('!units_over(p, 4096)', '!units_over(p, 4097)', 1)]),
    ('rc_nul_ok', [(' && !has_nul(p)', '', 1)]),
    ('rc_empty_path_ok', [('        if len(p) > 0 && p[0] == 47', '        if len(p) >= 0 && p[0] == 47', 1)]),
    ('rc_label_41', [('    if n + w > 40 { return move out; }', '    if n + w > 41 { return move out; }', 1), ('invariant 0 <= n && n <= 40', 'invariant 0 <= n && n <= 41', 1)]),
    ('rc_label_bytes', [('    if code >= 65536 { w = 2; }', '    if code >= 128 { w = 2; }', 1)]),
    ('rc_units_astral_one', [('if i64(u32(c)) >= 65536 { n = n + 2; }', 'if false { n = n + 2; }', 1)]),
    ('rc_label_known_kind', [('if k == 5 && len(name) > 0 &&', 'if len(name) > 0 &&', 1)]),
    ('rc_label_empty', [('if k == 5 && len(name) > 0 &&', 'if k == 5 &&', 1)]),
    ('rc_no_list_files', [('  if !has_list { return move files; }', '', 1)]),
    ('ro_ephemeral_ignored', [('  return !participant && has_relays && !research_plan && !ephemeral;', '  return !participant && has_relays && !research_plan;', 1)]),
    ('ro_plan_only', [('    Some(m) => { research_plan = m == Mode::Research || m == Mode::Plan; },\n    None => {}\n  }\n  return !participant', '    Some(m) => { research_plan = m == Mode::Plan; },\n    None => {}\n  }\n  return !participant', 1)]),
    ('model_len_129', [('  if len(m) < 1 || len(m) > 128 { return false; }', '  if len(m) < 1 || len(m) > 129 { return false; }', 1)]),
    ('model_len_127', [('  if len(m) < 1 || len(m) > 128 { return false; }', '  if len(m) < 1 || len(m) > 127 { return false; }', 1)]),
    ('model_first_dash_ok', [('  if !((m[0] >= 48 && m[0] <= 57) || (m[0] >= 65 && m[0] <= 90) || (m[0] >= 97 && m[0] <= 122)) { return false; }', '  if !model_ch(m[0]) { return false; }', 1)]),
    ('model_no_bracket', [(' || b == 91 || b == 93', '', 1)]),
    ('model_no_colon', [(' || b == 58', '', 1)]),
    ('session_len_35', [('  if len(s) != 36 { return false; }', '  if len(s) < 35 { return false; }', 1)]),
    ('session_dash_pos', [('if i == 8 || i == 13 || i == 18 || i == 23 {', 'if i == 8 || i == 13 || i == 18 || i == 22 {', 1)]),
    ('session_hex_g', [('(b >= 65 && b <= 70) || (b >= 97 && b <= 102)', '(b >= 65 && b <= 71) || (b >= 97 && b <= 102)', 1)]),
    ('session_lower_only', [('(b >= 65 && b <= 70) || ', '', 1)]),
    ('spec_order_thread_first', [('  if !model_ok(model) { return Some(SpecError::BadModel); }\n  match thread {', '  match thread {', 1), ('  if ephemeral && has_text(thread) { return', '  if !model_ok(model) { return Some(SpecError::BadModel); }\n  if ephemeral && has_text(thread) { return', 1)]),
    ('spec_eph_thread_first', [('  if ephemeral && has_text(thread) { return Some(SpecError::EphemeralNoResume); }\n  if ephemeral && !has_text(scratch)', '  if ephemeral && !has_text(scratch) { return Some(SpecError::EphemeralNoScratch); }\n  if ephemeral && has_text(thread)', 1)]),
    ('spec_scratch_empty_ok', [('  if ephemeral && !has_text(scratch) {', '  if ephemeral && !is_some(scratch) {', 1)]),
    ('spec_resume_checked_when_empty', [('Some(t) => { if len(t) > 0 && !session_ok(t) {', 'Some(t) => { if !session_ok(t) {', 1)]),
    ('tail_light_participant', [('  if !participant && light {', '  if light {', 1)]),
    ('tail_adddir_swapped', [('    v = push_s(move v, "--add-dir");\n    v = push_s(move v, vec_get::<String>(folders, i));', '    v = push_s(move v, vec_get::<String>(folders, i));\n    v = push_s(move v, "--add-dir");', 1)]),
    ('tail_light_list', [('Agent,Task,AskUserQuestion,NotebookEdit,WebFetch,WebSearch,TodoWrite', 'Agent,Task,AskUserQuestion,NotebookEdit,WebFetch,WebSearch', 1)]),
    ('compact_reserve', [('t + 33000', 't + 30000', 1)]),
    ('compact_zero_on', [('      if t == 0 { return None; }\n', '', 1)]),
    ('dec_digit_off', [('return string_push_char(move head, 48 + n % 10);', 'return string_push_char(move head, 48 + n % 9);', 1)]),
    ('site_boundary_dot', [('host[n - m - 1] == 46', 'host[n - m - 1] == 45', 1)]),
    ('site_equal_len', [('  if n == m && eq_lower(host, 0, site, 0, m) {', '  if n <= m && eq_lower(host, 0, site, 0, m) {', 1)]),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    only = set(args.only_mutants.split(',')) if args.only_mutants else None
    for name, edits in MUTANTS:
        if only and name not in only:
            continue
        m = src
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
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
    killed = sum(1 for r in results if r['status'] != 'SURVIVED')
    print(f'mutants: {killed}/{len(results)} killed')
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure (fn names and order against hand)
def run_structure():
    pruv = re.findall(r'^(?:pub )?fn (\w+)', (HERE / 'root.pruv').read_text(), re.M)
    hand = re.findall(r'^(?:pub )?fn (\w+)', (HERE / 'hand' / 'claudeargs.rs').read_text(), re.M)
    pub_p = re.findall(r'^pub fn (\w+)', (HERE / 'root.pruv').read_text(), re.M)
    pub_h = re.findall(r'^pub fn (\w+)', (HERE / 'hand' / 'claudeargs.rs').read_text(), re.M)
    same = pruv == hand and pub_p == pub_h
    print(f'structure: {len(pruv)} fns, {len(pub_p)} pub; diff vs hand = {0 if same else 1}'
          + ('' if same else f'\n  pruv {pruv} {pub_p}\n  hand {hand} {pub_h}'))
    return not same


# ---------------------------------------------------------------- perf (smoke only)
def run_perf():
    for backend in args.backends.split(','):
        try:
            exe, err = build_backend(backend)
        except RuntimeError:
            print(f'rs/{backend}: off (harness does not link, see cases)'); continue
        if err:
            print(f'rs/{backend}: off ({json.dumps(err)[:160]})'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], n)] = j
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} rounds, calls per round in the n column (fingerprint4000 and read_context run n/100 and n/10 calls); ratio = Pruv / hand; allocs and peak bytes pruv/hand)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                ok = 'same' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<12} calls={n:<7} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                      f"peak {j['peak_bytes']}/{h['peak_bytes']} {ok}")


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

"""LMAP-EE runner: generated cases (boundaries + random sessions of delegations over every status / mode / result-file /
pid / notice / correction / main-apply / write-op mix) judged by Node on the Lair source at 38275d93, hand Rust and Pruv
compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; a smoke perf cell of notice_groups
(M 1,000 / L 100,000 delegations) and last_attempt_run (L 10,000 runs) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '38275d93'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
LANES = c.PAIRS

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=20000, help='random sessions (B) and texts / run lists (E, C, L)')
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the four src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, HAND = HERE / 'root.pruv', HERE / 'hand/delrestore.rs'

# The exact source lines judged, in order: (path, first line, last line, sha256[:16] of the lines at LAIR_COMMIT).
# delegation-restore.ts 10-32 (clearUnconfirmedCorrection, UnknownReasonKey, clearUnknown, markUnknown) and 51-224
# (CommandResultFile .. recoverDelegationsAtBoot); the left-out 1-9 (imports), 33-50 (processExists, readOutputTail) are
# the stub header. runs.ts 116-125 (endRunOnly, lastAttemptRun), delegation-write.ts 905-906 (LIVE, attemptLive),
# contract.ts 241-252 (runEndOf).
PIECES = [
    ('src/backend/delegation-restore.ts', 10, 32, '2116ac41a0b1ffe9'),
    ('src/backend/delegation-restore.ts', 51, 224, '99e433da48f10f0f'),
    ('src/backend/delegation/runs.ts', 116, 125, 'd61f1f1dc7e6bf8d'),
    ('src/backend/delegation-write.ts', 905, 906, 'ed3189d0fab97c30'),
    ('src/backend/delegation/contract.ts', 241, 252, '73651ab73eb68e0f'),
]
# What the port does not take (README "Not ported"), as stubs the case drives.
HEADER = r'''let ALIVE = new Set<number>(); let FILES: Record<string, string> = {};
export function setWorld(alive: number[], files: Record<string, string>) { ALIVE = new Set(alive); FILES = files; }
const wire = (key: string, args?: unknown) => ({ key, ...(args ? { args } : {}) });
const wireKo = (t: { key: string }) => t.key;
const wireLocal = (_t: unknown, raw: string, _lang: string) => raw;
const isWireText = (v: any) => Boolean(v) && typeof v === 'object' && typeof v.key === 'string';
const readFileSync = (p: string, _enc: string) => { if (Object.hasOwn(FILES, p)) return FILES[p]; throw new Error('ENOENT'); };
function processExists(pid: number): boolean { return ALIVE.has(pid); }
function readOutputTail(_path: string, _chars: number): string { return ''; }
const commandResultFile = (p: string) => p + '.result';
const FIRST_ATTEMPT = 1;
'''
# spec.ts: the port's rules. KD-1: a UTF-16 cut inside a surrogate pair drops the whole pair (TS keeps a lone high
# surrogate, which Buffer writes as EF BF BD). KD-2: a run without attemptId reads as "" (the host passes "").
CUT = ("function cut(s: string, n: number): string { const t = s.slice(0, n); "
       "return t.length === n && s.length > n && /[\\uD800-\\uDBFF]$/.test(t) ? t.slice(0, -1) : t; }")
SPEC_EDITS = [
    ('item.outputFileError = raw.slice(0, 1000);', 'item.outputFileError = cut(raw, 1000);', 1),
    ("fileError: raw.fileError.slice(0, 1000)", "fileError: cut(raw.fileError, 1000)", 1),
    ("item.error = parts.map(part => part.raw).join(' ').slice(0, 4000);", "item.error = cut(parts.map(part => part.raw).join(' '), 4000);", 1),
    ('if (runs![index].attemptId === attemptId)', "if ((runs![index].attemptId ?? '') === attemptId)", 1),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (stub header + the judged lines as of LAIR_COMMIT), spec.ts (lair.ts + SPEC_EDITS + cut)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts, parts = {}, []
    for path, a, b, h in PIECES:
        if path not in texts:
            texts[path] = source_text(path).split('\n')
        w = '\n'.join(texts[path][a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest()[:16] == h, (path, a, b)
        parts.append(w)
    print(f'source: {sum(b - a + 1 for _, a, b, _ in PIECES)} lines in {len(PIECES)} pieces match {LAIR_COMMIT}')
    s = HEADER + '\n' + '\n\n'.join(parts) + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new, k in SPEC_EDITS:
        assert s.count(old) == k, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s + CUT + '\n')
    return dst


# ---------------------------------------------------------------- cases
STATUSES = ['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown']
ATT_STATUSES = STATUSES + ['preparing']
STAGES = ['preparing', 'writing', 'done', 'partial', 'failed', 'interrupted']
ENDS = ['ok', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown', 'reap-failed']
ATT_IDS = ['a1', 'a2', 'a3', '', 'b_é']
EMOJI = '\U0001F600'


def text(r, n):
    """a text of about n UTF-16 units mixing 1-, 2-, 3- and 4-byte characters"""
    out, u = [], 0
    while u < n:
        ch = r.choice(['a', 'a', 'é', '한', EMOJI, ' '])
        out.append(ch)
        u += 2 if ch == EMOJI else 1
    return ''.join(out)


def cut_text(r, limit):
    """texts around a limit, with a pair at the cut sometimes"""
    k = r.random()
    if k < 0.3:
        return 'a' * (limit - 1 + r.randint(0, 2)) + (EMOJI if r.random() < 0.5 else '')
    if k < 0.5:
        return 'a' * (limit - 1) + EMOJI + 'b' * r.randint(0, 3)
    if k < 0.6:
        return ''
    return text(r, r.randint(0, limit + 50) if r.random() < 0.5 else r.randint(limit - 5, limit + 5))


def result_file(r, d):
    """the supervisor's result file for d: usable, or any of the shapes readCommandResult refuses"""
    k = r.random()
    if k < 0.06:
        return r.choice(['', '{', 'null', '0', '"x"', '[]', 'true'])
    raw = {'delegationId': d['id'] if r.random() < 0.93 else r.choice(['other', '', 1]),
           'code': r.choice([0, 0, 0, 1, 2, 137, None, None, 0.0, 2.5, '0', -1])}
    if 'attempt' in d and r.random() < 0.93:
        raw['attempt'] = d['attempt']
    elif r.random() < 0.9:
        raw['attempt'] = r.choice([1, 1, 2, '1', 1.0])
    if r.random() < 0.95:
        raw['reaped'] = r.choice([True, True, True, False, False, 'true', 1])
    if r.random() < 0.8:
        raw['stopReason'] = r.choice(['stop', 'disconnect', None, 'weird', 'stop', 'disconnect'])
    if r.random() < 0.5:
        raw['signal'] = r.choice(['SIGTERM', 'SIGKILL', None, 9])
    if r.random() < 0.4:
        raw['fileError'] = r.choice([cut_text(r, 1000), 'EACCES', '', 3])
        if r.random() < 0.6:
            raw['fileErrorI18n'] = r.choice([{'key': 'k'}, {'key': 3}, 'k', None])
    if r.random() < 0.3:
        raw['tail'] = 'out'
    if r.random() < 0.2:
        raw['truncated'] = True
    if r.random() < 0.3:
        raw['finishedAt'] = r.choice(['2026-12-04T10:00:00.000Z', 'x'])
    return json.dumps(raw, ensure_ascii=False)


def delegation(r, i, files, alive):
    d = {'id': f'd{i}', 'status': r.choice(STATUSES + ['running', 'running', 'running'])}
    d['mode'] = r.choice(['command', 'command', 'write', 'research', 'generate', 'check', None])
    if d['mode'] is None:
        del d['mode']
    if r.random() < 0.3:
        d['attempt'] = r.choice([1, 2])
    if r.random() < 0.4:
        d['deliveredTurnId'] = r.choice(['t1', ''])
    if r.random() < 0.2:
        d['restartQueued'] = r.choice([True, False])
    if r.random() < 0.3:
        d['restartNotice'] = r.choice([True, True, False, 'yes'])
    if r.random() < 0.3:
        d['interruption'] = r.choice(['app-exit', 'app-exit', 'user'])
    if r.random() < 0.3:
        d['correctedAt'] = '2026-12-04T10:00:00.000Z'
    if r.random() < 0.25:
        d['correctionDeliveredTurnId'] = r.choice(['t2', ''])
    if r.random() < 0.3:
        d['stopReason'] = r.choice(['closing', 'timeout', 'user'])
    if r.random() < 0.35:
        ma = {'state': r.choice(['scheduled', 'scheduled', 'done', 'conflict', 'stale', 'failed', 'partial'])}
        if r.random() < 0.7:
            ma['by'] = r.choice(['user', 'auto', 'main', 'request'])
        d['mainApply'] = ma
    pid = r.choice([None, 4242, 4343, 0])
    if pid is not None:
        d[r.choice(['supervisor', 'worker'])] = {'pid': pid}
        if r.random() < 0.5:
            alive.add(pid)
    if r.random() < 0.8:
        d['outputFile'] = r.choice([f'/o/{i}', f'/o/{i}', ''])
        if d['outputFile'] and r.random() < 0.85:
            files[d['outputFile'] + '.result'] = result_file(r, d)
    if r.random() < 0.7:
        d['runs'] = []
        for _ in range(r.randint(0, 4)):
            run = {'id': 'r', 'times': {'assignedAt': 'x'}}
            if r.random() < 0.7:
                run['attemptId'] = r.choice(ATT_IDS[:-1] + ['a1'])
            if r.random() < 0.45:
                run['end'] = r.choice(ENDS)
            d['runs'].append(run)
    if d.get('mode') == 'write' and r.random() < 0.9 or r.random() < 0.05:
        w = {'attempts': [{'id': r.choice(ATT_IDS), 'status': r.choice(ATT_STATUSES)} for _ in range(r.randint(0, 4))]}
        if r.random() < 0.85:
            w['ops'] = [{'id': f'o{k}', 'stage': r.choice(STAGES)} for k in range(r.randint(0, 4))]
        d['write'] = w
    return d


def b_case(r, n=None):
    files, alive = {}, set()
    ds = [delegation(r, i, files, alive) for i in range(r.randint(0, 6) if n is None else n)]
    session = {} if r.random() < 0.03 else {'delegations': ds}
    return {'p': 'B', 'session': session, 'alive': sorted(alive), 'files': files}


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'A', 'status': s} for s in ATT_STATUSES + ['', 'weird']]
    for limit, p in ((1000, 'E'), (4000, 'C')):
        for n in (limit - 2, limit - 1, limit, limit + 1):
            for tail in ('', EMOJI, EMOJI + 'b', 'é', '한'):
                t = 'a' * n + tail
                cases.append({'p': p, 'raw': t, 'i18n': True} if p == 'E' else {'p': p, 'failure': t})
    cases += [{'p': 'E', 'raw': cut_text(r, 1000), 'i18n': r.random() < 0.5} for _ in range(args.random // 10)]
    cases += [{'p': 'C', 'failure': cut_text(r, 4000)} for _ in range(args.random // 20)]
    for _ in range(args.random // 10):
        runs = [({'attemptId': r.choice(ATT_IDS)} if r.random() < 0.8 else {}) for _ in range(r.randint(0, 6))]
        cases.append({'p': 'L', 'runs': None if r.random() < 0.05 else runs, 'id': r.choice(ATT_IDS)})
    cases += [b_case(r) for _ in range(args.random)]
    cases += [b_case(r, r.randint(8, 20)) for _ in range(args.random // 20)]
    return cases


# ---------------------------------------------------------------- harness encoding (README "Entries")
STATUS_CODE = {s: i for i, s in enumerate(ATT_STATUSES)}
MODE_CODE = {'write': 1, 'command': 2}
STAGE_CODE = {s: i for i, s in enumerate(STAGES)}
END_CODE = {s: i for i, s in enumerate(ENDS)}


def hx(s):
    return s.encode('utf-8').hex() or '-'


def ints(v):
    return ','.join(str(x) for x in v) if v else '_'


def texts(v):
    return ','.join(hx(x) for x in v) if v else '_'


def b(v):
    return '1' if v else '0'


def num(v):
    return type(v) in (int, float)


def result_fields(d, files):
    """the readCommandResult shape check as host flags + the fields the port reads"""
    f = files.get(d['outputFile'] + '.result') if d.get('outputFile') else None
    has_file = bool(d.get('outputFile'))
    try:
        raw = json.loads(f) if f is not None else None
        parsed = f is not None
    except ValueError:
        raw, parsed = None, False
    obj = parsed and not (raw is None or raw is False or raw == '' or (num(raw) and raw == 0))  # JS `!raw`
    dct = raw if isinstance(raw, dict) else {}
    id_match = obj and dct.get('delegationId') == d['id'] and isinstance(dct.get('delegationId'), str)
    want = d.get('attempt', 1)
    att = dct.get('attempt')
    attempt_match = obj and num(att) and att == want
    code = dct.get('code', 'absent')
    code_ok = obj and (code is None or (num(code) and float(code).is_integer()))
    reaped_bool = obj and isinstance(dct.get('reaped'), bool)
    stop = {'stop': 1, 'disconnect': 2}.get(dct.get('stopReason') if isinstance(dct.get('stopReason'), str) else None, 0)
    fe = dct.get('fileError')
    fe = fe if isinstance(fe, str) and fe else None
    i18n = dct.get('fileErrorI18n')
    has_i18n = isinstance(i18n, dict) and isinstance(i18n.get('key'), str)
    return [b(has_file), b(obj), b(id_match), b(attempt_match), b(code_ok), b(reaped_bool), stop, b(dct.get('reaped') is True),
            0 if num(code) and code == 0 else -1, b(num(code)), b(isinstance(dct.get('signal'), str)),
            '0 -' if fe is None else f'1 {hx(fe)}', b(has_i18n)]


def item_tokens(d, files, alive):
    mode = d.get('mode')
    pid = (d.get('supervisor') if mode == 'command' else d.get('worker') or {}) or {}
    pid = pid.get('pid')
    ma = d.get('mainApply')
    runs = d.get('runs') or []
    w = d.get('write') if mode == 'write' else None
    return [hx(d['id']), STATUS_CODE[d['status']], MODE_CODE.get(mode, 0), b(d.get('deliveredTurnId')),
            b(d.get('restartQueued')), b(d.get('restartNotice') is True), b(d.get('interruption') == 'app-exit'),
            b('correctedAt' in d), b('correctionDeliveredTurnId' in d),
            -1 if not ma else 0 if ma['state'] == 'scheduled' else 1, 0 if ma and ma.get('by') == 'user' else 1 if ma and ma.get('by') == 'auto' else 2,
            *result_fields(d, files), b(pid is not None), b(pid is not None and pid not in alive),
            {'closing': 1, 'timeout': 2}.get(d.get('stopReason'), 0),
            texts([x.get('attemptId', '') for x in runs]), ints([END_CODE[x['end']] if 'end' in x else -1 for x in runs]),
            b(w), texts([o['id'] for o in (w.get('ops') or [])] if w else []),
            ints([STAGE_CODE[o['stage']] for o in (w.get('ops') or [])] if w else []),
            texts([a['id'] for a in w['attempts']] if w else []), ints([STATUS_CODE[a['status']] for a in w['attempts']] if w else [])]


def harness_line(cs):
    p = cs['p']
    if p == 'A':
        return f"A {STATUS_CODE.get(cs['status'], 8)}"
    if p == 'E':
        return f"E {hx(cs['raw'])} {b(cs['i18n'])}"
    if p == 'C':
        return f"C {hx(cs['failure'])}"
    if p == 'L':
        return f"L {texts([x.get('attemptId', '') for x in cs['runs'] or []])} {hx(cs['id'])}"
    ds = cs['session'].get('delegations') or []
    alive = set(cs['alive'])
    return ' '.join(['B', str(len(ds))] + [str(t) for d in ds for t in item_tokens(d, cs['files'], alive)])


OUTIMPL = 'impl Ints for sol::pruv_owned::PruvOwned<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }'


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--lib', str(LIB)])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'delrestore', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases, ensure_ascii=False))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True,
                       text=True, env={**os.environ, 'TZ': 'UTC'})
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], {}
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd[cs['p']] = kd.get(cs['p'], 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, per = {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; '
              f'KD-1/KD-2 (TS keeps a lone surrogate / never matches an absent attemptId) judged by spec: {sum(kd.values())} {kd}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, json.dumps(cs, ensure_ascii=False)[:900], '\n    want', want[:400], '\n    got ', got[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('closing_exit', 'return pack(INTERRUPTED, 1, 0, 0);', 'return pack(INTERRUPTED, 0, 0, 0);'),
    ('closing_stop', 'if stop_reason == DISCONNECT || (stop_reason == STOP && item_stop_reason == CLOSING) {', 'if stop_reason == DISCONNECT || stop_reason == STOP {'),
    ('worker_gone', 'return pack(UNKNOWN, 0, WORKER_GONE, GONE);', 'return pack(UNKNOWN, 0, WORKER_UNCHECKED, GONE);'),
    ('parts_reaped', 'if reaped == 0 {\n    p = p + 4;', 'if reaped != 0 {\n    p = p + 4;'),
    ('cut_ge', 'if u > limit - n {', 'if u >= limit - n {'),
    ('end_of_5', 'if status == 5 {\n    return 4;', 'if status == 5 {\n    return 5;'),
    ('close_ended', '  if has_run != 0 && run_ended == 0 && (status == UNKNOWN', '  if has_run != 0 && (status == UNKNOWN'),
    ('stale_notice', 'if stale != 0 {\n    return true;', 'if stale != 0 {\n    return false;'),
    ('intr_app_exit', 'if s == INTERRUPTED {\n    return interruption != 0;', 'if s == INTERRUPTED {\n    return true;'),
    ('main_apply_auto', '&& by[i] != BY_USER && by[i] != BY_AUTO {', '&& by[i] != BY_USER {'),
    ('op_writing', '} else if s == OP_WRITING {\n      f = 1;', '} else if s == OP_WRITING {\n      f = 0;'),
    ('live_preparing', 'return status == PREPARING || status == RUNNING;', 'return status == RUNNING;'),
    ('last_run_first', 'string_eq(vec_get::<String>(attempt_ids, k), id) {\n      return k;', 'string_eq(vec_get::<String>(attempt_ids, k), id) {\n      return 0;'),
]
VERIFY_CODES = {'ensures', 'assert', 'requires', 'invariant_entry', 'invariant_preserved', 'decreases', 'call_requires'}


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        if d.exists():
            shutil.rmtree(d)
        d.mkdir(parents=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            # only a verifier diagnostic kills; a compiler that did not run or crashed is BROKEN, not a kill
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code in VERIFY_CODES else f'BROKEN ({str(err)[:160]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.out.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    failed = False
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds)], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); failed = True; continue
        rows = {}
        for line in p.stdout.splitlines():
            j = json.loads(line)
            rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<17} n={n:<7} pruv {j['per_call_ns']:>10} hand {h['per_call_ns']:>10} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")
                failed |= j['check'] != h['check']
    return failed


def check_structure():
    """the pub fn names of root.pruv and the hand, in file order (same entries, same order)"""
    pat = re.compile(r'^pub fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} pub fns in root.pruv, {len(hd)} in hand, '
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

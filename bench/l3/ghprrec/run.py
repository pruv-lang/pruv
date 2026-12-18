"""LMAP-VN differential cases, mutation checks, and performance smoke (Lair src/backend/github.ts prRecord / readPrs)."""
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
COMMIT = 'b62841135'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
BACKEND = 'src/backend/github.ts'
RANGES = [
    (BACKEND, 391, 408, 'f5b52a21d6ab2af3a7d46ddb78c0e7ffc2422063f9217220691f811dede1e892'),
    (BACKEND, 411, 418, '622f58c58e0ada221f8878a56a5a374efa617b79a3a3be72cc34fc4a5498588a'),
    (BACKEND, 420, 420, '22bed89535689939acffef1bcf1115b944ac3bceca9aea94f5c13fa0a0ebfdd1'),
    (BACKEND, 423, 448, '3080d9b053b1eb04e3d1bd8c43e2528b2a9af02cec8c1ac29905e09f0f37cd83'),
    (BACKEND, 477, 492, 'ef8e8d4689f997b8fd170e8a86edc072f668fcabfd8875e6b5f7f6638c9124c4'),
    (BACKEND, 495, 511, '42f682fffb57a0d7f2784e9158b7172b1dcdffbed8881ef086081363f959211d'),
    (BACKEND, 531, 532, '368ff635f88184e8c37cff14eddfc30bd8ce0df50801c02b85a7fa5e077b01a7'),
]
EXPORTS = 'export { isPending, jobIds };'

PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/ghprrec.rs'),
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
    lines = source(copy, BACKEND).split('\n')

    def block(first, last, digest):
        text = '\n'.join(lines[first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{BACKEND}:{first}-{last} differs from Lair {COMMIT}')
        return text

    blocks = [block(*r[1:]) for r in RANGES]
    blocks.append(EXPORTS)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


NAMES = ['build', 'lint', 'test (linux)', 'ci/ext', '', 'é', '😀', 'a b']
URLS = ['https://github.com/o/r/actions/runs/123/job/456', 'https://github.com/o/r/actions/runs/1', 'https://github.com/o/r/actions/runs/12/job/',
        'https://github.com/o/r/actions/runs/x', 'http://github.com/o/r/actions/runs/1', 'https://h/o/r/actions/runs/99/job/7/extra',
        'https://h//r/actions/runs/1', 'https://h/o/r/actions/runs/0012/job/0', 'https://é/o/r/actions/runs/3/job/4', '', 5,
        'https://ci.example.com/build/7', 'https://github.com/o/r/actions/runs/5/job/6?pr=1', 'https://github.com/o/r/pull/1']
TYPES = ['CheckRun', 'StatusContext', 'CheckRun', 'StatusContext', '', 'checkrun', 'CheckRunX', 5, None]
STATUS = ['COMPLETED', 'completed', 'Completed', 'IN_PROGRESS', 'QUEUED', '', 'COMPLETEDX', 5]
CONCLUSIONS = ['SUCCESS', 'success', 'FAILURE', 'TIMED_OUT', 'STARTUP_FAILURE', 'ACTION_REQUIRED', 'CANCELLED', 'SKIPPED', 'NEUTRAL',
               'STALE', '', 'failure ', 5]
CSTATES = ['SUCCESS', 'FAILURE', 'ERROR', 'PENDING', 'EXPECTED', '', 'pending', 'Error', 'UNKNOWN']
# JS toUpperCase maps these to ASCII keywords; the port folds ASCII only (KD).
KD_WORDS = ['ſuccess', 'faılure', 'Completed', 'ſkipped', 'canceİled', 'Pending', 'éxpected']
PR_STATES = ['OPEN', 'CLOSED', 'MERGED', 'OPEN', 'open', '', None, 'DRAFT', 5]
NUMBERS = [1, 2, 42, 7, 0, -1, 2 ** 53 - 1, None, '5', True]
STAMPS = ['2026-12-01T10:00:00Z', '2026-12-01T10:00:01Z', '2025-01-01T00:00:00Z', '2026-12-01T09:59:59Z', '2027-01-01T00:00:00Z', '']
KD_STAMPS = ['2026-12-01T10:00:00.123Z', 'abc', 'B', 'a', '2026-12-01', 5, 'é', '2026-12-01T10:00:00+09:00']
OWNERS = ['head', 'Head', 'HEAD', 'other', '', 'he', 'head/x']
REPOS = ['repo', 'Repo', 'REPO', 'x', '', 'rep', 'repo/']
KD_OWNERS = ['é', 'É', 'İ', 'K', 'heaD']   # K is U+212A KELVIN SIGN: JS lower-cases it to ASCII k
CANON = __import__('re').compile(r'^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ)?$')
MISSING = object()


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def pick(values):
        return rng.choice(values)

    def put(d, key, value):
        if value is not MISSING:
            d[key] = value

    def ascii_text(v):
        return not isinstance(v, str) or v.isascii()

    def rcheck(kd_ok):
        shape = rng.random()
        if shape < 0.08:
            return pick([None, 5, 'x', [], True]), False
        item = {}
        put(item, '__typename', pick(TYPES + [MISSING]))
        put(item, 'name', pick(NAMES + [MISSING, 5]))
        put(item, 'context', pick(NAMES + [MISSING]))
        put(item, 'detailsUrl', pick(URLS + [MISSING]))
        put(item, 'targetUrl', pick(URLS + [MISSING]))
        words = KD_WORDS if kd_ok and rng.random() < 0.15 else []
        put(item, 'status', pick(STATUS + words + [MISSING]))
        put(item, 'conclusion', pick(CONCLUSIONS + words + [MISSING]))
        put(item, 'state', pick(CSTATES + words + [MISSING]))
        if rng.random() < 0.2:
            item['workflowName'] = 'wf'
        kd = not all(ascii_text(item.get(k)) for k in ('status', 'conclusion', 'state'))
        return item, kd

    def rpr(kd_ok, head=None):
        pr, kd = {}, False
        put(pr, 'number', pick(NUMBERS + [MISSING]))
        put(pr, 'state', pick(PR_STATES + [MISSING]))
        put(pr, 'url', pick(['https://github.com/base/repo/pull/1', '', 'é', MISSING]))
        put(pr, 'title', pick(['Add thing', '', '😀 title', MISSING, 5]))
        put(pr, 'isDraft', pick([True, False, 'true', 1, None, MISSING]))
        put(pr, 'baseRefName', pick(['main', '', MISSING]))
        put(pr, 'headRefOid', pick(['abc123', '', MISSING]))
        put(pr, 'reviewDecision', pick(['APPROVED', 'REVIEW_REQUIRED', '', None, MISSING]))
        put(pr, 'mergeable', pick(['MERGEABLE', 'CONFLICTING', '', MISSING]))
        put(pr, 'mergeStateStatus', pick(['CLEAN', 'BLOCKED', '', MISSING]))
        put(pr, 'mergedAt', pick(['2026-12-01T00:00:00Z', '', None, MISSING]))
        put(pr, 'closedAt', pick(['2026-12-02T00:00:00Z', '', None, MISSING]))
        stamps = STAMPS + (KD_STAMPS if kd_ok and rng.random() < 0.3 else [])
        put(pr, 'updatedAt', pick(stamps + [MISSING]))
        roll = rng.random()
        if roll < 0.1:
            put(pr, 'statusCheckRollup', pick([None, MISSING, 'x', {}]))
        else:
            items = []
            for _ in range(rng.randrange(0, 7)):
                item, item_kd = rcheck(kd_ok)
                items.append(item)
                kd |= item_kd
            pr['statusCheckRollup'] = items
        if head is not None:
            owner, repo, branch = head
            put(pr, 'headRepositoryOwner', pick([{'login': owner}, {'login': owner}, None, MISSING, {}]))
            put(pr, 'headRepository', pick([{'name': repo}, {'name': repo}, None, MISSING, {}]))
            put(pr, 'headRefName', pick([branch, branch, branch, 'other', branch + ' ', None, MISSING, 5]))
            if not isinstance(pr.get('updatedAt', ''), str) or not CANON.match(pr.get('updatedAt', '')):
                kd = True
        return pr, kd

    def names_pool():
        return pick([None, [], ['build'], ['build', 'ci/ext'], ['', 'lint', 'é'], NAMES[:]])

    def add_p(pr, kd, names=MISSING, real=MISSING):
        cases.append({'op': 'P', 'pr': pr, 'names': names_pool() if names is MISSING else names,
                      'real': pick(['/work/f', '', '/é']) if real is MISSING else real, 'kd': kd})

    def add_r(head_repo, head_branch, prs, kd, real='/work/f'):
        numbers = {str(p['number']) for p in prs if type(p.get('number')) is int}
        kd |= not head_repo.isascii() or any(not (ascii_text(p.get('headRepositoryOwner', {}).get('login') if isinstance(p.get('headRepositoryOwner'), dict) else '')
                                                  and ascii_text(p.get('headRepository', {}).get('name') if isinstance(p.get('headRepository'), dict) else ''))
                                             for p in prs)
        kd |= any(not isinstance(p.get('updatedAt', ''), str) or not CANON.match(p.get('updatedAt', '')) for p in prs)
        cases.append({'op': 'R', 'headRepo': head_repo, 'headBranch': head_branch, 'real': real, 'prs': prs,
                      'names': {n: names_pool() for n in sorted(numbers)}, 'kd': kd})

    # --- P prRecord: each field boundary on a valid OPEN PR.
    base = {'number': 1, 'state': 'OPEN', 'url': 'u', 'title': 't', 'isDraft': False, 'baseRefName': 'main', 'headRefOid': 'h',
            'reviewDecision': '', 'mergeable': 'MERGEABLE', 'mergeStateStatus': 'CLEAN', 'updatedAt': STAMPS[0], 'statusCheckRollup': []}
    for key, values in (('number', NUMBERS + [MISSING]), ('state', PR_STATES + [MISSING]), ('isDraft', [True, 'true', 1, None, MISSING]),
                        ('mergedAt', ['x', '', None, MISSING]), ('closedAt', ['x', '', None]), ('statusCheckRollup', [None, MISSING, 'x', {}, []]),
                        ('title', [5, None, MISSING, '😀']), ('url', [5, MISSING])):
        for value in values:
            pr = dict(base)
            pr.pop(key, None)
            put(pr, key, value)
            for real in ('/f', ''):
                add_p(pr, False, names=None, real=real)
    # one check of each kind x keyword, names known / unknown / matching
    for typename in TYPES + [MISSING]:
        for status in STATUS:
            for conclusion in CONCLUSIONS:
                item = {'name': 'build', 'context': 'ci/ext', 'detailsUrl': URLS[0], 'targetUrl': URLS[1], 'status': status, 'conclusion': conclusion}
                put(item, '__typename', typename)
                add_p(dict(base, statusCheckRollup=[item]), False, names=['build'])
        for state in CSTATES:
            item = {'context': 'ci/ext', 'targetUrl': URLS[0], 'state': state}
            put(item, '__typename', typename)
            add_p(dict(base, statusCheckRollup=[item]), False, names=pick([None, ['ci/ext'], []]))
    for url in URLS + [MISSING]:
        for typename in ('CheckRun', 'StatusContext'):
            item = {'__typename': typename, 'name': 'n', 'context': 'c'}
            put(item, 'detailsUrl' if typename == 'CheckRun' else 'targetUrl', url)
            put(item, 'targetUrl' if typename == 'CheckRun' else 'detailsUrl', URLS[0])
            add_p(dict(base, statusCheckRollup=[item, item]), False, names=None)
    for word in KD_WORDS:
        for key in ('status', 'conclusion', 'state'):
            item = {'__typename': pick(['CheckRun', 'StatusContext']), 'status': 'COMPLETED', 'conclusion': 'SUCCESS', 'state': 'SUCCESS'}
            item[key] = word
            add_p(dict(base, statusCheckRollup=[item]), True, names=None)
    # summary order: every mix of up to 3 buckets
    kinds = [('COMPLETED', 'SUCCESS'), ('COMPLETED', 'FAILURE'), ('QUEUED', ''), ('COMPLETED', 'CANCELLED'), ('COMPLETED', 'SKIPPED'),
             ('COMPLETED', 'STALE')]
    for a in range(6):
        for b in range(6):
            for c in range(6):
                items = [{'__typename': 'CheckRun', 'name': f'n{i}', 'status': s, 'conclusion': k, 'detailsUrl': URLS[i % 3]}
                         for i, (s, k) in enumerate((kinds[a], kinds[b], kinds[c]))]
                add_p(dict(base, statusCheckRollup=items[:1 + (a + b + c) % 3]), False, names=None)
    # job ids: duplicates and empties
    jobs = [URLS[0], URLS[0], URLS[2], URLS[5], URLS[7], URLS[1]]
    add_p(dict(base, statusCheckRollup=[{'__typename': 'CheckRun', 'detailsUrl': u, 'status': 'QUEUED'} for u in jobs]), False, names=None)

    # --- R readPrs: filter and order.
    for head_repo in ('head/repo', 'Head/Repo', 'HEAD/REPO', '/', 'head/repo/', 'headrepo', '', 'head/re'):
        for owner in OWNERS:
            for repo in REPOS:
                pr = dict(base, headRepositoryOwner={'login': owner}, headRepository={'name': repo}, headRefName='feature')
                add_r(head_repo, 'feature', [pr], False)
    for owner in KD_OWNERS:
        pr = dict(base, headRepositoryOwner={'login': owner}, headRepository={'name': 'repo'}, headRefName='feature')
        add_r('k/repo' if owner == 'K' else owner.lower() + '/repo', 'feature', [pr], True)
        add_r('İ/repo', 'feature', [pr], True)
    for owner_v in ({'login': 'head'}, {'login': None}, {}, None, MISSING):
        for repo_v in ({'name': 'repo'}, {}, None, MISSING):
            pr = dict(base, headRefName='feature')
            put(pr, 'headRepositoryOwner', owner_v)
            put(pr, 'headRepository', repo_v)
            add_r('head/repo', 'feature', [pr], False)
            add_r('/', 'feature', [pr], False)
            add_r('head/', 'feature', [pr], False)
    for ref in ('feature', 'Feature', 'feature ', '', None, MISSING, 5):
        pr = dict(base, headRepositoryOwner={'login': 'head'}, headRepository={'name': 'repo'})
        put(pr, 'headRefName', ref)
        add_r('head/repo', 'feature', [pr], False)
        add_r('head/repo', '', [pr], False)
    # order: every pair / triple of states x stamps (stable ties)
    for s1 in ('OPEN', 'CLOSED', 'MERGED', 'open'):
        for s2 in ('OPEN', 'CLOSED', 'MERGED', 5):
            for t1 in STAMPS:
                for t2 in STAMPS[:4] + ['']:
                    prs = [dict(base, number=n, state=s, updatedAt=t, headRepositoryOwner={'login': 'head'}, headRepository={'name': 'repo'},
                                headRefName='feature') for n, s, t in ((1, s1, t1), (2, s2, t2), (3, 'OPEN', STAMPS[0]))]
                    add_r('head/repo', 'feature', prs, False)
    for stamp in KD_STAMPS:
        prs = [dict(base, number=n, updatedAt=t, headRepositoryOwner={'login': 'head'}, headRepository={'name': 'repo'}, headRefName='feature')
               for n, t in ((1, stamp), (2, STAMPS[0]), (3, ''), (4, 'Z'))]
        add_r('head/repo', 'feature', prs, True)

    fixed = len(cases)
    for _ in range(count):
        if rng.random() < 0.4:
            pr, kd = rpr(True)
            add_p(pr, kd)
        else:
            owner, repo = pick(OWNERS + KD_OWNERS[:2]), pick(REPOS)
            head_repo = pick([f'{owner}/{repo}', f'{owner.upper()}/{repo}', 'head/repo', 'Head/Repo'])
            branch = pick(['feature', 'main', ''])
            prs, kd = [], False
            for _ in range(rng.randrange(0, 7)):
                pr, pr_kd = rpr(True, (pick([owner, owner.upper(), 'other']), pick([repo, repo.upper(), 'x']), branch))
                prs.append(pr)
                kd |= pr_kd
            add_r(head_repo, branch, prs, kd, real=pick(['/work/f', '']))
    return cases, fixed


def text(value):
    return value if isinstance(value, str) else ''


def harness_pr(pr):
    def h(value):
        return value.encode().hex() or '-'

    def oh(value):
        return '~' if value is None else h(value)

    number = pr.get('number')
    out = [str(number) if type(number) is int else '~', h(text(pr.get('state'))), h(text(pr.get('url'))), h(text(pr.get('title'))),
           int(pr.get('isDraft') is True), h(text(pr.get('baseRefName'))), h(text(pr.get('headRefOid'))), h(text(pr.get('reviewDecision'))),
           h(text(pr.get('mergeable'))), h(text(pr.get('mergeStateStatus')))]
    for key in ('mergedAt', 'closedAt'):
        value = pr.get(key)
        if value is not None and not isinstance(value, str):
            raise RuntimeError(f'{key} outside the domain')
        out.append(oh(value))
    out.append(h(text(pr.get('updatedAt'))))
    roll = pr.get('statusCheckRollup')
    items = roll if isinstance(roll, list) else []
    out += [int(isinstance(roll, list)), len(items)]
    for item in items:
        fields = item if isinstance(item, dict) else {}
        out.append(int(isinstance(item, (dict, list))))
        out += [h(text(fields.get(k))) for k in ('__typename', 'name', 'context', 'detailsUrl', 'targetUrl', 'status', 'conclusion', 'state')]
    return out


def names_tokens(names):
    if names is None:
        return ['~']
    return [len(names), *[n.encode().hex() or '-' for n in names]]


def harness_line(case):
    def h(value):
        return value.encode().hex() or '-'

    if case['op'] == 'P':
        fields = [*names_tokens(case['names']), h(case['real']), *harness_pr(case['pr'])]
    else:
        fields = [h(case['headRepo']), h(case['headBranch']), h(case['real']), len(case['prs'])]
        for pr in case['prs']:
            owner = pr.get('headRepositoryOwner')
            repo = pr.get('headRepository')
            login = owner.get('login') if isinstance(owner, dict) else None
            name = repo.get('name') if isinstance(repo, dict) else None
            ref = pr.get('headRefName')
            fields += [h(login if login is not None else ''), h(name if name is not None else ''), h(ref) if isinstance(ref, str) else '~']
            # Host: requiredNames only for OPEN PRs with a number (readPrs line 506 after the line 505 guard).
            number = pr.get('number')
            names = case['names'].get(str(number)) if type(number) is int and pr.get('state') == 'OPEN' else None
            fields += [*names_tokens(names), *harness_pr(pr)]
    return ' '.join(map(str, [case['op'], *fields])) + '\n'


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', HERE / 'judge.mjs', pinned, data, '--count'], env={**os.environ, 'TZ': 'UTC'})
    rows = result.stdout.splitlines()
    if len(rows) != len(cases):
        raise RuntimeError(f'Node produced {len(rows)} answers for {len(cases)} cases')
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}; {result.stderr.strip()} '
          f'(cases where JS and the KD spec disagree)', flush=True)
    return cases, rows, [harness_line(case) for case in cases]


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
        print(f'{name} case {i} {repr(case)[:240]}: expected {repr(want)[:240]}, got {repr(got)[:240]}')
    print(f'{name}: {len(cases)} cases, {len(errors)} differences', flush=True)
    return bool(errors)


MUTANTS = [
    ('state_merged', 'root', 'if string_eq(t, "MERGED") { return Some(State::Merged); }', 'if string_eq(t, "MERGED") { return Some(State::Closed); }'),
    ('required_context', 'root', 'if set_contains::<ref str>(set, raw.context) { required = Required::Yes; }',
     'if set_contains::<ref str>(set, raw.name) { required = Required::Yes; }'),
    ('required_known', 'root', 'if names_known {\n                            if set_contains::<ref str>(set, raw.name)',
     'if !names_known {\n                            if set_contains::<ref str>(set, raw.name)'),
    ('name_kind', 'root', 'if run_now { name = string_from(raw.name); } else { name = string_from(raw.context); }',
     'if run_now { name = string_from(raw.context); } else { name = string_from(raw.name); }'),
    ('run_url', 'root', 'match action_ids(raw.details_url)', 'match action_ids(raw.target_url)'),
    ('job_span', 'root', 'let v2: ref str = subview(raw.details_url, job.start, job.end); job_id = Some(string_from(v2));',
     'let v2: ref str = subview(raw.details_url, job.start, job.end); run_id = Some(string_from(v2));'),
    ('summary_known', 'root', 'summarize_checks(buckets, pr.has_rollup)', 'summarize_checks(buckets, true)'),
    ('bucket_code', 'root', 'Bucket::Fail => { return 1; },', 'Bucket::Fail => { return 2; },'),
    ('draft', 'root', 'is_draft: pr.is_draft,', 'is_draft: false,'),
    ('merged_from', 'root', 'merged_at: merged_of(pr)', 'merged_at: closed_of(pr)'),
    ('url_field', 'root', 'url: string_from(pr.url)', 'url: string_from(pr.title)'),
    ('folder_empty', 'root', 'if len(folder) > 0 { folder_out', 'if len(folder) >= 0 { folder_out'),
    ('repo_slash', 'root', 'u8(head_repo[o]) == 47', 'u8(head_repo[o]) == 45'),
    ('repo_fold', 'root', 'if fold(u8(a[a0 + j])) != fold(u8(b[b0 + j])) { return false; }', 'if u8(a[a0 + j]) != u8(b[b0 + j]) { return false; }'),
    ('head_branch', 'root', 'if string_eq(h, head_branch) {', 'if true {'),
    ('open_first', 'root', 'if a.open && !b.open { return -1; }', 'if a.open && !b.open { return 1; }'),
    ('updated_desc', 'root', 'return str_cmp(b.updated, a.updated);', 'return str_cmp(a.updated, b.updated);'),
    ('sort_removed', 'root', 'vec_sort_by::<Key>(inout keys, by_open_updated);', ''),
    ('open_state', 'root', 'open: string_eq(pr.state, "OPEN")', 'open: string_eq(pr.state, "CLOSED")'),
    ('pending_bucket', 'root', 'bucket == Bucket::Pending { return true; }', 'bucket == Bucket::Fail { return true; }'),
    ('job_dedup', 'root', 'if len(job) > 0 && !set_contains::<String>(seen, job) {', 'if len(job) > 0 {'),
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
    with TemporaryDirectory(dir=HERE, prefix='.ghprrec-') as directory:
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

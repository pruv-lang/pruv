"""LMAP-DL runner: generated cases (boundaries + random) judged by Node on the Lair source at 2b94c19e through the spec
judge (KD-1, KD-2), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; perf smoke cells (M/L).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells N,N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '2b94c19e'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=21)
ap.add_argument('--cells', default='1000,100000', help='perf cells: card ids (M, L)')
ap.add_argument('--lair-copy', help='a folder holding src/logic/board-changes.ts at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/boardchg.rs'

# The exact source lines judged, each asserted once against the file at LAIR_COMMIT: board-changes.ts line 3 (isId) and
# lines 5-44 (boardChanges), i.e. the whole file but the type-only import. The types sit in type positions and are stripped.
SRC = 'src/logic/board-changes.ts'
PIECES = [
    "export const isId = (value: unknown): value is string => typeof value === 'string' && value.length > 0;",
    '''/** 성공한 변경 요청(실행부 요청 칸 이름 그대로)과 그 결과로 알림을 만든다. 카드 추가·글 저장은 보드 revision 을 모르면 0 이다(받는 쪽이 카드만 다시 읽는다). */
export function boardChanges(request: Record<string, unknown>, result: unknown): BoardChange[] {
  const { boardId, cardIds: requested, fromBoardId, toBoardId } = request;
  switch (request.kind) {
    case 'board-create': case 'board-rename': case 'board-duplicate': case 'board-delete':
      return [{ boardId: null, revision: 0 }];
    case 'board-add-text': case 'board-add-image': case 'board-save-text': case 'board-set-thumb': {
      const card = result as BoardCard | null;
      return card && isId(card.boardId) && isId(card.id) ? [{ boardId: card.boardId, revision: 0, cardIds: [card.id] }] : [];
    }
    case 'board-move': {
      const moved = result as (BoardMoveResult & { truncated?: true }) | null;
      const cardIds = [...(moved?.applied ?? []).map(item => item.id), ...(moved?.conflicts ?? []).map(card => card.id)];
      // AI 경로 결과(forAi)는 목록이 잘릴 수 있다(truncated). 그때는 카드 번호 없이 보드 하나를 다시 읽게 알린다.
      if (moved?.truncated) return isId(boardId) ? [{ boardId, revision: moved.revision }] : [];
      return isId(boardId) && moved && cardIds.length ? [{ boardId, revision: moved.revision, cardIds }] : [];
    }
    case 'board-delete-cards': {
      const revision = (result as { revision?: unknown } | null)?.revision;
      const cardIds = Array.isArray(requested) ? requested.filter(isId) : [];
      return isId(boardId) ? [{ boardId, revision: typeof revision === 'number' ? revision : 0, cardIds }] : [];
    }
    case 'board-restore-cards': {
      // 화면 경로 결과는 되살린 카드 배열, AI 경로(forAi)는 { restoredCount, cards(앞부분), truncated? } 다.
      const restored = Array.isArray(result) ? null : result as { restoredCount?: unknown; cards?: unknown; truncated?: unknown } | null;
      const list = Array.isArray(result) ? result : Array.isArray(restored?.cards) ? restored.cards : [];
      const cardIds = (list as BoardCard[]).map(card => card?.id).filter(isId);
      if (restored?.truncated === true) return isId(boardId) ? [{ boardId, revision: 0 }] : [];
      return isId(boardId) && cardIds.length ? [{ boardId, revision: 0, cardIds }] : [];
    }
    case 'board-transfer': {
      const revision = (result as { revision?: unknown } | null)?.revision;
      const cardIds = Array.isArray(requested) ? requested.filter(isId) : [];
      // 실행부가 받는 쪽 revision 만 돌려준다. 보내는 쪽은 모르므로 0.
      return [...(isId(fromBoardId) ? [{ boardId: fromBoardId, revision: 0, cardIds }] : []),
        ...(isId(toBoardId) ? [{ boardId: toBoardId, revision: typeof revision === 'number' ? revision : 0, cardIds }] : [])];
    }
    default: return [];
  }
}''',
]


def source_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / SRC).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SRC}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts: the judged lines as of LAIR_COMMIT"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_text().split('\n')
    for w in PIECES:
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (w[:60], hits)
    print(f'source: {sum(w.count(chr(10)) + 1 for w in PIECES)} lines in {len(PIECES)} pieces match {LAIR_COMMIT} once each')
    (dst / 'lair.ts').write_text('\n\n'.join(PIECES) + '\n')
    return dst


# ---------------------------------------------------------------- values (judge.mjs valueOf) and the host's reading
KINDS = ['board-create', 'board-rename', 'board-duplicate', 'board-delete', 'board-add-text', 'board-add-image',
         'board-save-text', 'board-set-thumb', 'board-move', 'board-delete-cards', 'board-restore-cards', 'board-transfer']
KIND_MISSES = ['', 'board', 'Board-move', 'board-move ', ' board-move', 'board-moves', 'board-transfe', 'board_move',
               'board-restore-card', 'board-delete-card', '보드-이동', 'board-create\x00']
U, N, T, Z = ['u'], ['n'], ['t'], ['z']


def S(s):
    return ['s', s.encode('utf-8').hex() or '-']


def I(n):
    return ['i', n]


def A(xs):
    return ['a', xs]


def O(**f):
    return ['obj', f]


ID_STRINGS = ['b1', 'board-1', 'x', '보드', 'card-🙂', ' ', '0']
ID_VALUES = [S(s) for s in ID_STRINGS] + [S(''), U, N, I(7), I(0), T, Z, O(id=S('b1')), A([S('b1')])]
REVS = [I(0), I(1), I(42), I(-5), I(2 ** 53 - 1), I(-(2 ** 53 - 1)), ['f', 1.5], ['f', -0.25], ['nan'], ['inf'], ['ninf'],
        S('3'), S(''), N, U, T, Z]
TRUNCS = [T, Z, U, N, I(1), I(0), S('yes'), S(''), O(), A([])]


def is_str(v):
    return v[0] == 's'


def text(v):
    return bytes.fromhex(v[1]).decode('utf-8') if v[0] == 's' and v[1] != '-' else ''


def get(v, field):
    return v[1].get(field, U) if v[0] == 'obj' else U


def truthy(v):
    k = v[0]
    if k in ('u', 'n', 'z', 'nan'):
        return False
    if k == 's':
        return v[1] != '-'
    if k in ('i', 'f'):
        return v[1] != 0
    return True


def hd(s):
    return s.encode('utf-8').hex() or '-'


def flag_list(vals):
    return 'L' + '/'.join(f'{int(is_str(v))}:{hd(text(v))}' for v in vals)


def host_line(cs):
    """the B line: what the host reads off the request / result (README); the harness computes the kind code"""
    rq, rs = cs['request'], cs['result']
    kind = get(rq, 'kind')
    f = [str(int(is_str(kind))), hd(text(kind))]
    for name in ('boardId', 'fromBoardId', 'toBoardId'):
        v = get(rq, name)
        f += [str(int(is_str(v))), hd(text(v))]
    req = get(rq, 'cardIds')
    f += [str(int(req[0] == 'a')), flag_list(req[1] if req[0] == 'a' else [])]
    for name in ('boardId', 'id'):
        v = get(rs, name)
        f += [str(int(is_str(v))), hd(text(v))]
    for name in ('applied', 'conflicts'):
        items = get(rs, name)
        # a move item's id that is not a string is '' (KD-2)
        f.append('L' + '/'.join(hd(text(get(it, 'id'))) for it in (items[1] if items[0] == 'a' else [])))
    rev = get(rs, 'revision')
    f += ['1', str(rev[1])] if rev[0] == 'i' else ['0', '0']
    tr = get(rs, 'truncated')
    f.append('1' if tr == T else '2' if truthy(tr) else '0')
    f.append(str(int(rs[0] == 'a')))
    lst = rs[1] if rs[0] == 'a' else get(rs, 'cards')[1] if get(rs, 'cards')[0] == 'a' else []
    f.append(flag_list([get(el, 'id') for el in lst]))
    return 'B ' + ' '.join(f)


def harness_line(cs):
    if cs['p'] == 'K':
        v = cs['value']
        return f'K {int(is_str(v))} {hd(text(v))}'
    return host_line(cs)


# ---------------------------------------------------------------- cases
def b_case(request, result):
    return {'p': 'B', 'request': request, 'result': result}


def r_id(r, p_str=0.7):
    return S(r.choice(ID_STRINGS)) if r.random() < p_str else r.choice(ID_VALUES)


def r_ids(r, n=None):
    n = r.choice([0, 1, 2, 3, 5, 8]) if n is None else n
    return [r_id(r, 0.6) for _ in range(n)]


def r_card(r):
    k = r.random()
    return N if k < 0.1 else I(3) if k < 0.15 else S('c') if k < 0.18 else O(id=r_id(r, 0.6), boardId=r_id(r))


def r_result(r):
    k = r.random()
    if k < 0.05:
        return r.choice([U, N, I(7), S('x'), T, Z])
    if k < 0.2:
        return A([r_card(r) for _ in range(r.choice([0, 1, 2, 4, 7]))])
    f = {}
    for name, p, gen in (('boardId', 0.5, lambda: r_id(r)), ('id', 0.5, lambda: r_id(r)),
                         ('applied', 0.5, lambda: A([O(id=r_id(r, 0.8)) for _ in range(r.choice([0, 1, 2, 3, 6]))])),
                         ('conflicts', 0.4, lambda: A([O(id=r_id(r, 0.8)) for _ in range(r.choice([0, 1, 2, 4]))])),
                         ('revision', 0.7, lambda: r.choice(REVS)), ('truncated', 0.4, lambda: r.choice(TRUNCS)),
                         ('cards', 0.4, lambda: A([r_card(r) for _ in range(r.choice([0, 1, 3, 5]))]) if r.random() < 0.8
                          else r.choice([N, O(), S('c'), I(2)])),
                         ('restoredCount', 0.2, lambda: I(r.randrange(10)))):
        if r.random() < p:
            f[name] = gen()
    return ['obj', f]


def r_kind(r):
    k = r.random()
    return S(r.choice(KINDS)) if k < 0.85 else S(r.choice(KIND_MISSES)) if k < 0.95 else r.choice([U, N, I(8), T])


def r_request(r, kind=None):
    f = {'kind': kind or r_kind(r)}
    for name in ('boardId', 'fromBoardId', 'toBoardId'):
        if r.random() < 0.85:
            f[name] = r_id(r, 0.8)
    k = r.random()
    if k < 0.7:
        f['cardIds'] = A(r_ids(r))
    elif k < 0.85:
        f['cardIds'] = r.choice([N, S('c1'), O(), I(1)])
    return ['obj', f]


def pins():
    out = [{'p': 'K', 'value': S(s)} for s in KINDS + KIND_MISSES]
    out += [{'p': 'K', 'value': v} for v in ID_VALUES]
    board = S('b1')
    results = [N, U, I(7), A([]), A([O(id=S('c1')), N, O(id=I(5)), O(id=S('')), O(id=S('c2'))]),
               O(boardId=S('b9'), id=S('c1')), O(boardId=S(''), id=S('c1')), O(boardId=S('b9'), id=S('')),
               O(boardId=I(1), id=S('c1')), O(boardId=S('b9'), id=N),
               O(applied=A([O(id=S('c1'))]), conflicts=A([O(id=S('c2'))]), revision=I(4)),
               O(applied=A([]), conflicts=A([]), revision=I(4)), O(applied=A([O(id=S('c1'))]), revision=['f', 2.5]),
               O(applied=A([O(id=S('c1'))]), conflicts=A([O(id=I(9))]), revision=U),
               O(applied=A([]), truncated=T, revision=I(6)), O(truncated=T), O(truncated=I(1), revision=I(3)),
               O(truncated=S('yes'), revision=S('7')),
               O(revision=I(11)), O(revision=['nan']), O(revision=['inf']), O(revision=S('11')),
               O(cards=A([O(id=S('c3')), O(id=S(''))]), truncated=T), O(cards=A([O(id=S('c3'))]), truncated=I(1)),
               O(cards=A([O(id=S('c3'))])), O(cards=A([N, O(id=I(3))])), O(cards=O(), truncated=Z), O(restoredCount=I(2))]
    reqs = [A([S('c1'), S(''), I(3), N, S('c2')]), A([]), A([S('')]), N, S('c1'), A([S('c1')] * 3)]
    for kind in [S(k) for k in KINDS] + [S('board'), S(''), U, N, I(8)]:
        for res in results:
            for bid in (board, S(''), U, I(1)):
                out.append(b_case(O(kind=kind, boardId=bid, cardIds=reqs[0], fromBoardId=S('f1'), toBoardId=S('t1')), res))
        for req in reqs:
            for fr, to in ((S('f1'), S('t1')), (S('f1'), S('')), (U, S('t1')), (N, I(2)), (S(''), S(''))):
                out.append(b_case(O(kind=kind, boardId=board, cardIds=req, fromBoardId=fr, toBoardId=to),
                                  O(revision=I(8), applied=A([O(id=S('c1'))]))))
    # no request fields at all, the result an array of cards with a truncated flag that is not read
    out.append(b_case(O(kind=S('board-restore-cards'), boardId=board), A([O(id=S('c1'), truncated=T)])))
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = pins()
    for _ in range(args.random):
        if r.random() < 0.03:
            cases.append({'p': 'K', 'value': r_kind(r) if r.random() < 0.6 else r_id(r)})
        else:
            cases.append(b_case(r_request(r), r_result(r)))
    return cases


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    mf = root.parent / 'pruv.json'
    mf.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return mf


OUTIMPL = 'impl Ints for sol::pruv_owned::PruvOwned<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }'


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'boardchg', str(out))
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
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [l.split('\t') for l in p.stdout.split('\n')[:-1]]
    assert len(rows) == len(cases), (len(rows), len(cases))
    tags = {}
    for _, t in rows:
        for x in filter(None, t.split('+')):
            tags[x] = tags.get(x, 0) + 1
    kinds = {}
    for cs, (want, _) in zip(cases, rows):
        if cs['p'] == 'B':
            k = get(cs['request'], 'kind')
            name = text(k) if is_str(k) and text(k) in KINDS else 'default'
            kinds[name] = kinds.get(name, 0) + 1
    print(f'cases: {len(cases)}; spec judge applied {tags or "nowhere"}; per kind {kinds}')
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, [w for w, _ in rows]


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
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
                diffs.append((lane, cs, want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, json.dumps(cs)[:400], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('kind_name', '"board-restore-cards", "board-transfer"];', '"board-restore-card", "board-transfer"];'),
    ('is_id_empty', '  return is_string != 0 && len(value) > 0;', '  return is_string != 0 && len(value) >= 0;'),
    ('board_range', '  if kind >= 0 && kind <= 3 {', '  if kind >= 0 && kind <= 4 {'),
    ('move_rev', '''      out = vec_push::<i64>(move out, revision);
      out = vec_push::<i64>(move out, 2);''', '''      out = vec_push::<i64>(move out, 0);
      out = vec_push::<i64>(move out, 2);'''),
    ('move_truncated', '    if truncated != 0 {\n      if is_id(board_is, board) {',
     '    if truncated == 1 {\n      if is_id(board_is, board) {'),
    ('restore_exact_true', 'if result_is_array == 0 && truncated == 1 {', 'if result_is_array == 0 && truncated != 0 {'),
    ('transfer_from_rev', '''      out = vec_push::<i64>(move out, 3);
      out = vec_push::<i64>(move out, 0);
      out = vec_push::<i64>(move out, 3);''', '''      out = vec_push::<i64>(move out, 3);
      out = vec_push::<i64>(move out, revision);
      out = vec_push::<i64>(move out, 3);'''),
    ('ids_req_filter', 'if is_id(req_is[i], vec_get::<String>(req, i)) {', 'if req_is[i] != 0 {'),
    # (`len(list[i]) > 0` without the flag is equivalent here: the host gives a non-string id as '', so it is not used)
    ('ids_list_filter', 'if is_id(list_is[i], vec_get::<String>(list, i)) {', 'if list_is[i] >= 0 {'),
    ('ids_applied_first', 'out = vec_push::<String>(move out, own(vec_get::<String>(applied, i)));',
     'out = vec_push::<String>(move out, own(vec_get::<String>(applied, 0)));'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            diffs, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (hand and Pruv alternating, median ns per call over {args.rounds} '
              f'rounds; one call = one kind of -1..11; ratio = Pruv / hand; allocs per round Pruv/hand)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<13} n={n:<7} pruv {j['per_call_ns']:>12} hand {h['per_call_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd_ = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd_)} in hand, '
          + ('same names in the same order' if pv == hd_ else f'DIFFER {pv} != {hd_}'))
    return pv != hd_


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)

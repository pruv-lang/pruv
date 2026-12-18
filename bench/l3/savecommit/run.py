"""LMAP-EW runner: generated cases (scripted file-system worlds for saveBytes over create / replace with every fs step
failing or answering off-identity, parseSaveTarget values, assertNotSource pairs, refusedBeforeWrite errors) judged by
Node on the Lair source at 5ee126a9, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; smoke perf
cells decimal_ok (L 100,000 texts), target_code (L 100,000 targets) and replace_code (M 1,000) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '5ee126a9'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
LANES = c.PAIRS

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=20000, help='random save worlds (S); T / A / R get a fraction')
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding src/backend/save-commit.ts at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, HAND = HERE / 'root.pruv', HERE / 'hand/savecommit.rs'

# The exact source lines judged: save-commit.ts 14-190 (the SAVE_* codes .. saveBytes). The left-out 1-13 (header comment
# and imports) are the stub header.
PIECES = [('src/backend/save-commit.ts', 14, 190, 'aece436a82203068')]
# What the port does not take (README "Not ported"), as a scripted world the case drives.
HEADER = r'''let W: Record<string, any[]> = {}; let TRACE: string[] = [];
export function setWorld(w: Record<string, any[]>) { W = structuredClone(w); TRACE = []; }
export function trace(): string { return TRACE.join(','); }
type BigIntStats = any; type FileHandle = any; type SaveExpected = any; type SaveTarget = any;
const randomUUID = () => 'u';
const constants = { O_RDONLY: 0, O_WRONLY: 1, O_CREAT: 64, O_EXCL: 128, O_NOFOLLOW: 256 };
const dirname = (p: string) => p.slice(0, p.lastIndexOf('/'));
const join = (a: string, b: string) => a + '/' + b;
const wire = (key: string, args?: unknown) => ({ key, ...(args ? { args } : {}) });
const wireKo = (t: { key: string }) => t.key;
export class WireError extends Error {
  readonly i18n: any;
  readonly code?: string;
  constructor(text: any, sentence?: string, code?: string) {
    super(sentence ?? wireKo(text));
    this.i18n = text;
    if (code) this.code = code;
  }
}
const which = (p: string) => p === '/w/out.bin' ? 'D' : p === '/w' ? 'F' : 'T';
function step(name: string, q: string, dflt: unknown): any {
  TRACE.push(name);
  const a = W[q]?.length ? W[q].shift() : dflt;
  if (typeof a === 'string' && a !== 'ok') throw Object.assign(new Error(a), { code: a });
  return a;
}
const stat = (a: any) => ({ dev: BigInt(a.dev), ino: BigInt(a.ino), size: BigInt(a.size), mtimeNs: BigInt(a.mtime),
  ctimeNs: BigInt(a.ctime), mode: BigInt(a.mode), isFile: () => a.kind === 'f', isDirectory: () => a.kind === 'd',
  isSymbolicLink: () => a.kind === 'l' });
async function lstat(p: string, _o?: unknown) { const x = 'l' + which(p); return stat(step(x, x, 'ENOENT')); }
async function isPlainPath(p: string) { TRACE.push('p' + which(p)); return (W.P?.length ? W.P.shift() : true) === true; }
async function open(p: string, _f: number, _m?: number) {
  const x = which(p);
  step('o' + x, 'o' + x, 'ok');
  if (x === 'D') return { close: async () => { step('cD', 'cD', 'ok'); } };
  if (x === 'F') return { sync: async () => { step('fs', 'fs', 'ok'); }, close: async () => { step('fc', 'fc', 'ok'); } };
  return { sync: async () => { step('hs', 'hs', 'ok'); }, stat: async (_o?: unknown) => stat(step('ht', 'ht', 'ENOENT')),
    chmod: async (m: number) => { step('hm' + m, 'hm', 'ok'); }, close: async () => { step('hc', 'hc', 'ok'); },
    writeFile: async (_b: unknown) => { step('hw', 'hw', 'ok'); } };
}
async function link(_a: string, _b: string) { step('k', 'k', 'ok'); }
async function rename(_a: string, _b: string) { step('r', 'r', 'ok'); }
async function unlink(_a: string) { step('u', 'u', 'ok'); }
'''
# spec.ts: the port's rules. No KD rows: every TS behaviour reached by the cases is intent (README "Behaviour").
SPEC_EDITS = []


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (stub header + the judged lines as of LAIR_COMMIT), spec.ts (lair.ts + SPEC_EDITS)"""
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
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
ERRS = ['ENOENT', 'ENOTDIR', 'EACCES', 'EPERM', 'EBUSY', 'EEXIST', 'EIO', 'EXDEV']
KEYS = ['lF', 'lD', 'lT', 'P', 'oD', 'cD', 'oT', 'oF', 'hs', 'ht', 'hm', 'hc', 'hw', 'fs', 'fc', 'k', 'r', 'u']
PARENT = ('11', '2')
TEMP = ('11', '777')


def st(kind, dev, ino, size=0, mtime=5, ctime=6, mode=0o100644):
    return {'kind': kind, 'dev': str(dev), 'ino': str(ino), 'size': str(size), 'mtime': str(mtime), 'ctime': str(ctime),
            'mode': str(mode)}


def happy(create, size, exp):
    """the queues of a save that succeeds (TS order)"""
    folder = st('d', *PARENT, 4096)
    temp0, temp = st('f', *TEMP, 0), st('f', *TEMP, size)
    dest = st('f', *exp) if exp else None
    w = {k: [] for k in KEYS}
    w['lF'] += [folder, folder]
    w['P'] += [True, True, True]
    if create:
        w['lD'] += ['ENOENT', temp]
        w['lT'] += [temp, 'ENOENT']
        w['ht'] += [temp0, temp]
    else:
        w['lD'] += [dest, dest, dest, temp]
        w['oD'] += ['ok'] * 3
        w['cD'] += ['ok'] * 3
        w['ht'] += [temp0, temp, temp]
        w['lT'] += [temp]
    return w


def perturb(r, v):
    if isinstance(v, bool):
        return not v
    if isinstance(v, dict):
        k = r.random()
        if k < 0.3:
            return r.choice(ERRS)
        v = dict(v)
        if k < 0.5:
            v['kind'] = r.choice(['f', 'd', 'l', 'o'])
        else:
            f = r.choice(['dev', 'ino', 'size', 'mtime', 'ctime'])
            v[f] = str(int(v[f]) + r.choice([1, 10, 2 ** 64]))
        return v
    if v == 'ENOENT' and r.random() < 0.5:
        return st(r.choice(['f', 'f', 'd', 'l']), 11, r.choice([777, 5, 9]), r.randint(0, 3))
    return r.choice(ERRS)


def s_case(r):
    create = r.random() < 0.5
    size = r.choice([0, 1, 3, 4096, 10 ** 6])
    exp = None
    if not create:
        exp = (r.choice(['11', '12', str(2 ** 64 + 3)]), r.choice(['5', '9', str(2 ** 63)]), r.randint(0, 9), r.choice([5, 10 ** 18 + 7]), 6)
    w = happy(create, size, exp)
    p = r.choice([0.0, 0.02, 0.06, 0.12, 0.3])
    for k in KEYS:
        w[k] = [perturb(r, v) if r.random() < p else v for v in w[k]]
        if r.random() < p:
            w[k].append(r.choice(ERRS) if k not in ('P',) else False)
        if k in ('oD', 'cD', 'oT', 'oF', 'hs', 'hm', 'hc', 'hw', 'fs', 'fc', 'k', 'r', 'u') and r.random() < p:
            w[k].insert(0, r.choice(ERRS))
    if create:
        target = {'mode': 'create'}
    else:
        e = [str(x) for x in exp]
        if r.random() < 0.08:
            e[r.randrange(5)] = '0' + e[r.randrange(5)]  # a leading zero never matches String(bigint)
        target = {'mode': 'replace', 'expected': dict(zip(['dev', 'ino', 'size', 'mtimeNs', 'ctimeNs'], e))}
    return {'p': 'S', 'world': w, 'size': size, 'target': target}


DIGITS = ['0', '7', '12', '007', '9' * 40, '9' * 41, '1' * 39, '', ' 1', '1 ', '1\n', '+1', '-1', '1.0', '1e3', '١٢', '１',
          'x', '0x1f', '18446744073709551616']


def field(r):
    k = r.random()
    if k < 0.75:
        return r.choice(DIGITS) if r.random() < 0.5 else str(r.randint(0, 10 ** r.randint(1, 41)))
    return r.choice([None, 5, True, [], {}, {'$undef': 1}])


def t_value(r):
    k = r.random()
    if k < 0.06:
        return r.choice([None, {'$undef': 1}, 0, '', 'replace', 5, False, []])
    v = {}
    if r.random() < 0.95:
        v['mode'] = r.choice(['create', 'replace', 'replace', 'replace', 'Replace', None, 1])
    if r.random() < 0.92:
        e = r.choice([{}, {}, {}, {}, None, [], 'x', 3])
        if isinstance(e, dict):
            for key in ['dev', 'ino', 'size', 'mtimeNs', 'ctimeNs']:
                if r.random() < 0.96:
                    e[key] = field(r) if r.random() < 0.3 else str(r.randint(0, 10 ** r.randint(1, 40)))
            if r.random() < 0.2:
                e['extra'] = 'x'
        v['expected'] = e
    return v


def a_case(r):
    dev, ino = r.choice([0, 11, 2 ** 64]), r.choice([1, 777, 2 ** 70])
    if r.random() < 0.3:
        return {'p': 'A', 'target': {'mode': 'create'}, 'dev': str(dev), 'ino': str(ino)}
    ed = str(dev) if r.random() < 0.7 else r.choice(['0' + str(dev), str(dev + 1), '12'])
    ei = str(ino) if r.random() < 0.7 else r.choice(['0' + str(ino), str(ino + 1), '778'])
    return {'p': 'A', 'target': {'mode': 'replace', 'expected': {'dev': ed, 'ino': ei, 'size': '1', 'mtimeNs': '1', 'ctimeNs': '1'}},
            'dev': str(dev), 'ino': str(ino)}


SAVE = ['save-conflict', 'save-target-changed', 'save-not-file', 'save-busy', 'save-unconfirmed', 'save-same-source',
        'save-verify-failed', 'save-refused']


def r_case(r):
    k = r.random()
    code = r.choice(SAVE + ['other', 'EACCES', None, None])
    if k < 0.4:
        e = {'k': 'wire', 'key': r.choice(['wireWork.save.busy', 'x.y']), 'sentence': r.choice([None, '문장 하나', 'plain']), 'code': code}
    elif k < 0.75:
        e = {'k': 'err', 'message': r.choice(['boom', '', '권한 없음']), 'code': code}
    elif k < 0.9:
        e = {'k': 'val', 'v': r.choice(['x', None, 5, True, ''])}
    else:
        e = {'k': 'obj', 'code': r.choice(SAVE + [5, 'zz'])}
    return {'p': 'R', 'error': e}


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for create in (True, False):  # the clean worlds
        exp = None if create else ('11', '5', 3, 5, 6)
        cases.append({'p': 'S', 'world': happy(create, 3, exp), 'size': 3,
                      'target': {'mode': 'create'} if create else {'mode': 'replace', 'expected': {'dev': '11', 'ino': '5', 'size': '3', 'mtimeNs': '5', 'ctimeNs': '6'}}})
    cases += [{'p': 'T', 'value': {'mode': 'replace', 'expected': {k: d for k in ['dev', 'ino', 'size', 'mtimeNs', 'ctimeNs']}}} for d in DIGITS]
    cases += [{'p': 'R', 'error': {'k': 'err', 'message': 'm', 'code': s}} for s in SAVE + ['other']]
    cases += [s_case(r) for _ in range(args.random)]
    cases += [{'p': 'T', 'value': t_value(r)} for _ in range(args.random // 4)]
    cases += [a_case(r) for _ in range(args.random // 20)]
    cases += [r_case(r) for _ in range(args.random // 20)]
    return cases


# ---------------------------------------------------------------- harness encoding (README "Entries")
def hx(s):
    return s.encode('utf-8').hex() or '-'


def b(v):
    return '1' if v else '0'


def answer(v):
    if isinstance(v, bool):
        return 'T' if v else 'F'
    if isinstance(v, dict):
        return '.'.join([v['kind'], v['dev'], v['ino'], v['size'], v['mtime'], v['ctime'], v['mode']])
    return v


def js_str(v):
    """String(v) for the case values"""
    if v is None:
        return 'null'
    if v is True:
        return 'true'
    if v is False:
        return 'false'
    if isinstance(v, (dict, list)):
        return '[object Object]'
    return str(v)


def target_tokens(t):
    if t['mode'] == 'create':
        return ['0'] + ['-'] * 5
    e = t['expected']
    return ['10'] + [hx(e[k]) for k in ['dev', 'ino', 'size', 'mtimeNs', 'ctimeNs']]


def harness_line(cs):
    p = cs['p']
    if p == 'S':
        w = cs['world']
        return ' '.join(['S', str(cs['size'])] + target_tokens(cs['target'])
                        + [','.join(answer(v) for v in w[k]) or '_' for k in KEYS])
    if p == 'T':
        v = cs['value']
        nullish = v is None or (isinstance(v, dict) and v.get('$undef'))
        item = v if isinstance(v, dict) and not nullish else {}
        mode = {'create': 1, 'replace': 2}.get(item.get('mode') if isinstance(item.get('mode'), str) else None, 0)
        e = item.get('expected')
        obj = isinstance(e, (dict, list)) and not (isinstance(e, dict) and e.get('$undef'))
        ed = e if isinstance(e, dict) else {}
        toks = ['T', b(nullish), str(mode), b(obj)]
        for key in ['dev', 'ino', 'size', 'mtimeNs', 'ctimeNs']:
            f = ed.get(key)
            # a non-string field still hands over its text form (5 -> '5', which DECIMAL accepts), so is_text decides
            text = f if isinstance(f, str) else str(f) if isinstance(f, int) and not isinstance(f, bool) else ''
            toks += [b(isinstance(f, str)), hx(text) if text else '-']
        return ' '.join(toks)
    if p == 'A':
        return ' '.join(['A'] + target_tokens(cs['target']) + [hx(cs['dev']), hx(cs['ino'])])
    e = cs['error']
    code = e.get('code') if e['k'] in ('wire', 'err', 'obj') else None
    if e['k'] == 'wire' and code is None:
        code = None
    num = SAVE.index(code) + 1 if isinstance(code, str) and code in SAVE else 0
    is_wire = e['k'] == 'wire'
    key = e.get('key', '')
    message = (e['sentence'] if e.get('sentence') is not None else key) if is_wire else ''
    detail = e['message'] if e['k'] == 'err' else js_str(e['v']) if e['k'] == 'val' else '[object Object]'
    return ' '.join(['R', str(num), b(is_wire), hx(key), hx(message), hx(detail)])


OUTIMPL = ''


def build(backend, tag, root=None, flags=()):
    """root: optional mutant root.pruv; flags: extra pruvc flags (--no-verify for an unknown mutant). Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--lib', str(LIB), *flags])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'savecommit', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases, ensure_ascii=False))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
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


def outcome_mix(cases, expect):
    """how the S worlds ended (so a run shows every code was reached)"""
    mix = {}
    for cs, e in zip(cases, expect):
        if cs['p'] == 'S':
            k = e.split('\t')[1].split('|')[0].split(':')
            k = k[0] if k[0] != 'raw' else 'raw'
            mix[k] = mix.get(k, 0) + 1
    return mix


def run_cases(cases, expect):
    failed = False
    print('S outcomes:', outcome_mix(cases, expect))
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
              f'KD (none defined) judged by spec: {sum(kd.values())} {kd}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, json.dumps(cs, ensure_ascii=False)[:900], '\n    want', want[:400], '\n    got ', got[:400])
        failed |= bool(diffs) or bool(kd)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('settled_hi', 'return code >= CONFLICT && code <= REFUSED;', 'return code >= CONFLICT && code <= VERIFY_FAILED;'),
    ('busy_eacces', 'if errno == EPERM || errno == EACCES || errno == EBUSY {', 'if errno == EPERM || errno == EBUSY {'),
    ('decimal_41', 'if len(text) == 0 || len(text) > DECIMAL_MAX {', 'if len(text) == 0 || len(text) > DECIMAL_MAX + 1 {'),
    ('decimal_digit', 'if c < 48 || c > 57 {', 'if c < 48 || c > 58 {'),
    ('eq_prefix', '  if len(a) != len(b) {\n    return false;\n  }\n', ''),
    ('target_ctime', '&& mtime_is_text != 0 && decimal_ok(mtime) && ctime_is_text != 0 && decimal_ok(ctime) {',
     '&& mtime_is_text != 0 && decimal_ok(mtime) && decimal_ok(ctime) {'),
    ('source_ino', 'if target == TARGET_REPLACE && decimal_eq(exp_dev, src_dev) && decimal_eq(exp_ino, src_ino) {',
     'if target == TARGET_REPLACE && decimal_eq(exp_dev, src_dev) {'),
    ('replace_enoent', 'if errno == ENOENT {\n    return CHANGED;', 'if errno == ENOENT {\n    return RAW;'),
    ('replace_link', 'if is_link != 0 || is_file == 0 {\n    return NOT_FILE;', 'if is_file == 0 {\n    return NOT_FILE;'),
    ('folder_enotdir', 'if opening != 0 && (errno == ENOENT || errno == ENOTDIR) {', 'if opening != 0 && errno == ENOENT {'),
    ('create_exists', 'if errno == 0 {\n    return CONFLICT;', 'if errno == 0 {\n    return OK;'),
    ('link_eexist', 'if errno == EEXIST {\n    return CONFLICT;', 'if errno == EEXIST {\n    return RAW;'),
    ('left_size', 'is_link != 0 || !same_file(dev, ino, id_dev, id_ino) || !decimal_eq(size, written_size) {',
     'is_link != 0 || !same_file(dev, ino, id_dev, id_ino) {'),
    ('abandon_file', 'return errno == 0 && is_file != 0 && same_file(dev, ino, id_dev, id_ino);', 'return errno == 0 && same_file(dev, ino, id_dev, id_ino);'),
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
            if code in ('verify_unknown', 'verify_resource_limit', 'verify_timeout'):
                # an unknown is not a refutation: run the unverified build on the judged cases as well
                exe2, err2 = build('rust', f'mut_{name}_nv', d / 'root.pruv', ['--no-verify'])
                res2, rerr = (None, err2) if err2 else compare(exe2, cases, expect, lanes=('pruv',))
                status = ('solver undecided; unverified build ' + ('BROKEN' if rerr else
                          f'detected ({len(res2[0])} cases)' if res2[0] else 'SURVIVED'))
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.out.json').write_text(json.dumps(results, indent=1))
    return any(r['status'].endswith('SURVIVED') or 'BROKEN' in r['status'] for r in results)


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

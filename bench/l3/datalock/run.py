"""LMAP-EV runner: generated cases (boundaries + random worlds for HOST_ID, resolveDataDirectory, readMetadata, probeProcess,
probeTerminalHelper, verifyPreviousOwner, assertNoRegisteredChildrenSurvive, buildMetadata, checkPreviousBackend and
forgetPreviousBackend) judged by Node on the Lair source at 5ee126a9, hand Rust and Pruv compared on rs/rust and rs/llvm;
mutants of root.pruv; a smoke perf cell of host_id_ok (L 100,000 ids), metadata_code with its readMetadata glue
(L 100,000 records) and children_survive (M 1,000 calls over 200 children) against hand.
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
ap.add_argument('--random', type=int, default=3000, help='random cases per family')
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding src/host/data-lock.ts at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, HAND = HERE / 'root.pruv', HERE / 'hand/datalock.rs'

# The exact source lines judged, in order: (path, first line, last line, sha256[:16] of the lines at LAIR_COMMIT).
# data-lock.ts 24 (HOST_ID), 26-39 (DataLockErrorKind, DataLockError), 141-255 (ProcessPresence .. readMetadata),
# 269-345 (probeProcess .. verifyPreviousOwner), 405-422 (buildMetadata), 510-551 (PreviousBackendState ..
# assertNoRegisteredChildrenSurvive). The imports (1-15) are the stub header.
SRC = 'src/host/data-lock.ts'
PIECES = [
    (SRC, 24, 24, '07224dca0f09a403'),
    (SRC, 26, 39, '5638113b4e9f8c05'),
    (SRC, 141, 255, '94a7fb47407f4cae'),
    (SRC, 269, 345, '96fc6b7c6039bf92'),
    (SRC, 405, 422, '4c144092e15f8bfa'),
    (SRC, 510, 551, '40eb47b580dc693c'),
]
# What the port does not take (README "Host"), as stubs the case's world drives: process (pid, platform, getuid, kill),
# readProcessStartId, readBootId (one per probeTerminalHelper, the poll index moves there), lstatSync / readFileSync /
# statfsSync / realpath by path, randomUUID 'new-nonce', Date.now counting 0, 1, 2 .., setTimeout calling at once.
HEADER = r'''type WireText = { key: string; args?: unknown };
type LockMetadata = any; type ResolvedDataDirectory = any; type TerminalHelperEntry = any; type BackendProcessEntry = any;
type LastCleanupRecord = any; type DataLock = any; type DatabaseSync = any;
let W: any = {}; let CLOCK = 0; let POLL = 0; let CUR = 0; let CLEARS = 0;
export function setWorld(w: any) { W = w; CLOCK = 0; POLL = 0; CUR = 0; CLEARS = 0; }
export function clears() { return CLEARS; }
export function clearOne() { CLEARS++; }
const UNKNOWN_ID = '미확보';
const wire = (key: string, args?: unknown) => ({ key, ...(args ? { args } : {}) });
const isWireText = (v: any) => Boolean(v) && typeof v === 'object' && typeof v.key === 'string';
const wireOf = (value: any) => { const i18n = value?.i18n; return isWireText(i18n) ? i18n : undefined; };
const errno = (code: string) => Object.assign(new Error(code), { code });
const procOf = (pid: number) => W.polls ? W.polls[CUR] : W.procs?.[pid];
const process = {
  get pid() { return W.myPid; },
  get platform() { return W.linux ? 'linux' : 'darwin'; },
  get getuid() { return W.uidKnown ? () => W.me : undefined; },
  kill(pid: number, _signal: number) {
    const k = procOf(pid)?.kill ?? 1;
    if (k === 1) throw errno('ESRCH');
    if (k === 2) throw errno('EPERM');
    return true;
  },
};
function readProcessStartId(pid: number): string | null { const p = procOf(pid); return p && p.known ? p.observed : null; }
function readBootId(): string { CUR = Math.min(POLL, W.polls.length - 1); POLL++; return W.polls[CUR].boot; }
function statOf(s: any) {
  return { isDirectory: () => Boolean(s.dir), isSymbolicLink: () => Boolean(s.link), mode: s.mode ?? 0, uid: s.uid ?? 0,
    gid: 20, nlink: s.nlink ?? 1 };
}
function lstatSync(p: string) {
  const s = W.stats?.[p];
  if (!s) throw errno('ENOENT');
  if (s.err) throw errno(s.err);
  return statOf(s);
}
function readFileSync(p: string, _enc: string) {
  const f = W.files?.[p];
  if (f === undefined) throw errno('ENOENT');
  if (typeof f === 'object') throw errno(f.err);
  return f;
}
function statfsSync(_p: string) { if (!W.statfs) throw new Error('statfs failed'); return W.statfs.known ? { type: W.statfs.type } : {}; }
async function realpath(_p: string) { if (W.real === null) throw errno('ENOENT'); return W.real; }
const constants = { S_IFMT: 0o170000, S_IFREG: 0o100000 };
const LOCK_META = '.lair-host-lock.meta';
const randomUUID = () => 'new-nonce';
class Date { static now() { return CLOCK++; } toISOString() { return '2026-12-05T00:00:00.000Z'; } }
const setTimeout = (f: () => void, _ms: number) => f();
'''
FOOTER = 'export { HOST_ID, readMetadata, probeProcess, verifyPreviousOwner, buildMetadata };\n'
# spec.ts: the port's rules (NOTES / README "Known differences").
# KD-1: input.trim() drops Unicode white space; the port drops ASCII white space (9-13, 32).
# KD-2: String(helper.status) takes ["running"]; the port takes only the four JSON strings.
# KD-3 (bug): notLocalFs is thrown inside the try of assertLocalFilesystem and its catch rethrows it as kind io (the key is
# kept by wireOf); the port keeps kind `kind`.
ASCII_TRIM = "function asciiTrim(s: string): string { return s.replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, ''); }\n"
SPEC_EDITS = [
    ('if (!input.trim()) lockError(', 'if (!asciiTrim(input)) lockError(', 1),
    ("|| !['starting', 'running', 'stopping', 'unconfirmed'].includes(String(helper.status))) {",
     "|| typeof helper.status !== 'string' || !['starting', 'running', 'stopping', 'unconfirmed'].includes(helper.status)) {", 1),
    ("    lockError('io', `데이터 폴더 파일 시스템을 확인하지 못했어",
     "    if (error instanceof DataLockError) throw error;\n    lockError('io', `데이터 폴더 파일 시스템을 확인하지 못했어", 1),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (stub header + the judged lines as of LAIR_COMMIT), spec.ts (lair.ts + SPEC_EDITS + asciiTrim)"""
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
    s = HEADER + '\n' + '\n\n'.join(parts) + '\n' + FOOTER
    (dst / 'lair.ts').write_text(s)
    for old, new, k in SPEC_EDITS:
        assert s.count(old) == k, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s + ASCII_TRIM)
    return dst


# ---------------------------------------------------------------- cases
IDS = ['a', 'b', '미확보', '', 'A', 'a ', '미확보x', 'proc-1']
GOOD_ID = '0f1e2d3c-4b5a-6978-8a9b-acbdcedf0123'
HEXC = '0123456789abcdefABCDEF'
FS = [0x6969, 0xff534d42, 0x65735546, 0x6e667364, 0xef53, 0x6969 + 1, 0, 0x1021994]
HELPER_STATUS = ['starting', 'running', 'stopping', 'unconfirmed']
ERRS = [0, 0, 0, 0, 0, 0, 'ENOENT', 'EACCES']


def hx(s):
    return s.encode().hex() if s else '-'


def b(x):
    return str(int(bool(x)))


def ints(v):
    return ','.join(map(str, v)) if v else '_'


def errc(e):
    return 0 if not e else 1 if e == 'ENOENT' else 2


def gen_id(r):
    k = r.random()
    s = list(''.join(r.choice(HEXC) for _ in range(32)))
    for p in (8, 13, 18, 23):
        s.insert(p, '-')
    if k < 0.4:
        return ''.join(s)
    if k < 0.75:  # one bad position
        p = r.randrange(36)
        s[p] = r.choice(['g', 'G', '-', 'é', '0', ' ', 'ſ', '０', 'x', '/', ':', '@', '`'])
        return ''.join(s)
    if k < 0.85:
        return ''.join(s)[:r.randint(30, 36)] + ''.join(r.choice(HEXC) for _ in range(r.randint(0, 3)))
    return r.choice(['', '-', 'a' * 36, GOOD_ID.upper(), GOOD_ID + '\n', ' ' + GOOD_ID, GOOD_ID[:35] + 'é',
                     GOOD_ID[:34] + 'é', GOOD_ID.replace('-', '_')])


def proc(r):
    return {'kill': r.choice([0, 0, 0, 1, 2]), 'known': r.random() < 0.85, 'observed': r.choice(IDS)}


def proc_toks(p):
    p = p or {'kill': 1, 'known': False, 'observed': ''}
    return [str(p['kill']), b(p['known']), hx(p['observed'] if p['known'] else '')]


def json_kind(d, k):
    if not isinstance(d, dict) or k not in d:
        return 0
    v = d[k]
    return (1 if v is None else 2 if isinstance(v, bool) else 3 if isinstance(v, (int, float)) else 4 if isinstance(v, str)
            else 5 if isinstance(v, list) else 6)


def junk(r):
    return r.choice([None, True, False, 0, 1, 2.5, '', 'x', [], ['running'], {}, {'a': 1}, [[]]])


def gen_record(r):
    """a metadata JSON text: a good record with some fields broken, or text that is not one"""
    k = r.random()
    if k < 0.06:
        return r.choice(['', '{', 'null', '0', '"x"', '[]', 'true', '[1]', ' {} ', '﻿{}', 'NaN', '{"version":1,}'])
    d = {'version': 1, 'pid': r.choice([100, 7, 0, -1]), 'startId': r.choice(IDS), 'nonce': gen_id(r) if r.random() < 0.3 else GOOD_ID,
         'acquiredAt': '2026-12-05T00:00:00.000Z'}
    if r.random() < 0.4:
        d['releasedAt'] = r.choice(['', '2026-12-05', 'x'])
    if r.random() < 0.5:
        d['terminalHelper'] = {'id': 'h1', 'recordedAt': 't', 'pid': 5, 'startId': 's', 'bootId': 'b',
                               'status': r.choice(HELPER_STATUS + ['stopped', 'Running'])}
    if r.random() < 0.5:
        d['backendProcess'] = {'id': 'b1', 'recordedAt': 't', 'pid': 6, 'startId': 's', 'bootId': 'b'}
    if r.random() < 0.5:
        d['lastCleanup'] = {'at': 't', 'confirmed': r.random() < 0.5, 'remaining': [], 'reasons': ['r']}
    if r.random() < 0.5:
        d['children'] = [{'pid': r.randint(1, 9), 'startId': 's'} for _ in range(r.randint(0, 3))]
    for _ in range(r.choice([0, 0, 1, 1, 2])):  # break fields
        where = r.choice(['top', 'terminalHelper', 'backendProcess', 'lastCleanup', 'children'])
        obj = d if where == 'top' else d.get(where)
        if where == 'children' and isinstance(obj, list) and obj and r.random() < 0.6:
            obj = r.choice(obj)
            if r.random() < 0.3:
                d['children'][d['children'].index(obj)] = junk(r)
                continue
        if isinstance(obj, dict) and obj and r.random() < 0.85:
            key = r.choice(list(obj))
            if r.random() < 0.3:
                del obj[key]
            else:
                obj[key] = junk(r)
        elif where != 'top':
            d[where] = junk(r)
    if r.random() < 0.05:
        d['version'] = r.choice([1.0, '1', True, 2])
    text = json.dumps(d, ensure_ascii=r.random() < 0.5)
    return text if r.random() < 0.97 else r.choice(['[' + text + ']', text + 'x', ' \n' + text + '\t'])


def meta_case(r, text=None):
    text = gen_record(r) if text is None else text
    st = {'err': r.choice(ERRS) or None, 'link': r.random() < 0.04,
          'mode': r.choice([0o100600] * 8 + [0o100644, 0o100400, 0o40600, 0o120600, 0o104600, 0o100000]),
          'nlink': r.choice([1] * 12 + [2, 0]), 'uid': r.choice([501] * 12 + [0])}
    read = r.choice(ERRS[:-2] * 3 + ERRS) or None
    return {'p': 'M', 'stat': st, 'read': read, 'text': text, 'uidKnown': r.random() < 0.95, 'me': 501}


def gen_cases():
    r = random.Random(args.seed)
    n = args.random
    cases = []
    # H: HOST_ID
    for t in [GOOD_ID, GOOD_ID.upper(), '', GOOD_ID[:35], GOOD_ID + 'a', GOOD_ID[:35] + 'é', GOOD_ID[:34] + 'é',
              GOOD_ID.replace('-', 'a'), 'g' + GOOD_ID[1:], GOOD_ID[:8] + 'a' + GOOD_ID[9:], GOOD_ID[:-1] + 'ſ',
              GOOD_ID[:-1] + 'G', GOOD_ID[:-1] + 'F', '-' * 36, GOOD_ID + '\n']:
        cases.append({'p': 'H', 'text': t})
    cases += [{'p': 'H', 'text': gen_id(r)} for _ in range(n)]
    # R: resolveDataDirectory
    inputs = ['/data', '/data/', '/data//', '//', '/', '', '   ', '\t\n', ' ', '   ', '﻿', ' ', '\x0b',
              '/x', 'é/', '/real/data']
    paths = ['/data', '/real/data', '/', '/x', 'é']
    for _ in range(n):
        cases.append({'p': 'R', 'input': r.choice(inputs), 'real': r.choice(paths) if r.random() < 0.93 else None,
                      'stat': {'err': 'EACCES'} if r.random() < 0.05 else {
                          'dir': r.random() < 0.93, 'link': r.random() < 0.05,
                          'mode': r.choice([0o40700] * 6 + [0o40755, 0o40600, 0o700, 0o41700, 0o40770]),
                          'uid': r.choice([501] * 8 + [0])},
                      'istat': {'err': 'EACCES'} if r.random() < 0.15 else {'link': r.random() < 0.4},
                      'uidKnown': r.random() < 0.95, 'me': 501, 'linux': r.random() < 0.6,
                      'statfs': None if r.random() < 0.05 else {'known': r.random() < 0.85, 'type': r.choice(FS)}})
    # M: readMetadata
    for t in ['null', '{}', '', '[]', '0', 'false', '"' + GOOD_ID + '"']:
        cases.append({**meta_case(random.Random(0), t), 'stat': {'mode': 0o100600, 'nlink': 1, 'uid': 501}, 'read': None})
    for st in (['running'], [['stopping']], 'running', 'Running', ['running', 'x'], None, 1):  # KD-2 boundaries
        rec = {'version': 1, 'pid': 7, 'startId': 's', 'nonce': GOOD_ID, 'acquiredAt': 't',
               'terminalHelper': {'id': 'h', 'recordedAt': 't', 'pid': 5, 'startId': 's', 'bootId': 'b', 'status': st}}
        cases.append({**meta_case(random.Random(0), json.dumps(rec)), 'stat': {'mode': 0o100600, 'nlink': 1, 'uid': 501},
                      'read': None, 'uidKnown': True})
    cases += [meta_case(r) for _ in range(n * 2)]
    # P: probeProcess / processAlive
    for _ in range(n):
        cases.append({'p': 'P', 'pid': r.choice([-1, 0, 1, 5]), 'proc': proc(r), 'start': r.choice(IDS)})
    # T: probeTerminalHelper / helperBlockMessage
    for _ in range(n):
        cases.append({'p': 'T', 'pid': r.choice([-1, 0, 5, 5, 5]), 'boot': r.choice(IDS), 'ebook': r.choice(IDS),
                      'estart': r.choice(IDS), 'proc': proc(r)})
    # V: verifyPreviousOwner; N: assertNoRegisteredChildrenSurvive (pids share one world map)
    for fam in ('V', 'N'):
        for _ in range(n):
            procs = {100: {**proc(r), 'kill': 0}, 200: proc(r), 300: proc(r), 301: proc(r)}
            if r.random() < 0.1:
                del procs[300]
            kids = [{'pid': r.choice([300, 301, 200, 100, 0, 302]), 'startId': r.choice(IDS)} for _ in range(r.choice([0, 1, 2, 3]))]
            md = {'pid': r.choice([100, 200, 200, 0]), 'startId': r.choice(IDS)}
            if fam == 'N' or r.random() < 0.7:
                if r.random() < 0.8:
                    md['children'] = kids
            if r.random() < 0.4:
                md['releasedAt'] = r.choice(['', '2026-12-05'])
            if r.random() < 0.1:
                md = None
            cases.append({'p': fam, 'myPid': 100, 'procs': procs, 'meta': md})
    # B: buildMetadata
    for _ in range(n):
        prev = None
        if r.random() < 0.85:
            prev = {'pid': r.choice([100, 200]), 'startId': r.choice(IDS), 'nonce': 'old-nonce'}
            for k in ('children', 'terminalHelper', 'lastCleanup', 'backendProcess'):
                if r.random() < 0.5:
                    prev[k] = [] if k == 'children' else {'id': 'x'}
        cases.append({'p': 'B', 'myPid': 100, 'procs': {100: {'kill': 0, 'known': r.random() < 0.9, 'observed': r.choice(IDS)}},
                      'prev': prev})
    # Q: checkPreviousBackend (pollMs 0)
    for _ in range(n):
        polls = [{'boot': r.choice(IDS), **proc(r)} for _ in range(r.randint(1, 5))]
        cases.append({'p': 'Q', 'entry': r.random() < 0.9, 'wait': r.choice([0, 1, 2, 3, 5, 8]), 'pid': r.choice([0, 5, 5, 5]),
                      'estart': r.choice(IDS), 'eboot': r.choice(IDS), 'polls': polls})
    # F: forgetPreviousBackend
    for _ in range(n // 4):
        cases.append({'p': 'F', 'present': r.random() < 0.8, 'current': r.choice(IDS), 'entry': r.choice(IDS)})
    return cases


def meta_tokens(cs):
    """readMetadata host fields (harness.rs parse_meta order); the JSON kinds as JSON.parse would give them"""
    st = cs['stat']
    text = cs['text']
    parsed_ok, d = True, None
    try:
        d = json.loads(text, parse_constant=lambda x: (_ for _ in ()).throw(ValueError(x)))
        if d is None:
            parsed_ok = False
    except ValueError:
        parsed_ok = False
    ver = d.get('version') if isinstance(d, dict) else None
    version_one = json_kind(d, 'version') == 3 and ver == 1
    nonce = d['nonce'] if json_kind(d, 'nonce') == 4 else ''
    h = d.get('terminalHelper') if isinstance(d, dict) else None
    hs = h.get('status') if isinstance(h, dict) else None
    hst = HELPER_STATUS.index(hs) if isinstance(hs, str) and hs in HELPER_STATUS else -1
    bk = d.get('backendProcess') if isinstance(d, dict) else None
    cl = d.get('lastCleanup') if isinstance(d, dict) else None
    ch = d.get('children') if isinstance(d, dict) and isinstance(d.get('children'), list) else []
    return [str(errc(st.get('err'))), b(st.get('link')), str(st.get('mode', 0)), str(st.get('nlink', 1)), b(cs['uidKnown']),
            str(st.get('uid', 0)), str(cs['me']), str(errc(cs['read'])), b(parsed_ok), b(version_one),
            str(json_kind(d, 'pid')), str(json_kind(d, 'startId')), str(json_kind(d, 'nonce')), hx(nonce),
            str(json_kind(d, 'acquiredAt')), str(json_kind(d, 'releasedAt')),
            str(json_kind(d, 'terminalHelper')), *[str(json_kind(h, k)) for k in ('id', 'recordedAt', 'pid', 'startId', 'bootId')], str(hst),
            str(json_kind(d, 'backendProcess')), *[str(json_kind(bk, k)) for k in ('id', 'recordedAt', 'pid', 'startId', 'bootId')],
            str(json_kind(d, 'lastCleanup')), *[str(json_kind(cl, k)) for k in ('at', 'confirmed', 'remaining', 'reasons')],
            str(json_kind(d, 'children')), ints([6 if isinstance(x, dict) else 1 if x is None else 9 for x in ch]),
            ints([json_kind(x, 'pid') for x in ch]), ints([json_kind(x, 'startId') for x in ch])]


def kid_toks(procs, kid):
    return [str(kid['pid']), *proc_toks(procs.get(kid['pid'])), hx(kid['startId'])]


def harness_line(cs):
    p = cs['p']
    if p == 'H':
        return f"H {hx(cs['text'])}"
    if p == 'R':
        st, ist, fs = cs['stat'], cs['istat'], cs['statfs']
        return ' '.join(['R', hx(cs['input']), b(cs['real'] is not None), hx(cs['real'] or ''), b('err' not in st),
                         b(st.get('dir')), b(st.get('link')), b('err' not in ist), b(ist.get('link')), b(cs['uidKnown']),
                         str(st.get('uid', 0)), str(cs['me']), str(st.get('mode', 0)), b(fs is not None), b(cs['linux']),
                         b(fs and fs['known']), str(fs['type'] if fs else 0)])
    if p == 'M':
        return ' '.join(['M'] + meta_tokens(cs))
    if p == 'P':
        return ' '.join(['P', str(cs['pid']), *proc_toks(cs['proc']), hx(cs['start'])])
    if p == 'T':
        return ' '.join(['T', str(cs['pid']), hx(cs['boot']), hx(cs['ebook']), hx(cs['estart']), *proc_toks(cs['proc'])])
    if p in ('V', 'N'):
        md, procs = cs['meta'], cs['procs']
        kids = (md or {}).get('children') or []
        if p == 'N':
            return ' '.join(['N', str(len(kids))] + [t for k in kids for t in kid_toks(procs, k)])
        me = procs[cs['myPid']]
        rel = (md or {}).get('releasedAt')
        return ' '.join(['V', b(md is not None), b(me['known']), hx(me['observed'] if me['known'] else ''),
                         str((md or {}).get('pid', 0)), str(cs['myPid']), hx((md or {}).get('startId', '')), b(rel is not None),
                         hx(rel or ''), *proc_toks(procs.get((md or {}).get('pid'))), str(len(kids))]
                        + [t for k in kids for t in kid_toks(procs, k)])
    if p == 'B':
        me, prev = cs['procs'][cs['myPid']], cs['prev'] or {}
        return ' '.join(['B', b(cs['prev'] is not None), b(me['known']), hx(me['observed'] if me['known'] else ''),
                         str(prev.get('pid', 0)), str(cs['myPid']), hx(prev.get('startId', ''))]
                        + [b(k in prev) for k in ('children', 'terminalHelper', 'lastCleanup', 'backendProcess')])
    if p == 'Q':
        return ' '.join(['Q', b(cs['entry']), str(cs['wait']), str(cs['pid']), hx(cs['estart']), hx(cs['eboot']), str(len(cs['polls']))]
                        + [t for q in cs['polls'] for t in [hx(q['boot']), *proc_toks(q)]])
    if p == 'F':
        return f"F {b(cs['present'])} {hx(cs['current'])} {hx(cs['entry'])}"
    raise ValueError(p)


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
        extra, err = g.build_llvm_objects(sol['ll'], 'datalock', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', ''))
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
              f'KD-1/2/3 (Unicode trim / String(status) / notLocalFs as io) judged by spec: {sum(kd.values())} {kd}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, json.dumps(cs, ensure_ascii=False)[:900], '\n    want', want[:400], '\n    got ', got[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('host_dash', 'if b != 45 {', 'if b != 46 {'),
    ('host_len', 'if len(text) != 36 {', 'if len(text) < 36 {'),
    ('hex_upper', '(b >= 65 && b <= 70);', '(b >= 65 && b <= 71);'),
    ('regular_nlink', 'if nlink != 1 {', 'if nlink > 1 {'),
    ('fs_smb2', '  return !(fs_type == FS_NFS || fs_type == FS_SMB2', '  return !(fs_type == FS_NFS || fs_type == FS_NFS'),
    ('space_vt', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 10);'),
    ('trailing_one', 'while n > 0 && input[n - 1] == 47', 'while n > 1 && input[n - 1] == 47'),
    ('path_exact', '  if string_eq(path, input) {\n    return true;\n  }\n', ''),
    ('resolve_link', '    if input_link {\n      return PATH_SYMLINK;\n    }\n  }', '  }'),
    ('helper_status', '&& 0 <= status && status <= 3;', '&& 0 <= status && status <= 4;'),
    ('meta_nonce', '|| acquired != K_STR || !host_id_ok(nonce) {', '|| acquired != K_STR {'),
    ('meta_released', 'if released != K_ABSENT && released != K_STR {', 'if released != K_ABSENT {'),
    ('probe_eq', 'if string_eq(observed, start) {', 'if string_eq(observed, observed) {'),
    ('helper_boot', '!string_eq(now_boot, unknown) && !string_eq(entry_boot, unknown) && !string_eq(now_boot, entry_boot)',
     '!string_eq(now_boot, unknown) && !string_eq(now_boot, entry_boot)'),
    ('helper_unknown_start', 'if string_eq(entry_start, unknown) {', 'if string_eq(entry_start, now_boot) {'),
    ('helper_late_boot', 'if string_eq(now_boot, unknown) || string_eq(entry_boot, unknown) {', 'if string_eq(now_boot, unknown) {'),
    ('previous_same', 'if meta_pid == my_pid && string_eq(meta_start, self_start) {', 'if meta_pid == my_pid {'),
    ('previous_released', 'if released_present && len(released) > 0 {', 'if released_present {'),
    ('carry_same', 'let same: bool = has_prev && prev_pid == my_pid && string_eq(prev_start, self_start);',
     'let same: bool = has_prev && prev_pid == my_pid;'),
    ('carry_children', 'if same && children {', 'if children {'),
    ('poll_ge', 'if now >= deadline {', 'if now > deadline {'),
    ('forget_eq', 'return present && string_eq(current, entry);', 'return present && len(current) == len(entry);'),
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

"""LMAP-EE / LMAP-ZH runner: generated cases (boundaries + random sessions of delegations over every status / mode /
result-file / pid / notice / correction / main-apply / write-op mix, with registered provider keys in the texts) judged by
Node on the Lair source at dc75b4738, hand Rust and Pruv compared on rs/rust and rs/llvm (every entry runs on both);
mutants of root.pruv; a smoke perf cell of notice_groups (M 1,000 / L 100,000 delegations), last_attempt_run (L 10,000
runs), output_file_error (4 KiB, 8 keys) and command_tail (20,000 units) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
LANES = c.PAIRS

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=20000, help='random sessions (B) and texts / run lists (E, C, L)')
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the six src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, HAND = HERE / 'root.pruv', HERE / 'hand/delrestore.rs'

# The exact source lines judged, in order: (path, first line, last line, sha256[:16] of the lines at LAIR_COMMIT).
# delegation-restore.ts 11-33 (clearUnconfirmedCorrection, UnknownReasonKey, clearUnknown, markUnknown) and 52-235
# (CommandResultFile .. recoverDelegationsAtBoot); the left-out 1-10 (imports), 34-51 (processExists, readOutputTail) are
# the stub header. runs.ts 144-153 (endRunOnly, lastAttemptRun), delegation-write.ts 905-906 (LIVE, attemptLive),
# contract.ts 241-252 (runEndOf), command-run.ts 14-24 (OUTPUT_TAIL_CHARS, redactedCommandTail),
# provider-accounts.ts 27 (REDACTED) and 248-340 (redactProviderKeys .. failureTable).
PIECES = [
    ('src/backend/delegation-restore.ts', 11, 33, '2116ac41a0b1ffe9'),
    ('src/backend/delegation-restore.ts', 52, 235, '0b186c07766635ee'),
    ('src/backend/delegation/runs.ts', 144, 153, 'd61f1f1dc7e6bf8d'),
    ('src/backend/delegation-write.ts', 905, 906, 'ed3189d0fab97c30'),
    ('src/backend/delegation/contract.ts', 241, 252, '73651ab73eb68e0f'),
    ('src/backend/command-run.ts', 14, 24, 'decf96065a90e7fc'),
    ('src/backend/provider-accounts.ts', 27, 27, 'd19d71ae39058f7c'),
    ('src/backend/provider-accounts.ts', 248, 340, 'd03682c4f3f95ee6'),
]
# What the port does not take (README "Not ported"), as stubs the case drives.
HEADER = r'''let ALIVE = new Set<number>(); let FILES: Record<string, string> = {};
export function setWorld(alive: number[], files: Record<string, string>) { ALIVE = new Set(alive); FILES = files; }
const everKeys = new Set<string>(); const everKeysEscaped = new Set<string>();
export function setKeys(keys: string[], escaped: string[]) {
  everKeys.clear(); everKeysEscaped.clear();
  for (const k of keys) everKeys.add(k);
  for (const k of escaped) everKeysEscaped.add(k);
}
const tablesOf = (form: string) => ({ fail: failureTable(form) });
const wire = (key: string, args?: unknown) => ({ key, ...(args ? { args } : {}) });
const wireKo = (t: { key: string }) => t.key;
const wireLocal = (_t: unknown, raw: string, _lang: string) => raw;
const isWireText = (v: any) => Boolean(v) && typeof v === 'object' && typeof v.key === 'string';
const readFileSync = (p: string, _enc: string) => { if (Object.hasOwn(FILES, p)) return FILES[p]; throw new Error('ENOENT'); };
function processExists(pid: number): boolean { return ALIVE.has(pid); }
function readOutputTail(path: string, _chars: number): string { return Object.hasOwn(FILES, path) ? FILES[path] : ''; }
const commandResultFile = (p: string) => p + '.result';
const FIRST_ATTEMPT = 1;
'''
# spec.ts: the port's rules. KD-1: a UTF-16 cut inside a surrogate pair drops the whole pair (TS keeps a lone high
# surrogate, which Buffer writes as EF BF BD). KD-2: a run without attemptId reads as "" (the host passes ""). KD-3: the
# same for the two cuts of redactedCommandTail that drop a front part (slice(256), slice(-20000)): TS keeps a lone low
# surrogate.
CUT = ("function cut(s: string, n: number): string { const t = s.slice(0, n); "
       "return t.length === n && s.length > n && /[\\uD800-\\uDBFF]$/.test(t) ? t.slice(0, -1) : t; }\n"
       "function from(s: string, n: number): string { const t = s.slice(n); "
       "return n > 0 && /^[\\uDC00-\\uDFFF]/.test(t) && /[\\uD800-\\uDBFF]/.test(s.charAt(n - 1)) ? t.slice(1) : t; }\n"
       "function lastUnits(s: string, n: number): string { return s.length <= n ? s : from(s, s.length - n); }")
SPEC_EDITS = [
    ('item.outputFileError = clean.slice(0, 1000);', 'item.outputFileError = cut(clean, 1000);', 1),
    ('fileError: redactProviderKeys(raw.fileError).slice(0, 1000)', 'fileError: cut(redactProviderKeys(raw.fileError), 1000)', 1),
    ("item.error = redactProviderKeys(parts.map(part => part.raw).join(' ')).slice(0, 4000);",
     "item.error = cut(redactProviderKeys(parts.map(part => part.raw).join(' ')), 4000);", 1),
    ("reason: redactProviderKeys(parts.map(part => part.ko).join(' ')).slice(0, 4000)",
     "reason: cut(redactProviderKeys(parts.map(part => part.ko).join(' ')), 4000)", 1),
    ("reasonEn: redactProviderKeys(parts.map(part => part.en).join(' ')).slice(0, 4000)",
     "reasonEn: cut(redactProviderKeys(parts.map(part => part.en).join(' ')), 4000)", 1),
    ('clean.slice(256)', 'from(clean, 256)', 1),
    ('kept.slice(-OUTPUT_TAIL_CHARS)', 'lastUnits(kept, OUTPUT_TAIL_CHARS)', 1),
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


# registered provider keys of the cases: plain, two that overlap, a repeat, escaped-form ones, multi-byte ones
KEYS = ['sk-abc12345', 'abcdefgh', 'efghijkl', 'aaaaaaaa', 'q"uote-key-1', 'back\\slash-key', 'line\nbreak-key',
        'key-\ud55c\uae00\uac12-12', 'k' + EMOJI + 'ey-12345']


def escaped_of(keys):
    """the JSON-escaped forms that differ from the key (keyredact's judge: JSON.stringify(k).slice(1, -1))"""
    return [e for k in keys for e in [json.dumps(k, ensure_ascii=False)[1:-1]] if e != k]


def world(r):
    if r.random() < 0.15:
        return {'keys': [], 'escaped': []}
    keys = r.sample(KEYS, r.randint(1, 5))
    return {'keys': keys, 'escaped': escaped_of(keys)}


def keyed(r, s, w, limit=None):
    """s with some of the world's keys (or their escaped forms) put in, sometimes across the cut at `limit`"""
    forms = w['keys'] + w['escaped']
    if not forms or r.random() < 0.4:
        return s
    for _ in range(r.randint(1, 3)):
        f = r.choice(forms)
        if limit and r.random() < 0.5:
            at = max(0, min(len(s), limit - r.randint(0, len(f) + 12)))
        else:
            at = r.randint(0, len(s))
        s = s[:at] + (f[:r.randint(1, len(f))] if r.random() < 0.15 else f) + s[at:]
    return s


def i18n_args(r, w):
    return None if r.random() < 0.3 else [keyed(r, r.choice(['path', '', 'EACCES x']), w) for _ in range(r.randint(0, 2))]


def result_file(r, d, w):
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
        raw['fileError'] = r.choice([keyed(r, cut_text(r, 1000), w, 1000), keyed(r, 'EACCES', w), '', 3])
        if r.random() < 0.6:
            args = i18n_args(r, w)
            good = {'key': 'k'} if args is None else {'key': 'k', 'args': {**{f'a{i}': v for i, v in enumerate(args)}, 'n': 3}}
            raw['fileErrorI18n'] = r.choice([good, good, good, {'key': 3}, 'k', None])
    if r.random() < 0.3:
        raw['tail'] = keyed(r, 'out', w)
    if r.random() < 0.2:
        raw['truncated'] = True
    if r.random() < 0.3:
        raw['finishedAt'] = r.choice(['2026-12-04T10:00:00.000Z', 'x'])
    return json.dumps(raw, ensure_ascii=False)


def delegation(r, i, files, alive, w):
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
            files[d['outputFile'] + '.result'] = result_file(r, d, w)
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
        wr = {'attempts': [{'id': r.choice(ATT_IDS), 'status': r.choice(ATT_STATUSES)} for _ in range(r.randint(0, 4))]}
        if r.random() < 0.85:
            wr['ops'] = [{'id': f'o{k}', 'stage': r.choice(STAGES)} for k in range(r.randint(0, 4))]
        d['write'] = wr
    return d


def b_case(r, n=None):
    files, alive, w = {}, set(), world(r)
    ds = [delegation(r, i, files, alive, w) for i in range(r.randint(0, 6) if n is None else n)]
    session = {} if r.random() < 0.03 else {'delegations': ds}
    return {'p': 'B', 'session': session, 'alive': sorted(alive), 'files': files, **w}


def e_case(w, raw, i18n=True, args=None):
    return {'p': 'E', 'raw': raw, 'i18n': i18n, 'args': args, **w}


def c_case(w, failure):
    return {'p': 'C', 'failure': failure, **w}


def t_case(w, tail, tail_cut=None, file_tail=''):
    return {'p': 'T', 'tail': tail, 'tailCut': tail_cut, 'fileTail': file_tail, **w}


def keys_world(*keys):
    return {'keys': list(keys), 'escaped': escaped_of(keys)}


def lines_text(r, units):
    """log-like lines of exactly `units` UTF-16 units"""
    out = []
    while len(out) < units:
        out.append('\n' if r.random() < 0.02 else r.choice('abcxyz '))
    return ''.join(out)


def redact_cases(r):
    """the redact families of the brief: keys at / across the cuts, overlaps, escaped forms, meta Keep / Redact / Drop,
    tails around 20,000 units with tailCut true / false / absent"""
    out = []
    key, a, b2 = 'sk-abc12345', 'abcdefgh', 'efghijkl'
    w = keys_world(key)
    for limit, make in ((1000, lambda t: e_case(w, t)), (4000, lambda t: c_case(w, t))):
        for at in (0, 5, limit - len(key) - 1, limit - len(key), limit - len(key) + 1, limit - 11, limit - 10, limit - 9,
                   limit - 5, limit - 1, limit, limit + 1):
            out.append(make('z' * at + key + 'y' * 20))
    over = keys_world(a, b2)
    for t in ('abcdefghijkl', 'abcdefgh' + 'efghijkl', 'xx abcdefghijkl yy abcdefgh', 'abcdefg', 'abcdefghabcdefgh'):
        out += [e_case(over, t), c_case(over, t), t_case(over, t)]
    esc = {'keys': ['not-in-the-text'], 'escaped': escaped_of(['q"uote-key-1', 'line\nbreak-key'])}
    for t in ('q\\"uote-key-1', 'line\\nbreak-key', 'q"uote-key-1', 'see q\\"uote-key-1 and line\\nbreak-key'):
        out += [e_case(esc, t), c_case(esc, t), t_case(esc, t)]
    for raw in ('plain', 'has ' + key, 'x' * 995 + key, 'x' * 1001, 'x' * 1001 + key):
        for args in (None, [], ['safe'], [key], ['safe', 'a ' + key]):
            for i18n in (True, False):
                out.append(e_case(w, raw, i18n, args))
    none = {'keys': [], 'escaped': []}
    only_escaped = {'keys': [], 'escaped': [key]}
    for ww in (none, only_escaped):
        out += [e_case(ww, 'has ' + key, True, [key]), c_case(ww, 'has ' + key), t_case(ww, 'has ' + key)]
    for units in (19998, 19999, 20000, 20001, 20300):
        for cut in (True, False, None):
            body = lines_text(r, units)
            out.append(t_case(w, body, cut))
            out.append(t_case(w, 'z' * units, cut))
    for cut in (True, False, None):
        # half a key on the first line, a newline within 4096 units / past them / nowhere
        for gap in (0, 100, 4094, 4095, 4096, 4097, 6000):
            out.append(t_case(w, key[5:] + 'z' * gap + '\n' + 'rest ' + key, cut))
        for n in (100, 255, 256, 257, 5000):
            out.append(t_case(w, key[5:] + 'z' * n, cut))
        # a pair at the 256 cut and at the 20,000 cut (KD-3), and at 4095 before the newline
        for lead in (254, 255, 256):
            out.append(t_case(w, 'z' * lead + EMOJI + 'z' * 40, cut))
        for tail_len in (19998, 19999, 20000):
            out.append(t_case(w, 'zz' + EMOJI + 'z' * tail_len, cut))
        out.append(t_case(w, EMOJI * 2047 + 'z\n' + 'rest', cut))
        # a redaction that shortens / lengthens the tail across 20,000
        out.append(t_case(keys_world('aaaaaaaa'), 'a' * 20000 + 'tail', cut))
        out.append(t_case(keys_world('Q'), 'Q ' * 3000 + 'end', cut))
    # the old result file: no tail, the output file's end is read
    for ft in ('', 'out', key[5:] + 'x\n' + 'rest ' + key, 'z' * 19999, key + '\n' + 'z' * (20000 - len(key) - 1)):
        out.append(t_case(w, None, None, ft))
    out.append(t_case(w, ''))
    return out


def fixed_cases():
    """LMAPWXWY-T1: control characters and other rare text in every text input, empty lists, the 1000 / 1001 edge"""
    out = []
    odd = [chr(k) for k in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']
    w = keys_world('sk-abc12345')
    for ch in odd:
        for t in (ch + 'text sk-abc12345', 'text sk-abc12345' + ch):
            out += [e_case(w, t, True, [t]), c_case(w, t), t_case(w, t, False), t_case(w, t, True), t_case(w, None, None, t)]
        for key in (ch + 'key-12345', 'key-12345' + ch):
            kw = keys_world(key)
            t = 'a ' + key + ' b ' + json.dumps(key)[1:-1]
            out += [e_case(kw, t, True, [t]), c_case(kw, t), t_case(kw, t, False)]
        for ids, probe in (([ch + 'a1', 'a1' + ch, 'a1'], 'a1'), ([ch + 'a1', 'a1' + ch], 'a1' + ch), (['a1', ch + 'a1'], ch + 'a1'),
                           ([ch], ch)):
            out.append({'p': 'L', 'runs': [{'attemptId': i} for i in ids], 'id': probe})
    for ww in (w, keys_world(), keys_world('')):
        out += [e_case(ww, '', True, []), e_case(ww, '', True, None), c_case(ww, ''), t_case(ww, ''), t_case(ww, None, None, '')]
        out += [{'p': 'B', 'session': {'delegations': []}, 'alive': [], 'files': {}, **ww},
                {'p': 'B', 'session': {}, 'alive': [], 'files': {}, **ww}]
    out += [{'p': 'L', 'runs': [], 'id': ''}, {'p': 'L', 'runs': None, 'id': 'a1'}]
    # a write item with empty ops / attempts / runs, a record with only the flags set
    for extra in ({'mode': 'write', 'write': {'attempts': [], 'ops': []}, 'runs': []}, {'mode': 'write', 'write': {'attempts': []}},
                  {'restartNotice': True, 'interruption': 'app-exit', 'correctedAt': 'x', 'correctionDeliveredTurnId': ''}):
        for status in STATUSES:
            out.append({'p': 'B', 'session': {'delegations': [{'id': 'd0', 'status': status, **extra}]}, 'alive': [], 'files': {}, **w})
    for n in (999, 1000):
        for tail in (EMOJI, EMOJI + 'b'):
            out += [e_case(w, 'z' * n + tail), c_case(w, 'z' * (n + 3000) + tail)]
    out += [e_case(w, 'z' * 1000), e_case(w, 'z' * 1001)]
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'A', 'status': s} for s in ATT_STATUSES + ['', 'weird']]
    for limit, p in ((1000, 'E'), (4000, 'C')):
        for n in (limit - 2, limit - 1, limit, limit + 1):
            for tail in ('', EMOJI, EMOJI + 'b', 'é', '한'):
                t = 'a' * n + tail
                w = keys_world()
                cases.append(e_case(w, t) if p == 'E' else c_case(w, t))
    for _ in range(args.random // 10):
        w = world(r)
        cases.append(e_case(w, keyed(r, cut_text(r, 1000), w, 1000), r.random() < 0.7, i18n_args(r, w)))
    for _ in range(args.random // 20):
        w = world(r)
        cases.append(c_case(w, keyed(r, cut_text(r, 4000), w, 4000)))
    for _ in range(args.random // 20):
        w = world(r)
        t = keyed(r, text(r, r.randint(0, 600)).replace(' ', r.choice([' ', '\n'])), w, 256)
        old = r.random() < 0.15
        cases.append(t_case(w, None if old else t, None if old else r.choice([True, True, False, None]), t if old else ''))
    for _ in range(args.random // 10):
        runs = [({'attemptId': r.choice(ATT_IDS)} if r.random() < 0.8 else {}) for _ in range(r.randint(0, 6))]
        cases.append({'p': 'L', 'runs': None if r.random() < 0.05 else runs, 'id': r.choice(ATT_IDS)})
    cases += [b_case(r) for _ in range(args.random)]
    cases += [b_case(r, r.randint(8, 20)) for _ in range(args.random // 20)]
    red, fix = redact_cases(r), fixed_cases()
    print(f'cases: {len(cases)} generated + {len(red)} redact family + {len(fix)} fixed (LMAPWXWY-T1)')
    return cases + red + fix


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


def units(s):
    return len(s.encode('utf-16-le')) // 2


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
    margs = i18n.get('args') if has_i18n else None
    margs = [v for v in margs.values() if isinstance(v, str)] if isinstance(margs, dict) else []
    return [b(has_file), b(obj), b(id_match), b(attempt_match), b(code_ok), b(reaped_bool), stop, b(dct.get('reaped') is True),
            b(num(code) and code == 0), b(num(code)), b(isinstance(dct.get('signal'), str)),
            '0 -' if fe is None else f'1 {hx(fe)}', b(has_i18n), texts(margs)]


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
    keys = f"{texts(cs.get('keys', []))} {texts(cs.get('escaped', []))}"
    if p == 'E':
        return f"E {keys} {hx(cs['raw'])} {b(cs['i18n'])} {texts(cs['args'] or [])}"
    if p == 'C':
        return f"C {keys} {hx(cs['failure'])}"
    if p == 'T':
        tail = '0 -' if cs['tail'] is None else f"1 {hx(cs['tail'])}"
        return f"T {keys} {tail} {-1 if cs['tailCut'] is None else int(cs['tailCut'])} {hx(cs['fileTail'])}"
    if p == 'L':
        return f"L {texts([x.get('attemptId', '') for x in cs['runs'] or []])} {hx(cs['id'])}"
    ds = cs['session'].get('delegations') or []
    alive = set(cs['alive'])
    return ' '.join(['B', keys, str(len(ds))] + [str(t) for d in ds for t in item_tokens(d, cs['files'], alive)])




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
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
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
              f'KD-1/KD-2/KD-3 (TS keeps a lone surrogate / never matches an absent attemptId) judged by spec: {sum(kd.values())} {kd}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, json.dumps(cs, ensure_ascii=False)[:900], '\n    want', want[:400], '\n    got ', got[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('closing_exit', 'return ended(Status::Interrupted, true);', 'return ended(Status::Interrupted, false);'),
    ('closing_stop', 'return s == StopReason::Disconnect || item_stop == ItemStop::Closing; }', 'return s == StopReason::Disconnect || s == StopReason::Stop; }'),
    ('worker_gone', 'return unknown_end(UnknownReason::WorkerGone, ProcessState::Gone);', 'return unknown_end(UnknownReason::WorkerUnchecked, ProcessState::Gone);'),
    ('parts_reaped', 'return EndError { ending: Some(ending_of(has_code, has_signal)), not_reaped: !reaped };', 'return EndError { ending: Some(ending_of(has_code, has_signal)), not_reaped: reaped };'),
    ('cut_ge', 'if u > limit - n {', 'if u >= limit - n {'),
    ('end_of_interrupted', 'Status::Interrupted => { return RunEnd::Interrupted; }', 'Status::Interrupted => { return RunEnd::Unknown; }'),
    ('close_ended', 'if has_run && !run_ended && (status == Status::Unknown || status == Status::Interrupted) {\n    return Some', 'if has_run && (status == Status::Unknown || status == Status::Interrupted) {\n    return Some'),
    ('stale_notice', 'if stale {\n    return true;', 'if stale {\n    return false;'),
    ('intr_app_exit', 'return x.interruption;\n', 'return true;\n'),
    ('main_apply_auto', 'return a.state == MainApply::Scheduled && a.by != ApplyBy::User && a.by != ApplyBy::Auto;', 'return a.state == MainApply::Scheduled && a.by != ApplyBy::User;'),
    ('op_writing', 'OpStage::Writing => { return OpChange::WasWriting; }', 'OpStage::Writing => { return OpChange::WasPreparing; }'),
    ('live_preparing', 'return status == Status::Preparing || status == Status::Running;', 'return status == Status::Running;'),
    ('last_run_first', 'string_eq(vec_get::<String>(attempt_ids, k), id) {\n      return Some(k);', 'string_eq(vec_get::<String>(attempt_ids, k), id) {\n      return Some(0);'),
    ('cut_before_redact', 'let clean: String = redact_provider_keys(raw, keys, escaped);\n  let end: usize = error_cut(clean, limit);\n  return push_span(string_new(), clean, 0, end);', 'let end: usize = error_cut(raw, limit);\n  let head: String = push_span(string_new(), raw, 0, end);\n  return redact_provider_keys(head, keys, escaped);'),
    ('wire_keep_dirty', '  if clean_same {\n    return WireKeep::Keep;\n  }\n  return WireKeep::Redact;', '  return WireKeep::Keep;'),
    ('tail_keep_first_line', '  if cut {\n    match after_newline(clean) {', '  if cut && !cut {\n    match after_newline(clean) {'),
    ('tail_cut_absent', 'None => { return units >= TAIL_UNITS; }', 'None => { return false; }'),
    ('merge_touching', 'if open && start <= hi {', 'if open && start < hi {'),
    ('quiet_interrupted', 'if s == Status::Interrupted {\n    return Notice::Interrupted;', 'if s == Status::Interrupted {\n    return Notice::Quiet;'),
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


# ---------------------------------------------------------------- perf (smoke)
def one_cell(exe, lane, n):
    """one (lane, n) cell in its own process: the harness line plus the process max RSS in bytes"""
    out = WORK / 'perf.line'
    with open(out, 'w') as f:
        p = subprocess.Popen([str(exe), 'perf', str(args.rounds), lane, n], stdout=f)
        _, status, usage = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
    if p.returncode:
        raise RuntimeError(f'perf {lane} {n} failed: {p.returncode}')
    j = json.loads(out.read_text())
    j['max_rss'] = usage.ru_maxrss * (1 if sys.platform == 'darwin' else 1024)
    return j


def run_perf():
    failed = False
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        p = subprocess.run([str(exe), 'perf', '1'], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); failed = True; continue
        cells = [(j['lane'], j['n']) for j in map(json.loads, p.stdout.splitlines())]
        print(f'\nrs/{backend} perf, smoke (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; '
              f'allocs per round, peak heap bytes, process max RSS bytes: pruv/hand)')
        for lane, n in cells:
            if not lane.endswith('_pruv'):
                continue
            h, j = one_cell(exe, lane[:-5] + '_hand', n), one_cell(exe, lane, n)
            print(f"  {lane[:-5]:<17} n={n:<7} pruv {j['per_call_ns']:>12} hand {h['per_call_ns']:>12} "
                  f"time {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                  f"peak {j['peak_heap']}/{h['peak_heap']} rss {j['max_rss']}/{h['max_rss']} "
                  f"({j['max_rss'] / h['max_rss']:.3f}){'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)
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

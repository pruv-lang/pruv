"""Compare each synthetic decision with Lair's pinned TypeScript."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
PIN = 'a7f495457'
SOURCES = ['src/backend/recovery-account.ts', 'src/backend/store.ts', 'src/backend/role-policy-resolve.ts',
           'src/shared/engine-model.ts', 'src/shared/i18n/core.ts', 'src/shared/i18n/wire-work.ts',
           'src/shared/i18n/wire.ts', 'src/logic/limit-now.ts', 'src/logic/listed-model.ts', 'src/logic/records.ts']
EXPECTED = '5c9e622d105f68660c119e41f7714584ad11cd713b4ede1574e05d143a1007b8'
COUNT = 5658
LANES = ('hand', 'rust', 'llvm')


def run(*cmd, cwd=HERE, **kwargs):
    return subprocess.run(cmd, check=True, cwd=cwd, **kwargs)


def resources(cost):
    if os.uname().sysname == 'Darwin':
        status = subprocess.check_output(['memory_pressure'], text=True).splitlines()[-1]
        free = int(status.split()[-1].rstrip('%'))
        print(status, os.getloadavg(), flush=True)
        run('sysctl', 'vm.swapusage')
        if free < 30 + cost:
            raise RuntimeError('Insufficient free memory for this step')


def oracle(lair):
    with tempfile.TemporaryDirectory(dir='/tmp', prefix='shadowrecover1_', suffix='_lair') as stage:
        print('archive', stage, flush=True)
        with subprocess.Popen(['git', '-C', lair, 'archive', PIN, *SOURCES], stdout=subprocess.PIPE) as git:
            run('tar', '-x', '-C', stage, stdin=git.stdout)
            if git.wait():
                raise RuntimeError('Lair archive failed')
        resources(6)
        run('node', 'oracle.mjs', stage)


def between(path, start, end):
    text = (HERE.parent / path).read_text()
    a = text.index(start)
    return text[a:text.index(end, a)].strip() + '\n'


def stage_sources():
    # Reuse only the necessary functions. The limit snapshot here has raw ISO
    # strings, including epoch zero, instead of rolepolicy's zero sentinel.
    for pruv in (True, False):
        root = 'root.pruv' if pruv else 'hand.rs'
        policy = 'rolepolicy/' + root
        code = between(policy, 'fn version(', 'pub fn engine_listed_model(')
        # Explicit empty aliases differ from absent aliases for an empty id.
        if pruv:
            code = code.replace('if resolved<0 && len(m.resolved)>0 && m.resolved == id { resolved = i64(i); }',
                                'if let Some(alias) = m.resolved { if resolved < 0 && alias == id { resolved = i64(i); } }')
        else:
            code = code.replace('!m.resolved.is_empty() && m.resolved == id', 'm.resolved.as_deref() == Some(id)')
        code += between(policy, 'fn has(', 'pub fn account_key(')
        code += between('threadslot/' + ('root.pruv' if pruv else 'hand/threadslot.rs'),
                        'pub fn copied_turn(', '// `account ?')
        code += between('sourcebudget/' + ('root.pruv' if pruv else 'hand/sourcebudget.rs'),
                        'pub fn thread_slot(', 'fn has_thread(')
        limited = between(policy, 'fn limited(', 'fn refuse(')
        if pruv:
            code += between('isotime/root.pruv', 'pub const JS_TIME_MAX', '// iso_from_ms')
            code += between('isotime/root.pruv', 'pub fn evidence_alive(', '// limit-now.ts RESET_NEAR_MS')
            limited = limited.replace('evidence(w)>now', 'evidence_alive(w.checked, w.minutes, now)')
            limited = limited.replace(') -> bool {', ') -> bool requires 0 - JS_TIME_MAX <= now && now <= JS_TIME_MAX {')
        else:
            limited = limited.replace('evidence(w) > now', 'isotime::evidence_alive(&w.checked, w.minutes, now)')
        begin = limited.index('if info.reset')
        end = limited.index('return !request')
        parse = 'crate::isotime::ms_from_iso(info.reset)' if pruv else 'iso_parse(&info.reset)'
        code += limited[:begin] + 'if let Some(t) = ' + parse + ' { return t > now; }\n    ' + limited[end:]
        if pruv:
            code += between('startaccount/root.pruv', 'fn same(', 'fn claude(')
            (WORK / root).write_text((HERE / root).read_text() + '\n' + code)
        else:
            (WORK / 'reused.rs').write_text(code)
    shutil.copyfile(HERE / 'pruv.json', WORK / 'pruv.json')
    shutil.copyfile(HERE.parent / 'lib/isotime.pruv', WORK / 'isotime.pruv')


def build(compiler):
    rust = [shutil.which('rustc') or Path.home()/'.cargo/bin/rustc', '--edition=2021', '-O', '-Awarnings']
    clang = os.getenv('CLANG') or next((p for p in ('/opt/homebrew/opt/llvm@22/bin/clang',
                                                   '/usr/bin/clang-22') if Path(p).exists()), 'clang')
    stage_sources()
    resources(6)
    run(*rust, '--cfg', 'hand', 'harness.rs', '-o', 'work/hand')
    resources(6)
    run(compiler, 'root.pruv', '--manifest', 'pruv.json', '--proof-cache', 'proofs',
        '--emit', 'rs', '-o', 'generated.rs', '--also-llvm', 'native.ll', 'native.rs', cwd=WORK)
    resources(6)
    run(*rust, '--cfg', 'generated', 'harness.rs', '-o', 'work/rust')
    resources(6)
    run(clang, '-O2', '-Wno-override-module', '-c', 'work/native.ll', '-o', 'work/native.o')
    run(clang, '-O2', '-std=c11', '-DPRUV_RUST_ALLOCATOR', '-c', ROOT / 'pruvc/runtime.c', '-o', 'work/rt.o')
    resources(6)
    run(*rust, '--cfg', 'native', 'harness.rs', '-C', 'link-arg=work/native.o',
        '-C', 'link-arg=work/rt.o', '-o', 'work/llvm')


def judge():
    expected = (WORK / 'oracle').read_bytes()
    rows = expected.splitlines()
    if len(rows) != COUNT or hashlib.sha256(expected).hexdigest() != EXPECTED:
        raise RuntimeError(f'Oracle changed: {len(rows)} cases, {hashlib.sha256(expected).hexdigest()}')
    for lane in LANES:
        resources(4)
        with (WORK / 'inputs').open('rb') as inputs:
            result = run(WORK / lane, stdin=inputs, stdout=subprocess.PIPE).stdout
        actual = result.splitlines()
        if len(actual) != COUNT:
            raise RuntimeError(f'{lane}: {len(actual)} cases')
        for i, (a, b) in enumerate(zip(rows, actual)):
            if hashlib.sha256(a).digest() != hashlib.sha256(b).digest():
                raise RuntimeError(f'{lane} case {i}: expected {a[:400]!r}, got {b[:400]!r}')
        print(lane, COUNT, hashlib.sha256(result).hexdigest(), flush=True)


def smoke():
    resources(4)
    for lane in LANES[1:]:
        pairs = []
        for i in range(10):
            times = {}
            for tag in (('hand', lane) if i % 2 == 0 else (lane, 'hand')):
                with (WORK / 'inputs').open('rb') as inputs:
                    times[tag] = list(map(int, run(WORK / tag, 'smoke', stdin=inputs, stdout=subprocess.PIPE).stdout.split()))
            pairs.append((times['hand'], times[lane]))
        for k, name in enumerate(('read', 'reset', 'chain')):
            hand = statistics.median(h[k] for h, _ in pairs) / 20000
            pruv = statistics.median(p[k] for _, p in pairs) / 20000
            ratio = statistics.median(p[k] / h[k] for h, p in pairs)
            print(f'{name} {lane}: hand {hand:.2f} ns, Pruv {pruv:.2f} ns, paired median {ratio:.3f}x')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--lair', type=Path, default=os.getenv('LAIR_REPO', Path.home()/'Projects/lair'))
    parser.add_argument('--pruvc', type=Path, default=os.getenv('PRUVC', ROOT/'pruvc-rs/target/release/pruvc'))
    parser.add_argument('--smoke', action='store_true')
    args = parser.parse_args()
    WORK.mkdir(exist_ok=True)
    oracle(args.lair.resolve())
    build(args.pruvc.resolve())
    judge()
    if args.smoke:
        smoke()

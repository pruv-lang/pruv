"""Compare each synthetic decision with Lair's pinned TypeScript."""
import argparse
import json
import random
import re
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
PIN = '83dad069e'
SOURCES = ['src/'+name+'.ts' for name in (
    'logic/narration', 'logic/reply-blocks', 'shared/common-memory', 'shared/reply-blocks',
    'shared/contracts', 'shared/session-run', 'shared/approval', 'shared/send-cancel-types',
    'shared/turn-parts', 'shared/request-source')]
EXPECTED = '0ae3881e3762cba8b046f1186c01c7c7a9be6754c134c7021f15ae231b8da500'
COUNT = 11634
LANES = ('hand', 'rust', 'llvm')


def run(*cmd, cwd=HERE, **kwargs):
    return subprocess.run(cmd, check=True, cwd=cwd, **kwargs)


def resources(cost):
    if hasattr(os, 'uname') and os.uname().sysname == 'Darwin':
        status = subprocess.check_output(['memory_pressure'], text=True).splitlines()[-1]
        free = int(status.split()[-1].rstrip('%'))
        print(status, os.getloadavg(), flush=True)
        run('sysctl', 'vm.swapusage')
        if cost >= 10:
            busy = subprocess.run(['pgrep', '-fl', 'cargo |rustc'], text=True, stdout=subprocess.PIPE)
            if any(len(parts) > 1 and Path(parts[1]).name in ('cargo', 'rustc')
                   for parts in map(str.split, busy.stdout.splitlines())):
                raise RuntimeError('Another compiler job is active')
        if free < 30 + cost:
            raise RuntimeError('Insufficient free memory for this step')


M = '› '
UWS = [' ', '　', '﻿', ' ', ' ', ' ']   # JS trim / \s, not ASCII
WORDS = ['파일을 읽었다', 'Checked it', 'done', '본문', 'x', 'a b', '설정', '…', '。', '›', '>', '|']
PUNCT = ['.', '!', '?', '。', '…', ',', ':', '']
LINES = [
    '', ' ', '  ', '\t', '\v', '\f', '\r', ' \t ', M, M.strip(), M + ' ', M + 'x', '›x', ' ' + M + 'x', '\t' + M + 'x',
    M + 'a. › b', 'a. › b', 'a! › b? › c', 'a。 › b', 'a… › b', 'a, › b', 'a. ›b', 'a.  › b', 'a . › b', '. › ',
    '. › . › ', M + '. › ', 'a.› b', M + M + 'x', '> ' + M + 'q', '>' + M, '- ' + M + 'l', '* x', '+ x', '-x',
    '1. ' + M + 'x', '12) x', '123456789. x', '1234567890. x', '1.x', '0) x', '.1 x', '123456789. › x', '1234567890. › x', '12) › x',
    '```', '````', '~~~', '``', '~~', ' ```', '   ```', '    ```', '```ts', '``` ', '```\r', '```x ', '```x ',
    '~~~ x', '`~`', '```` ', '~~~~', '```' + M + 'x', '\t```',
    '| a | b |', '|---|---|', '| :-: | --: |', '|---|', '---|---', '| a |', '|-|', '|--|', ' | a |', ' |---|', 'a | b',
    '| --- | -- |', '|:---:|', '| ::--- |', '|---|\r', '||', '|', '| › x |', M + '| x |',
    ' ', '　x', M + ' ', 'a. ›  ', '|  --- |', '``` ', '```x ',
]


def rand_line(r):
    k = r.random()
    if k < 0.45:
        return r.choice(LINES)
    if k < 0.6:
        return M + r.choice(WORDS) + r.choice(PUNCT)
    if k < 0.75:
        parts = [r.choice(WORDS) + r.choice(PUNCT) for _ in range(r.randint(1, 4))]
        return r.choice(['', M]) + ' › '.join(parts)
    if k < 0.82:
        return r.choice(UWS) * r.randint(1, 2) + r.choice(['', 'x', M])
    if k < 0.9:
        return ''.join(r.choice(['|', '-', ':', ' ', 'a', '\t']) for _ in range(r.randint(1, 8)))
    return r.choice([' ', '', '`', '~']) * r.randint(0, 2) + r.choice(['`', '~']) * r.randint(2, 5) + r.choice(['', ' ', 'x', ' x ', '\t'])


def gen_texts():
    r = random.Random(1)
    texts = [''] + LINES[:]
    pins = [
        M + 'a\n\nbody', 'body\n\n' + M + 'a', 'body\n' + M + 'a\nmore', 'body\n\n\n\n' + M + 'a\n\n\nmore',
        'a\n\n\n\n\nb', '\n\n\na\n\n', ' \n\t\nbody\n \n', 'a\n' + M + 'p\n\n\nb\n\n\n\nc', M + 'p', M + 'p\n', M + 'p\n\n',
        M + 'p\n›', 'body\n›', '›\nbody', 'body\n› ', 'body\n›\n', '```\n' + M + 'x\n```\n' + M + 'y',
        '```\n' + M + 'x', '````\n```\n' + M + 'x\n````\n' + M + 'y', '~~~\n```\n' + M + 'x\n~~~', '```\n \n\n\n\n```',
        '```\n```x\n' + M + 'x\n```', '```\n```  \n' + M + 'x', '```\n```  \n' + M + 'x',
        '| a | b |\n|---|---|\n' + M + 'x | y', '| a | b |\n|---|---|\n' + M + 'x\n' + M + 'y',
        M + 'x | y\n|---|---|', 'a | b\n|---|', '  a | b\n|---|\n' + M + 'c',
        'a. › b\n\n\nc', M + 'a. › b. › c', 'x\n' + M + '\n\ny', '\n' + M + ' \n', M + ' \nx', 'x\n' + M + 'p\n　\ny',
        '```\n' + M + 'x\n```\r\n' + M + 'y', '> q\n' + M + 'p\n- l', '1. x\n' + M + 'y\n10. z',
    ]
    texts += pins
    for _ in range(3000):
        texts.append('\n'.join(rand_line(r) for _ in range(r.randint(1, 10))))
    return texts


# boundaries the random generator rarely makes (LMAPWXWY-T1)
FIXED = [
    '', M, M.strip(),
    '```\n' + M + 'open', 'body\n```\n' + M + 'open\n\n',
    '```\n~~~\n' + M + 'x\n~~~\n```\n' + M + 'y',
    'a | b\n| --- | --- |\n' + M + 'x | y', 'a | b\n --- | --- \n' + M + 'x | y',
    'a. › b', 'a! › b', 'a? › b', 'a。 › b', 'a… › b',
    '1234567890. x\n' + M + 'p', M + 'p\n\n', 'body\n' + M + 'p\n',
]


def oracle(lair):
    (WORK / 'texts.json').write_text(json.dumps(gen_texts() + FIXED), encoding='utf8')
    with tempfile.TemporaryDirectory(dir=WORK, prefix='shadownarr1_', suffix='_lair') as stage:
        print('archive', stage, flush=True)
        with subprocess.Popen(['git', '-C', lair, 'archive', PIN, *SOURCES], stdout=subprocess.PIPE) as git:
            run('tar', '-x', '-C', stage, stdin=git.stdout)
            if git.wait():
                raise RuntimeError('Lair archive failed')
        resources(8)
        run('node', 'oracle.mjs', stage, env=dict(os.environ, TZ='UTC'))


def structure():
    # Compare declarations and counts per function. See README for the ownership audit.
    def parse(path):
        src = re.sub(r'(?m)^\s*//[^\n]*', '', path.read_text(encoding='utf8'))
        types = {}
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = body.replace('pub ', '')
            if kind == 'enum':
                body = re.sub(r'\w+: ', '', body)
            types[name] = kind, re.sub(r'\s+', '', body).rstrip(',')
        shapes = {}
        for name, body in re.findall(r'^(?:pub )?fn (\w+)\((.*?)^}', src, re.M | re.S):
            patterns = [r'\bwhile |\bfor |\.any\(', r'with_capacity\(',
                        r'\.push\(|vec_push::|string_push_char\(', r'\.push_str\(|string_push_str\(']
            shapes[name] = tuple(len(re.findall(pattern, body)) for pattern in patterns)
        return types, shapes

    ht, hf = parse(HERE/'hand/narration.rs')
    pt, pf = parse(HERE/'root.pruv')
    for left, right in [(ht, pt), (hf, pf)]:
        diff = {key: (left.get(key), right.get(key)) for key in left.keys() | right.keys()
                if left.get(key) != right.get(key)}
        if diff:
            raise RuntimeError(f'Structure mismatch {diff}')
    print('Type pairs', len(ht), 'function pairs', len(hf), 'slice gap: SHADOW-NARR-G1')


def stage_sources():
    shutil.copyfile(HERE / 'root.pruv', WORK / 'root.pruv')
    shutil.copyfile(HERE / 'pruv.json', WORK / 'pruv.json')


def build(compiler):
    rust = [shutil.which('rustc') or Path.home()/'.cargo/bin/rustc', '--edition=2021', '-O', '-Awarnings']
    clang = os.getenv('CLANG') or next((p for p in ('/opt/homebrew/opt/llvm@22/bin/clang',
                                                   '/usr/bin/clang-22') if Path(p).exists()), 'clang')
    stage_sources()
    resources(20)
    run(*rust, '--cfg', 'hand', 'harness.rs', '-o', 'work/hand')
    resources(20)
    run(compiler, 'root.pruv', '--manifest', 'pruv.json', '--proof-cache', 'proofs',
        '--emit', 'rs', '-o', 'generated.rs', '--also-llvm', 'native.ll', 'native.rs', cwd=WORK)
    resources(20)
    run(*rust, '--cfg', 'generated', 'harness.rs', '-o', 'work/rust')
    resources(20)
    run(clang, '-O2', '-Wno-override-module', '-c', 'work/native.ll', '-o', 'work/native.o')
    resources(4)
    run(clang, '-O2', '-std=c11', '-DPRUV_RUST_ALLOCATOR', '-c', ROOT / 'pruvc/runtime.c', '-o', 'work/rt.o')
    resources(20)
    run(*rust, '--cfg', 'native', 'harness.rs', '-C', 'link-arg=work/native.o',
        '-C', 'link-arg=work/rt.o', '-o', 'work/llvm')


def judge():
    expected = (WORK / 'oracle').read_bytes()
    rows = expected.splitlines()
    if len(rows) != COUNT or hashlib.sha256(expected).hexdigest() != EXPECTED:
        raise RuntimeError(f'Oracle changed: {len(rows)} cases, {hashlib.sha256(expected).hexdigest()}')
    print('TS', COUNT, EXPECTED)
    for lane in LANES:
        resources(4)
        with (WORK / 'inputs').open('rb') as inputs:
            result = run(WORK / lane, stdin=inputs, stdout=subprocess.PIPE).stdout
        actual = result.splitlines()
        if len(actual) != COUNT:
            raise RuntimeError(f'{lane}: {len(actual)} cases')
        for i, (a, b) in enumerate(zip(rows, actual), 1):
            if hashlib.sha256(a).digest() != hashlib.sha256(b).digest():
                j = next((k for k, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
                start = max(0, j - 48)
                raise RuntimeError(f'{lane} case {i} byte {j}: expected {a[start:j+80]!r}, got {b[start:j+80]!r}')
        print(lane, COUNT, hashlib.sha256(result).hexdigest(), flush=True)


def smoke():
    resources(4)
    print('smoke, loaded')
    for lane in LANES[1:]:
        pairs = []
        for i in range(10):
            times = {}
            for tag in (('hand', lane) if i % 2 == 0 else (lane, 'hand')):
                with (WORK / 'inputs').open('rb') as inputs:
                    times[tag] = list(map(int, run(WORK / tag, 'smoke', stdin=inputs, stdout=subprocess.PIPE).stdout.split()))
            pairs.append((times['hand'], times[lane]))
        for j, name in enumerate(('visible_reply', 'split_reply_body', 'display_text')):
            ratio = statistics.median(p[j] / h[j] for h, p in pairs)
            flag = ' >=1.5x' if ratio >= 1.5 else ''
            print(f'{name} {lane}: paired median {ratio:.3f}x{flag}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--lair', type=Path, default=os.getenv('LAIR_REPO', Path.home()/'Projects/lair'))
    parser.add_argument('--pruvc', type=Path, default=os.getenv('PRUVC', ROOT/'pruvc-rs/target/release/pruvc'))
    parser.add_argument('--smoke', action='store_true')
    args = parser.parse_args()
    WORK.mkdir(exist_ok=True)
    structure()
    oracle(args.lair.resolve())
    build(args.pruvc.resolve())
    judge()
    if args.smoke:
        smoke()

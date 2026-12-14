"""Build and compare synthetic shadow cases. Run with a release pruvc."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

PIN = 'ff223ee4f'


def digest(obj):
    return hashlib.sha256(json.dumps(obj, sort_keys=True, separators=(',', ':')).encode()).hexdigest()


def run_suite(here, sources, count, timing=False, *, nfc=False):
    repo = here.parents[2]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair', default=os.getenv('LAIR_REPO', Path.home() / 'Projects/lair'))
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--pruvc', type=Path, default=os.getenv('PRUVC_RS', repo / 'pruvc-rs/target/release/pruvc'))
    args = parser.parse_args()
    compiler = args.pruvc.resolve()
    work = here / 'work'
    work.mkdir(exist_ok=True)
    os.chdir(here)

    def run(*cmd, **kwargs):
        subprocess.run(cmd, check=True, **kwargs)

    def generate(src):
        run('node', 'oracle.mjs', src)

    if args.lair_copy:
        generate(args.lair_copy.resolve())
    else:
        with tempfile.TemporaryDirectory(dir=work, prefix='shadowsearch1_') as src:
            with subprocess.Popen(['git', '-C', args.lair, 'archive', PIN, *sources], stdout=subprocess.PIPE) as p:
                run('tar', '-x', '-C', src, stdin=p.stdout)
                if p.wait():
                    raise RuntimeError('archive failed')
            generate(src)
    run(compiler, 'root.pruv', '--manifest', 'pruv.json', '--emit', 'rs', '-o', 'work/gen.rs',
        '--proof-cache', 'work/proofs', '--module-cache', 'work/modules', '--also-llvm', 'work/gen.ll', 'work/llvm.rs')
    clang = os.getenv('CLANG') or next((str(p) for p in [Path('/opt/homebrew/opt/llvm@22/bin/clang'),
                                                       Path('/usr/bin/clang-22')] if p.exists()), 'clang')
    run(clang, '-O2', '-c', 'work/gen.ll', '-o', 'work/gen.o')
    run(clang, '-O2', '-std=c11', '-DPRUV_RUST_ALLOCATOR', '-c', repo / 'pruvc/runtime.c', '-o', 'work/rt.o')
    deps = compiler.parent / 'deps'
    serde = max(deps.glob('libserde_json-*.rlib'), key=lambda f: f.stat().st_mtime)
    rustc = shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
    lanes = ['hand', 'generated', 'native']
    expected = json.loads((work / 'expected.json').read_text())
    assert len(expected) == count, len(expected)
    hashes = [{'ts': digest(case)} for case in expected]
    for lane in lanes:
        extra = ['-C', 'link-arg=work/gen.o', '-C', 'link-arg=work/rt.o'] if lane == 'native' else []
        env = dict(os.environ, RUSTUP_TOOLCHAIN=(repo / 'pruvc-rs/rust-toolchain.toml').read_text().split('"')[1])
        if nfc and lane == 'hand':
            cargo = shutil.which('cargo') or str(Path.home() / '.cargo/bin/cargo')
            run(cargo, 'rustc', '--locked', '--release', '--target-dir', 'work/target', '--bin', 'hand',
                '--', '--cfg', 'hand', '-Awarnings', env=env)
            suffix = '.exe' if os.name == 'nt' else ''
            shutil.copy2(work / 'target/release' / ('hand' + suffix), work / ('hand' + suffix))
        else:
            run(rustc, '--edition=2021', '-Awarnings', '-O', '-Clto=thin', '--cfg', lane, '--extern',
                f'serde_json={serde}', '-L', f'dependency={deps}', 'harness.rs', *extra, '-o', work / lane, env=env)
        output = subprocess.check_output([work / lane]).splitlines()
        assert len(output) == count
        for i, line in enumerate(output):
            got = json.loads(line)
            hashes[i][lane] = digest(got)
            if hashes[i][lane] != hashes[i]['ts']:
                raise ValueError(lane, i, str(expected[i])[:500], str(got)[:500])
        print(lane, count, 'equal')
    (work / 'hashes.json').write_text(json.dumps(hashes, indent=2) + '\n')
    if timing:
        for lane in lanes[1:]:
            samples = {'hand': [], lane: []}
            for i in range(9):
                for name in list(samples)[::(-1 if i % 2 else 1)]:
                    samples[name].append(int(subprocess.check_output([work / name, 'time'])))
            print('median ns', {k: statistics.median(v) for k, v in samples.items()})


if __name__ == '__main__':
    run_suite(Path(__file__).resolve().parent, ['src/backend/requests/search.ts', 'src/logic/search-match.ts',
              'src/shared/chat-ref.ts', 'src/shared/async-reply.ts', 'src/backend/requests/ai-result.ts',
              'src/backend/provider-accounts.ts','src/shared/i18n/core.ts','src/shared/i18n/async-question.ts'], 222, True, nfc=True)

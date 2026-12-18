#!/usr/bin/env python3
"""Compare the hand and Pruv ports with the pinned Lair source."""
import argparse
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
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
COMMIT = "08544590"
SOURCES = ("renderer/md-changes/diff.ts", "renderer/comment-anchor.ts", "shared/comments-types.ts")
MUTANTS = (
    ("compare_limit", "> max_total_chars();", ">= max_total_chars();"),
    ("types", "types_a[q] != types_b[j]", "types_a[q] == types_b[j]"),
    ("nearest_tie", "gap < distance", "gap <= distance"),
)

def fixtures(seed, count):
    rng = random.Random(seed)
    white = "\t\n\v\f\r \xa0\u1680" + "".join(map(chr, range(0x2000,0x200b))) + "\u2028\u2029\u202f\u205f\u3000\ufeff"
    alphabet = "abaa😺🦊한é\n\0" + white + "\x85\u200b"
    word = lambda n: "".join(rng.choices(alphabet,k=n))

    def blocks():
        return [[rng.randrange(4),rng.randint(1,2)] for _ in range(rng.randrange(13))]

    def changes(a, b):
        n, m = (sum(w for _,w in v) for v in (a,b))
        count = rng.randrange(7)
        aa = iter(sorted(rng.choices(range(n+1),k=2*count)))
        bb = iter(sorted(rng.choices(range(m+1),k=2*count)))
        return [[next(aa),next(aa),next(bb),next(bb)] for _ in range(count)]

    yield ["limit","",""]
    for n in (599999,600000,600001):
        yield ["limit","😺"*(n//2),"x"*(n%2)]
        yield ["label",["x"*n,""],[[[1,1]],[[1,1]]],[[]]]
    for n in range(12):
        yield ["label",[""]*n,[[[1,1]]]*n,[[] for _ in range(max(0,n-1))]]
    special = [
        ([],[],[]), ([[0,1]],[[0,1]],[]),
        ([[0,1],[1,1]],[[1,1],[2,1]],[[0,2,0,2]]),
        ([[0,2],[0,2]],[[0,2],[0,2]],[[0,1,0,1],[1,1,1,1],[1,3,1,3]]),
        ([],[[1,1]],[[0,0,0,1]]), ([[1,1]],[],[[0,1,0,0]]),
    ]
    for a,b,rs in special:
        for kind in ("ranges","compare"):
            yield [kind,a,b,rs]
        yield ["label",["a","b"],[a,b],[rs]]
    selections = [
        ("",0,0), ("A",0,1), ("x\nA",2,3), ("a😺b",2,4), ("😺",0,1),
        ("😺"+"x"*31+"Q",33,34), ("Q"+"x"*31+"😺",0,1),
        ("x"*499+"😺",0,501), ("😺"+"x"*510,1,520), ("abc",-2,-1),
        ("abc",9,2), ("abc",9,99), ("abc",1,1), (white,0,50),
        *[(ch,0,1) for ch in white+"\x85\u200b"],
    ]
    for case in selections:
        for kind in ("message","document"):
            yield [kind,*case]
    lookups = [
        ("a","a","",""), ("foo","","",""), ("abc","q","",""),
        ("aaa","aa","",""), ("aba","a","",""), ("a"*80,"aa","a"*32,"a"*32),
        ("😺"+"x"*31+"Q","Q","x"*31,"miss"),
        ("Q"+"x"*31+"😺","Q","miss","x"*31),
        ("😺a😺a","a","😺",""), ("abc","b","wrong","wrong"),
    ]
    for case in lookups:
        yield ["find_message",*case]
        for near in (-2**53,1,37,2**53):
            yield ["find_document",*case,near]
    for _ in range(count):
        a,b = blocks(),blocks()
        rs = changes(a,b)
        yield ["ranges",a,b,rs]
        yield ["compare",a,b,rs]
        n = rng.randrange(12)
        versions = [blocks() for _ in range(n)]
        yield ["label",[word(rng.randrange(50)) for _ in versions],versions,
               [changes(a,b) for a,b in zip(versions,versions[1:])]]
        text = word(rng.randrange(70))
        bounds = rng.choices(range(-4,len(text)*2+5),k=2)
        yield ["message",text,*bounds]
        yield ["document",text,*bounds]
        i = rng.randrange(len(text)+1)
        j = rng.randrange(i,len(text)+1)
        quote = text[i:j]
        prefix = text[:i].encode("utf-16-le")[-64:].decode("utf-16-le","ignore")
        suffix = text[j:].encode("utf-16-le")[:64].decode("utf-16-le","ignore")
        if rng.random() < .4:
            prefix = word(3)
        if rng.random() < .4:
            suffix = word(3)
        yield ["find_message",text,quote,prefix,suffix]
        yield ["find_document",text,quote,prefix,suffix,rng.randrange(-5,len(text)*2+5)]
        yield ["limit",text,word(30)]


def run(cmd, **kwargs):
    p = subprocess.run(list(map(str,cmd)),capture_output=True,text=True,encoding="utf-8",timeout=600,**kwargs)
    if p.returncode:
        raise RuntimeError(f"{cmd[0]} 종료 코드 {p.returncode}\n{p.stdout}\n{p.stderr}")
    return p.stdout


def perf(exe, rounds):
    for cell in ("compare_blocks","label_indexes","find_document_anchor"):
        samples = {"hand": [], "pruv": []}
        for r in range(rounds):
            for lane in (("hand","pruv") if r%2 == 0 else ("pruv","hand")):
                cmd = [exe,lane,"perf",cell]
                linux = sys.platform.startswith("linux") and Path("/usr/bin/time").exists()
                if linux:
                    p = subprocess.run(["/usr/bin/time","-f","%M",*map(str,cmd)],
                                       capture_output=True,text=True,check=True,timeout=120)
                    ns, allocs = map(float,p.stdout.split())
                    rss = float(p.stderr.strip())
                else:
                    ns, allocs = map(float,run(cmd).split())
                    rss = None
                samples[lane].append((ns,allocs,rss))
        med = {lane: [statistics.median(x) if x[0] is not None else None for x in zip(*rows)]
               for lane,rows in samples.items()}
        pairs = [p[0]/h[0] for p,h in zip(samples["pruv"],samples["hand"])]
        print(f"{cell} L: hand {med['hand']}, Pruv {med['pruv']} (ns, 할당, KiB RSS), "
              f"시간 비율 중앙값 {statistics.median(pairs):.3f}, 범위 {min(pairs):.3f}–{max(pairs):.3f}",flush=True)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--lair-copy",type=Path,default=HERE/"_lair")
    ap.add_argument("--only",choices=("cases","mutants","perf"))
    ap.add_argument("--seed",type=int,default=1)
    ap.add_argument("--random",type=int,default=700)
    ap.add_argument("--rounds",type=int,default=9)
    mode = ap.add_mutually_exclusive_group()
    mode.add_argument("--hand-only",action="store_true")
    mode.add_argument("--unverified",action="store_true",help="진단용. 증명·변이·성능 판정 제외")
    args = ap.parse_args()
    if args.random < 0 or args.rounds < 1:
        ap.error("--random은 0 이상, --rounds는 1 이상이어야 합니다")
    if (args.hand_only or args.unverified) and args.only != "cases":
        ap.error("진단 모드는 --only cases와 함께 사용합니다")
    with tempfile.TemporaryDirectory(dir=HERE,prefix=".run-") as tmp:
        return execute(args,Path(tmp))


def execute(args, work):
    os.environ["TMPDIR"] = str(work)
    root = HERE/"root.pruv"
    def functions(path):
        return re.findall(r"^(?:pub )?fn (\w+)",path.read_text(),re.M)

    if functions(root) != functions(HERE/"hand/mddiff.rs"):
        raise RuntimeError("손 Rust와 Pruv의 함수 순서가 다릅니다")
    harness = (HERE/"harness.rs").read_text().replace("@HAND@",str(HERE/"hand/mddiff.rs"))
    rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home()/".cargo/bin/rustc"
    if args.only != "perf":
        source = args.lair_copy.resolve()
        local = work/"lair"
        for relative in SOURCES:
            relative = "src/"+relative
            dst = local/relative
            dst.parent.mkdir(parents=True,exist_ok=True)
            if source.exists():
                shutil.copyfile(source/relative,dst)
            else:
                lair_repo = os.getenv("LAIR_REPO",str(HERE.parents[2].with_name("lair")))
                dst.write_text(run(["git","-C",lair_repo,"show",f"{COMMIT}:{relative}"]),encoding="utf-8")
        cases = work/"cases.json"
        cases.write_text(json.dumps(list(fixtures(args.seed,args.random))),encoding="ascii")
        wire = work/"wire"
        judge = [os.getenv("NODE","node"),HERE/"judge.mjs",local,cases]
        run([*judge,"--wire",wire])

    def compare(exe, label, lane, examples=True):
        path = work/"result.jsonl"
        path.write_text(run([exe,lane,wire]),encoding="ascii")
        report, = json.loads(run([*judge,path]))
        print(f"{label}/{lane}: {sum(1 for _ in path.open())}건, 미설명 차이 {report['differences']}건, "
              f"알려진 차이 {report['known']}",flush=True)
        for example in report["examples"] if examples else []:
            print(json.dumps(example,ensure_ascii=False)[:650])
        return report["differences"]

    def link(directory, generated, extra):
        main = directory/"main.rs"
        main.write_text(harness.replace("@SOL@",str(generated)))
        exe = directory/"runner"
        run([rustc,"--edition","2021","-O",main,"-o",exe,*extra])
        return exe

    if args.hand_only:
        return int(bool(compare(link(work,"",["--cfg","hand_only"]),"비교","hand")))

    spec = importlib.util.spec_from_file_location("l3_common",HERE.parent/"supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    compiler,_ = common.configure(work)
    compiler.RUSTC = str(rustc)

    def build(backend, source, directory):
        directory.mkdir(exist_ok=True)
        manifest = source.with_name("pruv.json")
        if source != root:
            shutil.copyfile(HERE/"pruv.json",manifest)
        flags = ["--manifest",manifest,"--proof-cache",work/"proof","--module-cache",work/"modules"]
        if args.unverified:
            flags.append("--no-verify")
        compiled = compiler.compile_pruv("rs",str(source),directory,backend,list(map(str,flags)))
        if compiled["rc"]:
            raise RuntimeError(str(compiled["errors"] or compiled["stderr"]))
        extra = []
        if compiled["ll"]:
            extra,error = compiler.build_llvm_objects(compiled["ll"],"mddiff",str(directory))
            if error:
                raise RuntimeError(error)
            extra += ["--cfg","llvm_cells"]
        return link(directory,compiled["rs"],extra)

    failed = False
    rust_passed = False
    backends = ("rust",) if args.only == "mutants" else ("rust","llvm")
    for backend in backends:
        label = f"rs/{backend}"
        try:
            exe = build(backend,root,work/backend)
            if args.only != "perf":
                bad = compare(exe,label,"hand") + compare(exe,label,"pruv")
                failed |= bool(bad)
                if backend == "rust":
                    rust_passed = not bad
            if args.only in (None,"perf"):
                print(f"{label} 성능",flush=True)
                perf(exe,args.rounds)
        except RuntimeError as err:
            print(f"{label} 빌드 또는 실행 실패\n{err}",file=sys.stderr)
            failed = True
    if args.only in (None,"mutants"):
        if not rust_passed:
            raise RuntimeError("변이 검증에는 통과한 rs/rust 기준이 필요합니다")
        original = root.read_text()
        killed = 0
        for name,before,after in MUTANTS:
            if original.count(before) != 1:
                raise RuntimeError(f"변이 위치가 유일해야 합니다: {name}")
            directory = work/name
            directory.mkdir()
            mutant = directory/"root.pruv"
            mutant.write_text(original.replace(before,after,1))
            try:
                exe = build("rust",mutant,directory)
            except RuntimeError as err:
                if "'stage': 'verify'" not in str(err) or any(term in str(err).lower() for term in ("unknown", "resource_limit", "timeout")):
                    raise
                killed += 1
                print(f"{name}: 검증기가 변이 검출",flush=True)
                continue
            killed += bool(compare(exe,name,"pruv",examples=False))
        print(f"검출 변이 {killed}/{len(MUTANTS)}",flush=True)
        failed |= killed != len(MUTANTS)
    return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError,OSError,subprocess.SubprocessError) as err:
        sys.exit(str(err))

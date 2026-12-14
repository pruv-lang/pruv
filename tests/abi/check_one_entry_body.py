#!/usr/bin/env python3
"""LGD5-S1: a native object (`pruvc --emit obj`, `pruvc-ir-tool obj`) holds one copy of an entry body that both the raw
`pruv_abi_f` and its `pruv_abi_f__typed` twin call; a small body stays inlined into both. The .ll text (LTO input) keeps
the alwaysinline body. GAPFIX-14c3: so does a host that compiles the .ll with plain `clang -c` (the tests/llvm_lto.py
non-LTO path, `pruvc-ir-tool share` first), and the disassembly shows both wrappers calling (or tail-calling) that one
body. Usage: check_one_entry_body.py [PRUVC [WORKDIR]] (pruvc-ir-tool is taken from PRUVC's folder)"""
import os, pathlib, platform, re, shutil, subprocess, sys, tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
LOOP = """
    let mut s: i64 = 0;
    for i in 0..len(v) invariant true {
        let n: i64 = vec_get::<R>(v, i).n;
        if len(vec_get::<R>(v, i).name) > k { s = wrapping_add(s, n); } else { s = wrapping_add(s, wrapping_mul(n, -3)); }
        if n > 100 { s = wrapping_mul(s, 7); }
    }
"""
SRC = f"""
pub struct R {{ name: String, n: i64 }}
pub struct P {{ a: i64, b: i64 }}
pub fn big(v: Vec<R>, k: i64) -> i64 {{{LOOP}    return s;
}}
pub fn pick(v: Vec<R>, k: i64) -> P requires k >= 0 {{{LOOP}    return P {{ a: s, b: k }};
}}
pub fn small(x: i64) -> i64 {{ return wrapping_add(x, 1); }}
"""


def local_bodies(names, fn):
    return [n for n in names if n.startswith(fn + "__pruv_") and n.endswith(("__pruv_body", "__pruv_entry"))]


def objdump():
    """llvm-objdump (or an objdump that prints relocations with -r), next to a Homebrew / distro LLVM when not on PATH"""
    for name in ("llvm-objdump", "objdump"):
        if shutil.which(name):
            return shutil.which(name)
    return None


CALL = re.compile(r"^(callq?|jmpq?|bl|b|b\.\w+|blr|br)$")
RELOC = re.compile(r"^\s+[0-9a-fA-F]+:\s+(R_|ARM64_RELOC|X86_64_RELOC|IMAGE_REL)")
INSN = re.compile(r"^\s*[0-9a-fA-F]+:\s.*?\t(\S+)")


def callers_of(dump, body, fns):
    """Per wrapper in fns: whether its disassembly calls or tail-calls `body`: a call / branch instruction whose
    relocation names it, or whose resolved target is `<body>` (as an ELF assembler prints a call to a local fn in the
    same section). A relocation under any other instruction (an address load) is no call."""
    blocks, cur = {}, None
    for line in dump.splitlines():
        head = re.match(r"^[0-9a-fA-F]+ <(.+)>:$", line)
        if head:
            cur = head.group(1).lstrip("_")
            blocks[cur] = []
        elif cur is not None:
            blocks[cur].append(line)
    # a relocation may carry an addend (`R_X86_64_PLT32 big__pruv_body-0x4` under a `callq`)
    hit = re.compile(r"(?:\s|<)_?" + re.escape(body) + r"(?:[-+]0x[0-9a-fA-F]+)?(?:>|$|\s)")
    out = {}
    for fn in fns:
        mnemonic, found = None, False
        for line in blocks.get(fn, []):
            if RELOC.match(line):
                found |= bool(mnemonic and CALL.match(mnemonic) and hit.search(line))
                continue
            m = INSN.match(line)
            if m:
                mnemonic = m.group(1)
                found |= bool(CALL.match(mnemonic) and hit.search(line))
        out[fn] = found
    return out


def main():
    pruvc = sys.argv[1] if len(sys.argv) > 1 else str(ROOT / "pruvc-rs/target/release/pruvc")
    work = pathlib.Path(sys.argv[2] if len(sys.argv) > 2 else tempfile.mkdtemp(prefix="one_entry_body."))
    work.mkdir(parents=True, exist_ok=True)
    tool = os.path.join(os.path.dirname(pruvc), "pruvc-ir-tool" + (".exe" if platform.system() == "Windows" else ""))
    src = work / "one_body.pruv"
    src.write_text(SRC)
    nm = shutil.which("llvm-nm") or shutil.which("nm")
    problems = []
    # Verified vector reads get a distinct __hostview body. Exercise the two
    # wrappers that actually share the same body here.
    flags = ["--backend", "llvm", "--no-verify"]
    c = subprocess.run([pruvc, str(src), *flags, "-o", str(work / "a.ll")], capture_output=True, text=True)
    ll = (work / "a.ll").read_text() if c.returncode == 0 else ""
    if c.returncode != 0:
        problems.append(f"pruvc --emit ll: {c.stdout}{c.stderr}")
    big_def = [l for l in ll.splitlines() if l.startswith("define") and "@big__pruv_body(" in l]
    if not big_def or not big_def[0].endswith(" alwaysinline {") or " noinline {" in ll:
        problems.append(f"ll output changed: the LTO input must keep the alwaysinline body: {big_def}")
    builds = [("pruvc --emit obj", [pruvc, src, *flags, "--emit", "obj", "-o", work / "a.o"], work / "a.o")]
    if os.path.exists(tool):
        builds.append(("pruvc-ir-tool obj", [tool, "obj", work / "a.ll", "-o", work / "b.o"], work / "b.o"))
    else:
        problems.append(f"no {tool}")
    clang = shutil.which("clang")
    if clang and os.path.exists(tool):
        # the tests/llvm_lto.py non-LTO host path: `pruvc-ir-tool share` then plain `clang -O2 -c`
        sys.path.insert(0, str(ROOT / "tests"))
        import llvm_lto
        os.environ["PRUV_LTO"], os.environ["PRUV_IR_TOOL"] = "off", tool
        link, err = llvm_lto.host_objects("rustc", clang, str(work / "a.ll"), str(ROOT / "pruvc/runtime.c"), str(work), "c")
        if err:
            problems.append(f"llvm_lto non-LTO host_objects: {err}")
        else:
            builds.append(("clang -c (llvm_lto non-LTO)", None, work / "c_gen.o"))
    else:
        problems.append("no clang on PATH for the plain `clang -c` host path")
    if ll and os.path.exists(tool):
        # GAPFIX-14c3 audit: a CRLF copy of the .ll (Windows checkout) is shared like the LF text
        (work / "crlf.ll").write_bytes(ll.replace("\n", "\r\n").encode())
        outs = []
        for name in ("a.ll", "crlf.ll"):
            subprocess.run([tool, "share", str(work / name), "-o", str(work / ("s_" + name))], capture_output=True)
            outs.append((work / ("s_" + name)).read_text() if (work / ("s_" + name)).exists() else "")
        if not outs[0] or outs[0] != outs[1] or " noinline " not in outs[0] + " ":
            problems.append("pruvc-ir-tool share: the CRLF .ll is shared differently from the LF one")
    dump_tool = objdump()
    if dump_tool is None:
        problems.append("no llvm-objdump / objdump on PATH")
    for label, cmd, obj in builds:
        c = subprocess.run([str(x) for x in cmd], capture_output=True, text=True) if cmd else None
        if c is not None and c.returncode != 0:
            problems.append(f"{label}: {c.stdout}{c.stderr}")
            continue
        names = [l.split()[-1].lstrip("_") for l in subprocess.run([nm, obj], capture_output=True, text=True).stdout.splitlines() if l.split()]
        dump = subprocess.run([dump_tool, "-d", "-r", str(obj)], capture_output=True, text=True).stdout if dump_tool else ""
        for fn in ("big", "pick"):
            bodies = local_bodies(names, fn)
            if len(bodies) != 1:
                problems.append(f"{label}: {fn}: want one shared entry body symbol, got {bodies}")
                continue
            calls = callers_of(dump, bodies[0], (f"pruv_abi_{fn}", f"pruv_abi_{fn}__typed"))
            for wrapper, ok in calls.items():
                if dump_tool and not ok:
                    problems.append(f"{label}: {wrapper} does not call the shared body {bodies[0]}")
        if local_bodies(names, "small"):
            problems.append(f"{label}: small body not inlined: {local_bodies(names, 'small')}")
        for fn in ("big", "pick", "small"):
            for s in (f"pruv_abi_{fn}", f"pruv_abi_{fn}__typed"):
                if s not in names:
                    problems.append(f"{label}: missing {s}")
    print("\n".join(problems) or "ok")
    sys.exit(1 if problems else 0)


main()

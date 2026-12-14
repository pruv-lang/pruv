# -*- coding: utf-8 -*-
"""LG-4: cross-language LTO for the llvm backend, shared by the test and benchmark host link paths.

When a clang whose LLVM major equals rustc's LLVM major is found, gen.ll and runtime.c are compiled to ThinLTO bitcode
and the host links with `-C linker-plugin-lto`, clang as the linker driver and a linker whose LTO is that LLVM
(Linux: rustc's own rust-lld; macOS: the system ld64 with that clang's libLTO.dylib, see lto_cc_darwin.sh), so the host can inline the `pruv_abi_*` entries and the runtime helpers across the object boundary.
Otherwise (versions differ, no rust-lld / libLTO, Windows, or PRUV_LTO=off) the caller keeps the plain object path.

Env: PRUV_LTO=off forces the object path; PRUV_LTO_CLANG=PATH names the bitcode clang (still version-checked)."""
import glob, os, platform, re, shutil, subprocess, tempfile

_plan = {}


def _out(cmd):
    try:
        c = subprocess.run(cmd, capture_output=True, text=True, timeout=60)
    except (OSError, subprocess.TimeoutExpired):
        return ""
    return c.stdout if c.returncode == 0 else ""


def rustc_llvm_major(rustc):
    m = re.search(r"^LLVM version: (\d+)", _out([rustc, "-vV"]), re.M)
    return int(m.group(1)) if m else None


def clang_llvm_major(clang):
    """Major of a non-Apple clang (Apple clang numbers its own releases, not LLVM's)."""
    text = _out([clang, "--version"])
    if "Apple" in text:
        return None
    m = re.search(r"clang version (\d+)", text)
    return int(m.group(1)) if m else None


def _clang_candidates(major, default_clang):
    env = os.environ.get("PRUV_LTO_CLANG")
    if env:
        return [env]
    names = [default_clang, shutil.which("clang-%d" % major), shutil.which("clang"),
             "/usr/lib/llvm-%d/bin/clang" % major, "/opt/homebrew/opt/llvm@%d/bin/clang" % major,
             "/opt/homebrew/opt/llvm/bin/clang", "/usr/local/opt/llvm@%d/bin/clang" % major,
             "/usr/local/opt/llvm/bin/clang"]
    return [n for n in names if n and os.path.isfile(n)]


def _rust_lld(rustc):
    """rustc's bundled lld wrapper for the host's linker flavor (gcc-ld/ld.lld or gcc-ld/ld64.lld)."""
    sysroot = _out([rustc, "--print", "sysroot"]).strip()
    host = re.search(r"^host: (\S+)", _out([rustc, "-vV"]), re.M)
    if not sysroot or not host:
        return None
    name = "ld64.lld" if platform.system() == "Darwin" else "ld.lld"
    hits = glob.glob(os.path.join(sysroot, "lib", "rustlib", host.group(1), "bin", "gcc-ld", name))
    return hits[0] if hits else None


def rustc_target_cpu(rustc, native=False):
    """The "target-cpu" rustc puts on its functions (None if unknown)."""
    d = tempfile.mkdtemp(prefix="pruv_lto_cpu_")
    try:
        src = os.path.join(d, "e.rs")
        with open(src, "w") as f:
            f.write("pub fn f() {}\n")
        # With -o - rustc stages stdout.e.*.rcgu.ll in the shared working directory.
        # Concurrent probes can remove each other's IR and cache a missing CPU.
        ir = os.path.join(d, "e.ll")
        try:
            flags = ["-C", "target-cpu=native"] if native else []
            subprocess.run([rustc, *flags, "--crate-type=lib", "--emit=llvm-ir", "-o", ir, src],
                           capture_output=True, check=True, timeout=60)
            with open(ir, encoding="utf-8") as f:
                m = re.search(r'"target-cpu"="([^"]+)"', f.read())
        except (OSError, subprocess.SubprocessError):
            return None
        return m.group(1) if m else None
    finally:
        shutil.rmtree(d, ignore_errors=True)


def plan(rustc, default_clang, native=False):
    """{"clang", "major", "cpu", "lld" (Linux) or "lto_lib" (macOS)} when the LTO path is usable, else {"reason": text}. Cached per (rustc, clang, CPU mode, env)."""
    key = (rustc, default_clang, native, os.environ.get("PRUV_LTO", ""), os.environ.get("PRUV_LTO_CLANG", ""))
    if key in _plan:
        return _plan[key]
    p = None
    if os.environ.get("PRUV_LTO", "").lower() in ("0", "off", "no"):
        p = {"reason": "PRUV_LTO=off"}
    elif os.name == "nt":
        p = {"reason": "Windows: object path"}
    major = None if p else rustc_llvm_major(rustc)
    if not p and major is None:
        p = {"reason": "rustc LLVM version unknown"}
    if not p:
        seen = []
        for c in _clang_candidates(major, default_clang):
            cm = clang_llvm_major(c)
            seen.append("%s=%s" % (c, cm))
            if cm == major:
                p = {"clang": c, "major": major}
                break
        if not p:
            p = {"reason": "no clang with LLVM %d (rustc); saw %s" % (major, ", ".join(seen) or "none")}
    if "clang" in p:
        p = dict(p, cpu=rustc_target_cpu(rustc, native))
    if "clang" in p and platform.system() == "Darwin":
        lib = os.path.join(os.path.dirname(os.path.dirname(os.path.realpath(p["clang"]))), "lib", "libLTO.dylib")
        p = dict(p, lto_lib=lib) if os.path.isfile(lib) else {"reason": "no libLTO.dylib next to " + p["clang"]}
    elif "clang" in p:
        lld = _rust_lld(rustc)
        p = dict(p, lld=lld) if lld else {"reason": "rust-lld (gcc-ld) not found in the rustc sysroot"}
    _plan[key] = p
    return p


def bitcode(clang, src, out, c_flags=(), cpu=None):
    """Compile src (.ll or .c) to ThinLTO bitcode. Returns an error text or None. Match the host CPU mode for runtime.c.
    gen.ll functions carry no "target-cpu" at all; with cpu (plan()["cpu"], rustc's own) each
    definition gets that attribute, else the LTO backend gives them the generic CPU and never inlines them."""
    if cpu and src.endswith(".ll"):
        text = open(src, encoding="utf-8").read()
        tagged = re.sub(r'^(define [^\n]*?)\s*\{\s*$', lambda m: '%s "target-cpu"="%s" {' % (m.group(1), cpu),
                        text, flags=re.M)
        if tagged != text:
            src = out + ".cpu.ll"
            with open(src, "w", encoding="utf-8") as f:
                f.write(tagged)
    cmd = [clang, "-O2", "-flto=thin", "-Wno-override-module"] + list(c_flags) + ["-c", src, "-o", out]
    try:
        c = subprocess.run(cmd, capture_output=True, encoding="utf-8", errors="replace", timeout=300)
    except (OSError, subprocess.TimeoutExpired) as e:
        return "clang -flto (%s): %r" % (os.path.basename(src), e)
    return None if c.returncode == 0 else "clang -flto (%s): %s" % (os.path.basename(src), c.stderr[-1500:])


def link_args(p, objs):
    """rustc arguments that link objs (bitcode) with linker-plugin LTO."""
    if platform.system() == "Darwin":   # system ld64 + the matching libLTO, through the wrapper
        out = ["-C", "linker-plugin-lto",
               "-C", "linker=" + os.path.join(os.path.dirname(os.path.abspath(__file__)), "lto_cc_darwin.sh"),
               "-C", "link-arg=--pruv-cc=" + p["clang"], "-C", "link-arg=--pruv-lto-lib=" + p["lto_lib"]]
    else:
        out = ["-C", "linker-plugin-lto", "-C", "linker=" + p["clang"], "-C", "link-arg=-fuse-ld=" + p["lld"]]
    for o in objs:
        out += ["-C", "link-arg=" + o]
    return out


def ir_tool(compiler=None):
    """pruvc-ir-tool: $PRUV_IR_TOOL, else the one next to the compiler under test (`compiler`, else $PRUVC_RS), else the
    newer of the release / fast-release builds of this checkout; None if absent. So a stale tool of another profile
    is not paired with a newer compiler."""
    env = os.environ.get("PRUV_IR_TOOL")
    if env:
        return env if os.path.isfile(env) else None
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    exe = "pruvc-ir-tool.exe" if platform.system() == "Windows" else "pruvc-ir-tool"
    for c in (compiler, os.environ.get("PRUVC_RS")):
        path = os.path.join(os.path.dirname(os.path.abspath(c)), exe) if c else None
        if path and os.path.isfile(path):
            return path
    # no compiler named (a bench run.py's host_objects): the newest build of this checkout, the one just compiled
    built = [p for p in (os.path.join(root, "pruvc-rs", "target", prof, exe) for prof in ("release", "fast-release"))
             if os.path.isfile(p)]
    return max(built, key=os.path.getmtime) if built else None


def share_entry_bodies(tool, llvm_path, out_path):
    """LGD5-S1: `pruvc-ir-tool share` (one noinline entry body for a raw + `__typed` pair); error text or None"""
    if tool is None:
        return "pruvc-ir-tool not found (build pruvc-rs or set PRUV_IR_TOOL): the non-LTO host object needs `share`"
    try:
        c = subprocess.run([tool, "share", llvm_path, "-o", out_path], capture_output=True, encoding="utf-8", errors="replace")
    except OSError as e:
        return "pruvc-ir-tool share (gen.ll): cannot execute %s: %s" % (tool, e)
    return None if c.returncode == 0 else "pruvc-ir-tool share (gen.ll): " + c.stderr[-1500:]


def host_objects(rustc, clang, llvm_path, runtime_c, workdir, stem, native=False):
    """Build ThinLTO bitcode when supported, or native objects. Return (rustc link args, error or None)."""
    llvm_path = os.fspath(llvm_path)
    gen_o = os.path.join(workdir, stem + "_gen.o")
    rt_o = os.path.join(workdir, stem + "_rt.o")
    lto = plan(rustc, clang, native)
    cpu = "-mcpu=native" if platform.machine().lower() in ("arm64", "aarch64") else "-march=native"
    flags = [cpu] if native else []
    if "clang" in lto:
        err = (bitcode(lto["clang"], llvm_path, gen_o, cpu=lto.get("cpu")) or
               bitcode(lto["clang"], runtime_c, rt_o, [*flags, "-std=c11", "-DPRUV_RUST_ALLOCATOR"]))
        return ([], err) if err else (link_args(lto, [gen_o, rt_o]), None)
    # LGD5-S1 (GAPFIX-14c3): no LTO across the host boundary, so the raw and `__typed` entries share one entry body
    # (`pruvc-ir-tool share`, the `--emit obj` rewrite as text) instead of each inlining its own copy
    shared = os.path.join(workdir, stem + "_gen_shared.ll")
    err = share_entry_bodies(ir_tool(), llvm_path, shared)
    if err:
        return [], err
    c = subprocess.run([clang, "-O2", *flags, "-Wno-override-module", "-c", shared, "-o", gen_o],
                       capture_output=True, encoding="utf-8", errors="replace")
    if c.returncode != 0:
        return [], "clang (gen.ll): " + c.stderr[-1500:]
    c = subprocess.run([clang, "-O2", *flags, "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
                        runtime_c, "-o", rt_o],
                       capture_output=True, encoding="utf-8", errors="replace")
    if c.returncode != 0:
        return [], "clang (runtime.c): " + c.stderr[-1500:]
    return ["-C", "link-arg=" + gen_o, "-C", "link-arg=" + rt_o], None


def bench_link_args(clang, llvm_path, runtime_c, stem="gen", rustc=None, native=False):
    """The rs/llvm host link for a bench/l3 run.py: gen.ll and runtime.c become objects next to llvm_path through
    host_objects (ThinLTO when plan() allows it), so the host inlines the `pruv_abi_*` entries like it does for the
    hand Rust. Returns the rustc link arguments; raises RuntimeError when clang fails. rustc defaults to the compiler
    the harness uses ($RUSTC, else rustc on PATH), so hand and Pruv share one opt level and target CPU. Pass native=True only with rustc -C target-cpu=native."""
    llvm_path = os.fspath(llvm_path)
    rustc = rustc or os.environ.get("RUSTC") or shutil.which("rustc") or os.path.expanduser("~/.cargo/bin/rustc")
    args, err = host_objects(rustc, os.fspath(clang), llvm_path, os.fspath(runtime_c), os.path.dirname(llvm_path), stem, native)
    if err:
        raise RuntimeError(err)
    return args

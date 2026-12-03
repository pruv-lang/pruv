"""Saved expected outputs (golden files) for the rs-only test tools.

Since bundle PF the Python compiler (pruvc/) is frozen and no test compares Python output with Rust output any more.
The tools that used to do that (tests/diff_*.py, ...) now compare the Rust compiler's output with a golden file that
was produced by the Rust compiler and checked once against the frozen Python compiler when it was captured.

Golden file format (UTF-8 text, LF, sorted, one line per BUCKET of cases so the file stays small):

    # golden <name>: <free text describing the inputs>
    <bucket>\t<tally>\t<member>=<digest>\t<member>=<digest>...

  A case key is "<group>|<input>|<mode>" (paths relative to the repo, "/"; the tool may append a "#dupN"/"~N" suffix).
  bucket   "<group>|<input>" with a generated-variant index removed from <input> ("x.pruv#17" -> "x.pruv",
           "fuzz:41:300" -> "fuzz:41"); all modes and variants of one input share one line.
  member   the rest of the key: "<mode>" or "<index>/<mode>".
  digest   first 12 hex digits of sha256 of the normalized output text (see normalize()).
  tally    small human-readable sample of the cases in the bucket, e.g. "4 cases: ok 3, error 1"; it is not compared,
           it only makes diffs readable. The per-case summaries are printed by the tools on a mismatch.

Usage in a tool:

    import golden
    golden.add_args(ap)                                   # --golden PATH, --update-golden, --prune-golden
    g = golden.Golden.from_args(args, default_path, "diff_rust: Rust source per (input, mode)")
    g.expect_fuzz(args.seeds, args.fuzz_count)            # optional: (seed, index) inputs that must produce a case
    g.check(key, text, summary)                           # once per case
    ok = g.finish()                                       # prints the report; writes the file with --update-golden

Rules
  - Check mode (default): a case whose digest differs from the file, or a case missing from the file, is a failure.
    Keys in the file that this run did not produce are fine (a --quick run produces a subset), except requested
    ones: an input prefix given to expect() / expect_fuzz() (e.g. "fuzz|fuzz:41:3") that produced no case this run
    (a generator exception, a dropped input) is printed as GOLDEN NOT RUN and is a failure, also with --update-golden.
    Saved keys are also required (HW2-2): every saved mode of an input this run produced a case for (a kept input
    that drops one mode), and every saved fixed input (groups fuzz, mutate and input excluded) of a group this run
    produced a case for or that args.only named (a deleted fixed file). A missing required key is GOLDEN NOT RUN
    (check mode). --update-golden REMOVES it only when it is stale: another mode of the same input ran, or the input
    file is gone from the checkout (an input skipped by a build or run error is kept, so the check still fails).
    Off when the tool ran a subset of modes (args.modes, or args.backend other than "both"); with args.only, only the
    groups named in it are required.
    Self-test: python tests/golden.py --self-test
  - --update-golden: rewrite the file with this run's cases (keys not produced by this run are kept, unless
    --prune-golden is also given) and print every CHANGED / NEW / REMOVED key. Exit status is still 0 for these.
  - Normalization removes what depends on the machine: the repo root and temporary directories become <ROOT> and
    <TMP>, in plain, JSON-escaped and backslash forms, and CRLF becomes LF.
"""
import glob
import hashlib
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
GOLDEN_DIR = os.path.join(HERE, "golden")
DIGEST_LEN = 12
VARIANT_RE = re.compile(r"^(.*\.pruv)#(\d+)$|^(fuzz:\d+):(\d+)$")   # mutation / fuzz variant index
SUMMARY_MAX = 80
MAX_SHOWN = 20


def _forms(path):
    """The spellings of one directory path that can appear in compiler output."""
    out = set()
    if not path:
        return out
    path = os.fspath(path)
    for p in (path, os.path.realpath(path)):
        p = p.rstrip("/\\")
        if not p:
            continue
        for q in (p, p.replace("\\", "/"), p.replace("/", "\\")):
            out.add(q)
            out.add(json.dumps(q, ensure_ascii=False)[1:-1])          # JSON-escaped form (\\ for \)
            out.add(json.dumps(json.dumps(q, ensure_ascii=False)[1:-1], ensure_ascii=False)[1:-1])
    return out


_SUBS = {}


def _subs(tmp_dirs):
    """(path spelling, placeholder) pairs, longest first; cached per tmp_dirs (normalize runs once per case)."""
    k = tuple(tmp_dirs)
    s = _SUBS.get(k)
    if s is None:
        import tempfile
        s = [(f, "<TMP>") for d in k for f in _forms(d)]
        s += [(f, "<ROOT>") for f in _forms(ROOT)]
        s += [(f, "<TMP>") for f in _forms(tempfile.gettempdir())]
        # longest first so a temp dir inside the repo (or /private/var vs /var) is replaced as a whole
        s = _SUBS[k] = [x for x in sorted(s, key=lambda x: -len(x[0])) if x[0]]
    return s


def normalize(text, tmp_dirs=()):
    """Machine-independent form of a compiler output text (str or bytes; invalid UTF-8 bytes stay distinct)."""
    if isinstance(text, bytes):
        text = text.decode("utf-8", errors="surrogateescape")
    text = text.replace("\r\n", "\n")
    for f, rep in _subs(tmp_dirs):
        if f in text:
            text = text.replace(f, rep)
    # after the prefix, the rest of a replaced path may still use backslashes on Windows
    text = re.sub(r"(<(?:ROOT|TMP)>)((?:\\\\|\\)[^\s\"'<>|:*?]*)",
                  lambda m: m.group(1) + re.sub(r"\\\\|\\", "/", m.group(2)), text)
    return text


def digest(text, tmp_dirs=(), raw=False):
    """raw=True: hash bytes as they are (program output whose bytes and line endings matter), no normalization."""
    if raw:
        data = text if isinstance(text, bytes) else text.encode("utf-8", errors="surrogateescape")
    else:
        data = normalize(text, tmp_dirs).encode("utf-8", errors="surrogateescape")
    return hashlib.sha256(data).hexdigest()[:DIGEST_LEN]


def _clean(s, limit):
    s = re.sub(r"[\t\r\n]+", " ", str(s)).strip()
    return s[:limit]


def add_args(ap):
    ap.add_argument("--golden", default=None, metavar="PATH",
                    help="golden file (default: the tool's file under tests/golden/)")
    ap.add_argument("--update-golden", action="store_true",
                    help="rewrite the golden file from this run's Rust output and print the differences")
    ap.add_argument("--prune-golden", action="store_true",
                    help="with --update-golden: also drop keys this run did not produce")
    return ap


def split_key(key):
    """case key -> (bucket, member); see the module docstring."""
    parts = key.split("|", 2)
    if len(parts) < 3:
        return key, ""
    group, inp, mode = parts
    m = VARIANT_RE.match(inp)
    if m:
        base, idx = (m.group(1), m.group(2)) if m.group(1) else (m.group(3), m.group(4))
        return "%s|%s" % (group, base), "%s/%s" % (idx, mode)
    return "%s|%s" % (group, inp), mode


def join_key(bucket, member):
    if not member:
        return bucket
    group, inp = bucket.split("|", 1)
    idx, sep, mode = member.partition("/")
    if sep and idx.isdigit():
        inp = "%s:%s" % (inp, idx) if inp.startswith("fuzz:") else "%s#%s" % (inp, idx)
        member = mode
    return "%s|%s|%s" % (group, inp, member)


def _member_order(m):
    idx, sep, mode = m.partition("/")
    return (0, int(idx), mode) if sep and idx.isdigit() else (1, 0, m)


def tally(summaries, limit=4):
    """'N cases: ok 3, error parse/syntax 1' (the first word, or the first two for errors, of each summary)."""
    c = {}
    for s in summaries:
        w = s.split()
        t = " ".join(w[:2]) if w[:1] == ["error"] else (w[0] if w else "?")
        c[t] = c.get(t, 0) + 1
    top = sorted(c.items(), key=lambda kv: (-kv[1], kv[0]))
    txt = ", ".join("%s %d" % kv for kv in top[:limit]) + (", ..." if len(top) > limit else "")
    n = len(summaries)
    return _clean("%d case%s: %s" % (n, "" if n == 1 else "s", txt), SUMMARY_MAX)


def read(path):
    """-> (header line or None, {key: (digest, summary)}, {bucket: tally})"""
    header, rows, tallies = None, {}, {}
    if not os.path.isfile(path):
        return header, rows, tallies
    with open(path, encoding="utf-8") as fh:
        for ln in fh:
            ln = ln.rstrip("\n")
            if not ln:
                continue
            if ln.startswith("#"):
                header = header or ln
                continue
            parts = ln.split("\t")
            if len(parts) < 3:
                raise ValueError("%s: bad golden line %r" % (path, ln[:100]))
            bucket = parts[0]
            tallies[bucket] = parts[1]
            for tok in parts[2:]:
                member, eq, dg = tok.rpartition("=")
                if not eq:
                    raise ValueError("%s: bad golden entry %r" % (path, tok[:100]))
                rows[join_key(bucket, member)] = (dg, "")
    return header, rows, tallies


class Golden:
    def __init__(self, path, name, description, update=False, prune=False, tmp_dirs=()):
        self.path = path
        self.name = name
        self.description = description
        self.update = update
        self.prune = prune
        self.tmp_dirs = list(tmp_dirs)
        _, self.saved, self.tallies = read(path)
        self.seen = {}
        self.mismatch = []   # (key, saved (digest, summary), new (digest, summary))
        self.missing = []    # (key, new)
        self.expected = []   # input prefixes "<group>|<input>" that must produce at least one case
        self.complete = True       # every mode of a run input / every fixed input of a run group is required
        self.only_groups = None    # with --only: the groups that may be required (None = every group that ran)
        self.mode_ok = None        # optional mode filter: saved keys whose mode fails it are not this run's to check
        self.planned = set()       # "<group>|<input>" the tool tried this run: a missing key of one is a failure, never stale

    @classmethod
    def from_args(cls, args, default_name, description, tmp_dirs=()):
        path = args.golden or os.path.join(GOLDEN_DIR, default_name)
        g = cls(path, os.path.basename(path), description, args.update_golden, args.prune_golden, tmp_dirs)
        g.complete = not getattr(args, "modes", None) and getattr(args, "backend", "both") in (None, "both")
        only = getattr(args, "only", None)
        if isinstance(only, str):
            g.only_groups = set(t.strip() for t in only.split(",") if t.strip())
        return g

    def expect(self, prefix):
        """Require at least one case whose key starts with prefix + "|" (prefix = "<group>|<input>")."""
        self.expected.append(_clean(prefix, 1000))

    def expect_fuzz(self, seeds, count, group="fuzz"):
        """Require a case for every requested fuzzer (seed, index): the input name is "fuzz:<seed>:<index>"."""
        for seed in seeds:
            for idx in range(count):
                self.expect("%s|fuzz:%s:%d" % (group, seed, idx))

    def not_run(self):
        """Expected input prefixes that produced no case this run."""
        done = set()
        for k in self.seen:
            parts = k.split("|")
            for i in range(1, len(parts)):
                done.add("|".join(parts[:i]))
        return [p for p in self.expected if p not in done]

    def required_unseen(self):
        """Saved keys this run should have produced (module docstring, HW2-2), sorted."""
        if not self.complete:
            return []
        inputs = set(k.rsplit("|", 1)[0] for k in self.seen if k.count("|") >= 2)
        groups = set(k.split("|", 1)[0] for k in self.seen)
        if self.only_groups is not None:
            groups = (groups & self.only_groups) | self.only_groups   # a named group is required even if it gave 0 cases
        groups -= {"input", "fuzz", "mutate"}
        out = []
        for k in self.saved:
            if k in self.seen or k.count("|") < 2:
                continue
            group, inp, mode = k.split("|", 2)
            if self.mode_ok is not None and not self.mode_ok(mode):
                continue
            if "%s|%s" % (group, inp) in inputs or (group in groups and not VARIANT_RE.match(inp)):
                out.append(k)
        return sorted(out)

    def stale(self, key):
        """Is this required-but-unseen key safe to remove: another mode of its input ran ("<input> [<mode>]" names
        count as one input), or its input file is gone from the checkout?"""
        group, inp, _ = key.split("|", 2)
        if "%s|%s" % (group, inp) in self.planned:
            return False
        base = inp.split(" [", 1)[0]
        ran = set()
        for k in self.seen:
            if k.count("|") >= 2:
                g, i, _ = k.split("|", 2)
                ran.add((g, i.split(" [", 1)[0]))
        if (group, base) in ran:
            return True
        for c in (os.path.join(ROOT, base), os.path.join(ROOT, "tests", base)):
            if os.path.exists(c) or glob.glob(glob.escape(c) + ".*"):
                return False
        return True

    def add_tmp(self, d):
        self.tmp_dirs.append(d)

    def check(self, key, text, summary="", raw=False, dg=None):
        """dg: the digest of text when the tool already computed it (text is then not hashed again)."""
        key = _clean(key, 1000)
        new = (dg or digest(text, self.tmp_dirs, raw), _clean(summary, SUMMARY_MAX))
        if key in self.seen and self.seen[key][0] != new[0]:
            # the same key twice in one run with different output: the tool's keys are not unique
            self.mismatch.append((key, self.seen[key], new))
        self.seen[key] = new
        old = self.saved.get(key)
        if old is None:
            self.missing.append((key, new))
            return False
        if old[0] != new[0]:
            self.mismatch.append((key, old, new))
            return False
        return True

    def _write(self, rows):
        os.makedirs(os.path.dirname(self.path) or ".", exist_ok=True)
        lines = ["# golden %s: %s" % (self.name, _clean(self.description, 300))]
        buckets = {}
        for k, v in rows.items():
            b, m = split_key(k)
            buckets.setdefault(b, {})[m] = v
        for b in sorted(buckets):
            mem = buckets[b]
            fresh = [s for s in (v[1] for v in mem.values()) if s]
            t = tally(fresh) if len(fresh) == len(mem) else self.tallies.get(b) or tally(fresh)
            lines.append("\t".join([b, t] + ["%s=%s" % (m, mem[m][0]) for m in sorted(mem, key=_member_order)]))
        with open(self.path, "w", encoding="utf-8", newline="\n") as fh:
            fh.write("\n".join(lines) + "\n")

    def finish(self, out=None):
        """Print the report; with --update-golden write the file. -> True when the run matches (or was updated)."""
        out = out or sys.stdout
        try:
            rel = os.path.relpath(self.path, ROOT).replace(os.sep, "/")
        except ValueError:   # Windows: the file is on another drive than the checkout
            rel = os.path.abspath(self.path)
        not_run = self.not_run()
        for p in not_run[:MAX_SHOWN]:
            out.write("GOLDEN NOT RUN %s: requested but produced no case (generator exception or dropped input)\n" % p)
        unseen = self.required_unseen()
        if self.update:
            rows = dict(self.saved)
            removed = [k for k in unseen if self.stale(k)]
            if self.prune:
                removed = sorted(k for k in rows if k not in self.seen)
            for k in removed:
                del rows[k]
            rows.update(self.seen)
            changed = sorted(set((k, o, n) for k, o, n in self.mismatch))
            for k, o, n in changed:
                out.write("CHANGED %s: %s (%s) -> %s (%s)\n" % (k, o[0], o[1], n[0], n[1]))
            for k, n in sorted(self.missing):
                out.write("NEW %s: %s (%s)\n" % (k, n[0], n[1]))
            for k in removed:
                out.write("REMOVED %s: %s (%s)\n" % (k, self.saved[k][0], self.saved[k][1]))
            self._write(rows)
            out.write("golden %s updated: %d cases this run, %d changed, %d new, %d removed, %d total\n" % (
                rel, len(self.seen), len(changed), len(self.missing), len(removed), len(rows)))
            if not_run:
                out.write("golden %s: %d requested inputs not run\n" % (rel, len(not_run)))
            return not not_run
        for k, o, n in self.mismatch[:MAX_SHOWN]:
            out.write("GOLDEN MISMATCH %s: saved %s (%s), now %s (%s)\n" % (k, o[0], o[1], n[0], n[1]))
        for k, n in self.missing[:MAX_SHOWN]:
            out.write("GOLDEN MISSING %s: now %s (%s)\n" % (k, n[0], n[1]))
        for k in unseen[:MAX_SHOWN]:
            out.write("GOLDEN NOT RUN %s: saved, but this run did not produce it (dropped mode or fixed input)\n" % k)
        bad = len(self.mismatch) + len(self.missing)
        out.write("golden %s: %d cases checked, %d match, %d mismatch, %d missing, %d requested inputs not run, "
                  "%d saved keys not run\n" % (rel, len(self.seen), len(self.seen) - bad, len(self.mismatch),
                                               len(self.missing), len(not_run), len(unseen)))
        if bad or unseen:
            out.write("  if the change is intended: rerun with --update-golden (prints every changed key) and commit "
                      "the file; to see the output use the tool's --save-dir\n")
        return bad == 0 and not not_run and not unseen


def self_test():
    """A kept input that drops one mode, and a deleted fixed file, must fail the check (HW2-2)."""
    import io
    import tempfile
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, "g.txt")
        with open(p, "w") as fh:
            fh.write("# golden g.txt: t\n"
                     "grp|a.pruv\t2 cases\tVT=%s\tvt=%s\n"
                     "grp|b.pruv\t1 case\tVT=%s\n"
                     "fuzz|fuzz:41\t1 case\t7/VT=%s\n" % ((digest("x"),) * 4))
        results = []
        for drop in (None, "grp|a.pruv|vt", "grp|b.pruv|VT"):
            g = Golden(p, "g.txt", "t")
            for k in ("grp|a.pruv|VT", "grp|a.pruv|vt", "grp|b.pruv|VT"):
                if k != drop:
                    g.check(k, "x")
            results.append(g.finish(io.StringIO()))
        g = Golden(p, "g.txt", "t")
        g.only_groups = {"grp"}   # --only grp, but the group gave no case at all
        results.append(g.finish(io.StringIO()))
        g = Golden(p, "g.txt", "t")   # a mode filter that excludes vt: the missing vt key is not this run's
        g.mode_ok = lambda m: m != "vt"
        for k in ("grp|a.pruv|VT", "grp|b.pruv|VT"):
            g.check(k, "x")
        results.append(g.finish(io.StringIO()))
        g = Golden(p, "g.txt", "t", update=True)   # an input that was tried but gave no case is not stale
        g.planned.add("grp|zz_gone.pruv")
        results.append(g.stale("grp|zz_gone.pruv|VT"))
    ok = results == [True, False, False, False, True, False]
    print("golden self-test: %s (full run, dropped mode, dropped fixed file, empty --only group, mode filter, "
          "tried input not stale -> %s)" % ("PASS" if ok else "FAIL", results))
    return 0 if ok else 1


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        sys.exit(self_test())
    print("usage: python tests/golden.py --self-test")
    sys.exit(2)

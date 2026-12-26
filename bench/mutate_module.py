"""Mutation test of one Pruv module that comes with its own output-comparison tests.

For every mutant (bench/mutate.py OPS, SKIP and mutants(), minus changes that only touch contracts or comments):
(1) does the verifier reject it, and with which code?  (2) does the comparison test fail on the same code built
without verification?

usage: mutate_module.py OUT.json --src DIR --file F.pruv [--file G.pruv] --verify CMD --build CMD --test CMD
         [--jobs N] [--verify-timeout S] [--test-timeout S] [--baseline-runs N] [--list]

DIR is a template folder (sources plus whatever the commands need); each worker runs in its own copy of it, so the
commands use paths relative to it. --verify must print pruvc's JSON errors on stdout. --build compiles without
verification. --test exits 0 when the outputs match. The unmodified module must pass all three first."""
import argparse, json, os, queue, shutil, signal, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "inference"))
from mutate_infer import UNDECIDED_CODES, load_mutants

CLAUSES = ("requires", "ensures", "invariant", "decreases")


def spec_mask(text):
    """Offsets that belong to a comment, a contract clause or an assert: changing them does not change the program."""
    mask, i, n, clause, depth = set(), 0, len(text), None, 0
    while i < n:
        c = text[i]
        start = i
        if text.startswith("//", i):
            i = text.find("\n", i)
            i = n if i < 0 else i
            mask.update(range(start, i))
            continue
        if c in "\"'":
            i += 1
            while i < n and text[i] != c:
                i += 2 if text[i] == "\\" else 1
            i += 1
        elif c.isalpha() or c == "_":
            while i < n and (text[i].isalnum() or text[i] == "_"):
                i += 1
            word = text[start:i]
            if clause != "assert" and (word in CLAUSES or word == "assert"):
                clause, depth = word, 0
        else:
            i += 1
            if clause:
                if c in "([":
                    depth += 1
                elif c in ")]":
                    depth -= 1
                elif depth == 0 and c == ("{" if clause != "assert" else ";"):
                    clause = None
                    continue
        if clause:
            mask.update(range(start, i))
    return mask


def module_mutants(name, text, mutants):
    mask, lines, seen = spec_mask(text), text.split("\n"), set()
    offsets = [0]
    for line in lines:
        offsets.append(offsets[-1] + len(line) + 1)
    for ln, old, new, mutated in mutants(text):
        before, after = lines[ln - 1], mutated.split("\n")[ln - 1]
        col = next((k for k, (a, b) in enumerate(zip(before, after)) if a != b), min(len(before), len(after)))
        if offsets[ln - 1] + col in mask or mutated in seen:
            continue
        seen.add(mutated)
        yield {"file": name, "line": ln, "col": col + 1, "from": old, "to": new, "text": mutated}


def run(cmd, cwd, timeout):
    """(exit code or None on timeout, stdout, stderr); the whole process group is killed on timeout."""
    p = subprocess.Popen(cmd, shell=True, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                         text=True, errors="replace", start_new_session=True)
    try:
        out, err = p.communicate(timeout=timeout)
        return p.returncode, out, err
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL)
        out, err = p.communicate()
        return None, out, err


def verdict(rc, stdout):
    errs = []
    for line in stdout.splitlines():
        if line.startswith("{"):
            try:
                errs.append(json.loads(line))
            except ValueError:
                pass
    if rc == 0:
        return "accepted", None
    if rc is None:
        return "undecided", {"code": "wall_clock_timeout"}
    real = [e for e in errs if e.get("code") not in UNDECIDED_CODES]
    if not errs or any(e.get("stage") == "internal" for e in errs):
        return "crash", errs[0] if errs else None
    if not real:
        return "undecided", errs[0]
    # a parser or type error is not a proof rejection
    if real[0].get("stage") != "verify":
        return "invalid", real[0]
    return "rejected", real[0]


def check_test(args, work):
    rc, out, err = run(args.build, work, args.verify_timeout)
    if rc != 0:
        return "not_compilable", (out + err)[-600:]
    rc, out, err = run(args.test, work, args.test_timeout)
    if rc == 0:
        return "pass", ""
    return "hang" if rc is None else "fail", (out + err)[-600:]


def main():
    cli = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    cli.add_argument("out")
    cli.add_argument("--src", required=True)
    cli.add_argument("--file", action="append", required=True)
    for name in ("verify", "build", "test"):
        cli.add_argument("--" + name, required=True)
    cli.add_argument("--jobs", type=int, default=4)
    cli.add_argument("--verify-timeout", type=float, default=600)
    cli.add_argument("--test-timeout", type=float, default=120)
    cli.add_argument("--baseline-runs", type=int, default=3)
    cli.add_argument("--list", action="store_true", help="write the mutants without running them")
    args = cli.parse_args()

    mutants = load_mutants()
    originals = {f: open(os.path.join(args.src, f), encoding="utf-8").read() for f in args.file}
    jobs = [m for f, t in originals.items() for m in module_mutants(f, t, mutants)]
    print("mutants:", len(jobs), flush=True)
    if args.list:
        json.dump([{k: v for k, v in m.items() if k != "text"} for m in jobs], open(args.out, "w"), indent=1)
        return

    root = tempfile.mkdtemp(prefix="mutmod_", dir=os.path.dirname(os.path.abspath(args.out)))
    free = queue.Queue()
    for k in range(args.jobs):
        work = os.path.join(root, "w%d" % k)
        shutil.copytree(args.src, work, symlinks=True)
        free.put(work)

    work = free.get()
    for _ in range(args.baseline_runs):
        rc, out, err = run(args.verify, work, args.verify_timeout)
        if rc != 0:
            sys.exit("baseline: verify failed\n" + out[-2000:] + err[-2000:])
        status, tail = check_test(args, work)
        if status != "pass":
            sys.exit("baseline: %s\n%s" % (status, tail))
    free.put(work)
    print("baseline ok", flush=True)

    def one(job):
        work = free.get()
        try:
            for f, t in originals.items():
                open(os.path.join(work, f), "w", encoding="utf-8").write(job["text"] if f == job["file"] else t)
            t0 = time.time()
            rc, out, _ = run(args.verify, work, args.verify_timeout)
            proof, err = verdict(rc, out)
            res = {k: v for k, v in job.items() if k != "text"}
            res.update(proof=proof, code=err and err.get("code"), error_line=err and err.get("line"),
                       message=err and str(err.get("msg") or err.get("message"))[:300],
                       verify_s=round(time.time() - t0, 1), test=None)
            if proof != "invalid":
                res["test"], res["test_tail"] = check_test(args, work)
                if res["test"] in ("fail", "hang"):
                    # a failure that does not repeat is not a catch
                    again, _ = check_test(args, work)
                    if again == "pass":
                        res["test"] = "flaky"
            return res
        finally:
            free.put(work)

    results = []
    with ThreadPoolExecutor(args.jobs) as ex:
        for res in ex.map(one, jobs):
            results.append(res)
            print(len(results), "/", len(jobs), res["file"], res["line"], res["proof"], res["code"], res["test"], flush=True)
            json.dump(results, open(args.out, "w"), indent=1)

    # the unmodified module must still pass after the run
    work = free.get()
    for f, t in originals.items():
        open(os.path.join(work, f), "w", encoding="utf-8").write(t)
    status, tail = check_test(args, work)
    print("baseline after:", status, flush=True)
    shutil.rmtree(root)
    if status != "pass":
        sys.exit(tail)


if __name__ == "__main__":
    main()

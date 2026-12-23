"""Compare a prebuilt order example with Node and optionally Electron."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
import corpus

HERE = Path(__file__).resolve().parent
PINS = HERE / "versions.json"
ORDER = HERE.parent / "target/release/examples" / ("order.exe" if os.name == "nt" else "order")


def save(path, data):
    path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf8")


def prepare(directory, bucket, values, order):
    # Stream the combined sweep to avoid keeping millions of Python strings.
    source = directory / "input.json"
    with source.open("w", encoding="utf8") as out:
        out.write("[")
        for i, value in enumerate(values):
            if i:
                out.write(",")
            out.write(json.dumps(value, ensure_ascii=False))
        out.write("]")
    with source.open("rb") as inp, (directory / "order.jsonl").open("wb") as out:
        subprocess.run([order, bucket], stdin=inp, stdout=out, check=True)


def run(args, report, directory):
    commands = {"node": [args.node, HERE / "check.mjs"]}
    if args.electron:
        # Hosted Linux runners lack a configured SUID sandbox helper.
        sandbox = ["--no-sandbox"] if sys.platform.startswith("linux") else []
        commands["electron"] = [args.electron, *sandbox, HERE / "electron_main.mjs"]
    pins = json.loads(PINS.read_text(encoding="utf8"))
    env = dict(os.environ, LANG="en_US.UTF-8", LC_ALL="en_US.UTF-8")
    env.pop("ELECTRON_RUN_AS_NODE", None)
    buckets = {"fixed": corpus.fixed, "generated": corpus.generated}
    if args.sweep:
        buckets["sweep"] = corpus.sweep
    if args.record_versions and not (args.sweep or args.mutants):
        buckets = {}
    for bucket in ["versions", *buckets]:
        if bucket != "versions":
            prepare(directory, bucket, buckets[bucket](), args.order)
        for runtime, cmd in commands.items():
            output = directory / (runtime + ".json")
            output.unlink(missing_ok=True)
            proc = subprocess.run([*cmd, directory, bucket,
                                   "mutants" if args.mutants else "normal"], env=env)
            if not output.exists():
                raise RuntimeError(f"{runtime} produced no report for {bucket} ({proc.returncode})")
            data = json.loads(output.read_text(encoding="utf8"))
            versions = data["versions"]
            if data["runtime"] != runtime or runtime not in versions:
                raise RuntimeError(f"Unexpected runtime for {runtime}")
            if bucket == "versions":
                report[runtime] = data
                if args.record_versions:
                    keys = ("node", "electron", "chrome", "icu", "cldr", "unicode", "v8")
                    pins[runtime] = {k: versions[k] for k in keys if k in versions}
                if not pins[runtime].get(runtime):
                    raise ValueError(f"Missing {runtime} pin")
                for key, expected in pins[runtime].items():
                    if versions.get(key) != expected:
                        raise ValueError(f"{runtime} {key}: expected {expected}, got {versions.get(key)}")
                proc.check_returncode()
                continue
            if versions != report[runtime]["versions"] or len(data["checks"]) != 4:
                raise ValueError(f"Inconsistent {runtime} report")
            for check in data["checks"]:
                print(runtime, bucket, "numeric", check["numeric"], "base", check["base"], "ko moved",
                      check["locales"]["ko"]["positions"], "/", check["strings"],
                      "PASS" if check["ok"] else "FAIL", flush=True)
                report[runtime]["checks"].append(check)
            expected_exit = 0 if all(c["ok"] for c in data["checks"]) else 1
            if proc.returncode != expected_exit:
                raise RuntimeError(f"Unexpected {runtime} exit {proc.returncode}")
        if bucket == "versions" and args.record_versions:
            save(PINS, pins)
    return all(c["ok"] for runtime in commands for c in report[runtime]["checks"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--node", default="node")
    parser.add_argument("--electron", metavar="PATH")
    parser.add_argument("--order", type=Path, default=ORDER)
    parser.add_argument("--sweep", action="store_true")
    parser.add_argument("--mutants", action="store_true")
    parser.add_argument("--record-versions", action="store_true",
                        help="refresh pins only, or refresh before --sweep/--mutants")
    args = parser.parse_args()
    report = {"ok": False}
    try:
        with tempfile.TemporaryDirectory(prefix="pruv-collate-", dir=Path.cwd()) as tmp:
            report["ok"] = run(args, report, Path(tmp))
    except (OSError, ValueError, RuntimeError, subprocess.CalledProcessError) as error:
        report["error"] = str(error)
        print(error, file=sys.stderr)
    finally:
        save(Path("comparison.json"), report)
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())

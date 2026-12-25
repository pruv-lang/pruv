"""Start the jobs of a finished workflow run again that never got a runner. A job that ran and failed is left alone.

usage: rerun_lost_jobs.py OWNER/REPO RUN_ID [--dry-run]        (needs the gh CLI and, to rerun, actions: write)

GitHub cancels a job when no hosted runner picks it up; such a job has no runner, no steps and a "not acquired by
Runner" annotation. A run that a person or a newer push cancelled is not started again.
"""
import json
import subprocess
import sys
from urllib.parse import quote

MAX_ATTEMPTS = 5
LOST = "was not acquired by Runner"
ROLLUP = "ubuntu-24.04"  # reports the other jobs, so it fails whenever one of them did not run; it reruns with them


def api(path, *extra):
    out = subprocess.run(["gh", "api", *extra, path], check=True, stdout=subprocess.PIPE).stdout
    return json.loads(out) if out.strip() else None


def is_lost(repo, job):
    if job["runner_id"] or job["steps"]:
        return False
    return any(LOST in (a["message"] or "") for a in api(f"repos/{repo}/check-runs/{job['id']}/annotations"))


def main(repo, run_id, dry_run):
    run = api(f"repos/{repo}/actions/runs/{run_id}")
    attempt = run["run_attempt"]
    pages = api(f"repos/{repo}/actions/runs/{run_id}/jobs?per_page=100", "--paginate", "--slurp")
    bad = [j for p in pages for j in p["jobs"] if j["conclusion"] not in ("success", "skipped", "neutral")]
    lost = [j for j in bad if is_lost(repo, j)]
    other = [j for j in bad if j not in lost and j["name"] != ROLLUP]
    print(f"attempt {attempt}: no runner {[j['name'] for j in lost]}, other failures {[j['name'] for j in other]}")
    if other:
        # The Linux result needs a new commit anyway; a partial rerun must not be able to turn it green.
        lost = [j for j in lost if j["name"] != ROLLUP and not j["name"].startswith("linux / ")]
    if not lost:
        return
    if any(j["conclusion"] == "cancelled" for j in other):
        print("the run was cancelled")
        return
    newer = api(f"repos/{repo}/actions/workflows/{run['workflow_id']}/runs"
                f"?branch={quote(run['head_branch'], safe='')}&event={run['event']}&per_page=20")["workflow_runs"]
    if any(r["run_number"] > run["run_number"] and r["head_repository"]["id"] == run["head_repository"]["id"]
           for r in newer):
        print("a newer run exists")
        return
    if attempt >= MAX_ATTEMPTS:
        print(f"giving up after {attempt} attempts")
        return
    # "rerun-failed-jobs" would repeat real failures too. Next to one, start a single lost job (GitHub accepts one
    # rerun of a run at a time); the end of that attempt starts this script again for the next one.
    path = f"runs/{run_id}/rerun-failed-jobs" if not other else f"jobs/{lost[0]['id']}/rerun"
    print("POST", path)
    if not dry_run:
        api(f"repos/{repo}/actions/{path}", "--method", "POST")


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if a != "--dry-run"]
    if len(args) != 2:
        sys.exit(__doc__)
    main(*args, "--dry-run" in sys.argv)

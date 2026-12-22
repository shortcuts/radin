"""Compare two radin binaries on a repo with a backlog: time, git processes, identical output.

usage: python3 scripts/bench-cli.py <old-radin> <new-radin> <repo> [verb line]...
@T in a verb line is a pending task id. Each run works on a fresh copy, under a temp HOME.
"""

import subprocess as s, time, re, os, json, shutil, sys, tempfile, atexit

old, new, src = (os.path.abspath(p) for p in sys.argv[1:4])
B = tempfile.mkdtemp(prefix="radin-bench-")
seed = B + "/seed"
run = B + "/run/repo"
atexit.register(shutil.rmtree, B, ignore_errors=True)
s.run(["git", "clone", "-q", "--no-hardlinks", src, seed], check=True)
shutil.copytree(src + "/.radin", seed + "/.radin")
for d in ("/home/.radin", "/bin"):
    os.makedirs(B + d)
git = shutil.which("git")
open(B + "/bin/git", "w").write(f'#!/bin/sh\necho x >> {B}/git.log\nexec {git} "$@"\n')
os.chmod(B + "/bin/git", 0o755)
T = [
    json.loads(l)["id"]
    for l in open(seed + "/.radin/state/BACKLOG_STEPS.json")
    if json.loads(l)["status"] == "pending"
][5]
cmds = sys.argv[4:] or [
    "state lane-cap",
    "state steps-list",
    "state task-lane @T",
    "state lanes-show",
    "state lanes-view",
    "state deps-check @T",
    "state trace @T",
    "state report",
    "state unlanded",
    "state gate-map",
    "state leftovers",
    "state lane-next",
    "state step",
    "backlog list",
    "backlog show",
    "backlog field @T TASK_BODY",
    "scope HEAD~1..HEAD",
    "scope --specs HEAD~1..HEAD",
]
env = dict(os.environ, HOME=B + "/home")
for c in cmds:
    out = []
    cell = ""
    for exe in (old, new):
        best = 9e9
        for i in range(2 if "--specs" in c else 3):
            shutil.rmtree(B + "/run", ignore_errors=True)
            os.makedirs(B + "/run")
            s.run(["cp", "-Rc", seed, run], check=True)
            log = B + "/git.log"
            open(log, "w").close()
            e = dict(env)
            if i == 0:
                e["PATH"] = B + "/bin:" + env["PATH"]
            t = time.time()
            r = s.run(
                [exe, *c.replace("@T", T).split()],
                cwd=run,
                env=e,
                capture_output=True,
                text=True,
                stdin=s.DEVNULL,
            )
            d = time.time() - t
            if i == 0:
                g = len(open(log).readlines())
            else:
                best = min(best, d)
        out.append(
            re.sub(
                r"\d{4}-\d\d-\d\dT[\d:]+Z|\b[0-9a-f]{12}\b",
                "X",
                r.stdout + r.stderr + str(r.returncode),
            )
        )
        cell += f"{best * 1000:8.0f} ms {g:5} git "
        out.append(best)
    same = "same" if out[0] == out[2] else "DIFF"
    print(f"{cell} {out[1] / out[3]:6.1f}x {same}  {c}", flush=True)
    if same == "DIFF":
        a, b = out[0].splitlines(), out[2].splitlines()
        print("   -", [x[:150] for x in a if x not in b][:4])
        print("   +", [x[:150] for x in b if x not in a][:4])

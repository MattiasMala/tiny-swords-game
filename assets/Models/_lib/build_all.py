"""Rebuild every model (or those whose path contains a filter) headless, in parallel, and
check each exported .glb against the game budgets (report: Models/budget.md).

Runs with any Python 3, e.g. Blender's bundled one:

    "C:/Program Files/Blender Foundation/Blender 5.3/5.3/python/bin/python.exe" assets/Models/_lib/build_all.py
    ... build_all.py Buildings/House Props/barrel      # only matching models

Team-coloured scripts (family="core"/"extra") are built in all five colours.
Removes Blender's .blend1 backups and __pycache__ folders afterwards.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

MODELS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
COLORS = ("Blue", "Black", "Purple", "Red", "Yellow")
DEFAULT_BLENDER = r"C:/Program Files/Blender Foundation/Blender 5.3/blender.exe"


def find_scripts(filters):
    for root, dirs, files in os.walk(MODELS):
        dirs[:] = sorted(d for d in dirs if not d.startswith(("_", ".")))
        if "build.py" in files:
            path = os.path.join(root, "build.py")
            rel = os.path.relpath(path, MODELS).replace("\\", "/")
            if not filters or any(f in rel for f in filters):
                yield path, rel


def colours_for(path):
    with open(path, encoding="utf-8") as fh:
        src = fh.read()
    return COLORS if re.search(r"family\s*=\s*[\"'](core|extra)[\"']", src) else ("Blue",)


# Game budgets for the exported .glb (triangles include the baked outline hull; draws = mesh
# primitives = materials actually used). First matching pattern wins. Rationale (Bevy/WebGL2):
# a view holds ~40 buildings and a few hundred props; keep the frame under ~1M triangles and a
# few hundred draw calls even before instancing.
BUDGETS = [
    (r"Buildings/Castle/", 12000, 10),
    (r"(Extra)?Buildings/", 8000, 10),
    (r"Nature/(tree|bush)", 1500, 4),
    (r"Props/(flowers|grass|tall_grass|clover|pebbles|reeds|ferns|mushrooms|lilypads|sticks|puddle)|"
     r"Nature/(rock|water_rock)", 800, 4),
    (r".", 2000, 6),
]


def budget_for(rel):
    for pat, tris, draws in BUDGETS:
        if re.search(pat, rel, re.I):
            return tris, draws
    return BUDGETS[-1][1:]


def run(blender, path, rel, colour, no_render=False):
    cmd = [blender, "-b", "--factory-startup", "--python", path, "--", "--color", colour]
    proc = subprocess.run(cmd + (["--no-render"] if no_render else []),
                          capture_output=True, text=True, encoding="utf-8", errors="replace")
    line = next((ln for ln in proc.stdout.splitlines() if ln.startswith("TSW_OUTPUT ")), None)
    stats = json.loads(line[len("TSW_OUTPUT "):]) if line else None
    tail = "" if stats else "\n".join((proc.stdout + proc.stderr).strip().splitlines()[-12:])
    return stats, rel, colour, tail


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("filters", nargs="*", help="substrings of model paths, e.g. Buildings/House")
    ap.add_argument("--blender", default=os.environ.get("BLENDER", DEFAULT_BLENDER))
    ap.add_argument("-j", "--jobs", type=int, default=3,
                    help="parallel Blender processes (renders are further capped by TSW_RENDER_SLOTS)")
    ap.add_argument("--no-render", action="store_true",
                    help="skip preview renders (refreshes .glb/.blend and the budget report only)")
    ap.add_argument("--skip", nargs="*", default=[], help="substrings of model paths to leave out")
    args = ap.parse_args()

    tasks = [(p, rel, c) for p, rel in find_scripts(args.filters)
             if not any(s in rel for s in args.skip) for c in colours_for(p)]
    print(f"{len(tasks)} builds, {args.jobs} at a time")
    failed, rows = [], {}
    with ThreadPoolExecutor(args.jobs) as pool:
        for stats, rel, colour, tail in pool.map(lambda t: run(args.blender, *t, args.no_render), tasks):
            label = f"{rel} [{colour}]"
            print(("ok   " if stats else "FAIL ") + label, flush=True)
            if not stats:
                failed.append((label, tail))
            elif colour == "Blue":
                rows[rel] = stats
    write_report(rows)
    for root, dirs, files in os.walk(MODELS):
        for d in dirs:
            if d == "__pycache__":
                shutil.rmtree(os.path.join(root, d), ignore_errors=True)
        for f in files:
            if f.endswith(".blend1"):
                os.remove(os.path.join(root, f))

    for label, tail in failed:
        print(f"\n--- {label}\n{tail}")
    print(f"\n{len(tasks) - len(failed)}/{len(tasks)} succeeded")
    sys.exit(1 if failed else 0)


def write_report(rows):
    """Merge this run into Models/budget.md (one row per model, Blue variant)."""
    path = os.path.join(MODELS, "budget.md")
    table = {}
    if os.path.exists(path):
        with open(path, encoding="utf-8") as fh:
            for ln in fh:
                m = re.match(r"\| `([^`]+)` \| (\d+) \| (\d+) \| (\d+) \| (\d+) \|", ln)
                if m and os.path.isfile(os.path.join(MODELS, m[1], "build.py")):   # model still exists
                    table[m[1]] = dict(tris=int(m[2]), draws=int(m[4]))
    for rel, s in rows.items():
        table[rel.rsplit("/", 1)[0]] = dict(tris=s["tris"], draws=s["draws"])
    over = []
    lines = ["# Game budget (generated by _lib/build_all.py)", "",
             "Triangles and draw calls of each exported `.glb` (Blue variant; team colours are identical).",
             "", "| model | tris | budget | draws | draw budget | status |", "|---|---|---|---|---|---|"]
    for model in sorted(table):
        t = table[model]
        bt, bd = budget_for(model + "/")
        ok = t["tris"] <= bt and t["draws"] <= bd
        if not ok:
            over.append(model)
        lines.append(f"| `{model}` | {t['tris']} | {bt} | {t['draws']} | {bd} | {'ok' if ok else 'OVER'} |")
    total = sum(t["tris"] for t in table.values())
    lines += ["", f"{len(table)} models, {total} triangles in total."]
    with open(path, "w", encoding="utf-8") as fh:
        fh.write("\n".join(lines) + "\n")
    print(f"budget: {len(table) - len(over)}/{len(table)} within budget" +
          (f"; OVER: {', '.join(over)}" if over else ""))


if __name__ == "__main__":
    main()

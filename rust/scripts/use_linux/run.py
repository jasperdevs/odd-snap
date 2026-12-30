"""Uses OddSnap on Linux with the mouse and the keys. See base.py. Only for GitHub's machines, inside of Xvfb.

    run.py start --program <OddSnap> --pictures <folder> [--only <word of a check>]
    run.py --shares                              the parts, long ones cut in pieces that take ten minutes or so
    run.py --look                                looks whether every check names lines that are there; opens nothing, works on every system
    run.py --tick <folder with results.json>...  ticks the lines that were seen
"""
import argparse
import importlib
import json
import os
import re
import sys
from pathlib import Path

HERE = Path(__file__).parent
PARTS = sorted(file.stem[5:] for file in HERE.glob("part_*.py"))
options = argparse.ArgumentParser()
options.add_argument("part", nargs="?", help="such as start, or \"editor 2 of 3\"")
options.add_argument("--program")
options.add_argument("--pictures", type=Path)
options.add_argument("--only")
options.add_argument("--look", action="store_true")
options.add_argument("--shares", action="store_true")
options.add_argument("--tick", nargs="*", type=Path)
asked = options.parse_args()
AT_ONCE = 25
# Each check of these has a machine of its own.
ALONE = ["clicking"]
sys.path.insert(0, str(HERE))

# Needs the monitors, the microphone and the camera that rust-desktops.yml makes, so it only runs where they are.
WITH_DEVICES = ["devices"] if (HERE / "devices.py").exists() else []


def file_of(part):
    return part if part in WITH_DEVICES else f"part_{part}"


def tick(line, seen):
    """The line with its new mark. Marks of other systems stay."""
    found = re.fullmatch(r"- \[(.)\] (.*?)(\r?)", line)
    if not found:
        return line
    text, mark = re.fullmatch(r"(.*?)(?: seen: ([WML/]+))?", found[2]).groups()
    if text not in seen or "L" in (mark or ""):
        return line
    systems = "/".join(one for one in "WML" if one == "L" or one in (mark or ""))
    return f"- [x] {text} seen: {systems}{found[3]}"


if asked.tick is not None:
    results = [one for folder in asked.tick for file in folder.rglob("results.json") for one in json.loads(file.read_text(encoding="utf-8"))]
    without_mark = lambda line: re.sub(r" seen: [WML/]+$", "", line)
    seen, bad = ({without_mark(line) for one in results if bool(one["why"]) == is_bad for line in one["lines"]} for is_bad in (False, True))
    file = HERE.parents[1] / "FEATURES.md"
    before = file.read_bytes().decode("utf-8").split("\n")
    after = [tick(line, seen - bad) for line in before]
    file.write_bytes("\n".join(after).encode("utf-8"))
    print(f"{sum(a != b for a, b in zip(before, after))} lines are new. {len(seen - bad)} were seen, {len(bad)} belong to a check that failed.")
elif asked.shares or asked.look:
    import base
    all_shares = []
    for part in [asked.part] if asked.part else PARTS + WITH_DEVICES * asked.look:
        before = len(base.CHECKS)
        importlib.import_module(file_of(part))
        count = -(-(len(base.CHECKS) - before) // (1 if part in ALONE else AT_ONCE))
        all_shares += [f"{part} {i + 1} of {count}" for i in range(count)] if count > 1 else [part]
    if asked.shares:
        print(json.dumps(all_shares))
        sys.exit()
    lines = base.features()
    known = (HERE.parents[1] / "pages/src/keys.rs").read_text(encoding="utf-8")
    names = [one.name for one in base.CHECKS]
    if len(set(names)) < len(names):
        sys.exit(f"twice: {sorted(name for name in set(names) if names.count(name) > 1)}")
    wrong, all_lines = [], set()
    for one in base.CHECKS:
        wrong += [f"{one.name}: there is no setting {name}" for name in one.settings if name not in ("ToastButtons", "Annotation") and f'"{name}"' not in known]
        for begins in one.covers:
            try:
                all_lines.update(base.covered([begins], lines))
            except SystemExit as why:
                wrong.append(f"{one.name}: {why}")
    if wrong:
        sys.exit("\n".join(wrong))
    print(f"{len(base.CHECKS)} checks for {len(all_lines)} lines.")
else:
    if not os.environ.get("CI") or not sys.platform.startswith("linux"):
        sys.exit("This uses the mouse and the keys. It is only for a machine of GitHub.")
    import base
    part, *share = asked.part.split()
    importlib.import_module(file_of(part))
    if share:
        i, count, whole = int(share[0]) - 1, int(share[2]), len(base.CHECKS)
        base.CHECKS[:] = base.CHECKS[whole * i // count:whole * (i + 1) // count]
    sys.exit(0 if base.run_all(Path(asked.program).absolute(), asked.pictures.absolute(), asked.only) else 1)

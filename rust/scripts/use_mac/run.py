"""Uses the parts of OddSnap in the real app on a Mac. See base.py. It takes the mouse and the keys, so only for GitHub's
machines.

    run.py start --program OddSnap.app --pictures <folder> [--only <word of a check>]
    run.py --look                                looks whether every check names lines that are there; opens nothing
    run.py --tick <folder with results.json>...  marks the lines that were seen
"""
import argparse
import importlib
import json
import os
import re
import sys
from pathlib import Path

HERE = Path(__file__).parent
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True
PARTS = sorted(file.stem[5:] for file in HERE.glob("part_*.py"))
# Only where the job put a sound card that does not exist.
WITH_DEVICES = ["devices"] if (HERE / "devices.py").exists() else []


def file_of(part):
    return part if part in WITH_DEVICES else f"part_{part}"


options = argparse.ArgumentParser()
options.add_argument("part", nargs="?", choices=PARTS + WITH_DEVICES)
options.add_argument("--program", type=Path)
options.add_argument("--pictures", type=Path)
options.add_argument("--only")
options.add_argument("--look", action="store_true")
options.add_argument("--tick", nargs="+", type=Path)
asked = options.parse_args()

import base


def with_mac(line):
    """The line with "seen: M" added to what was seen on other systems."""
    before = re.search(r" seen: ([WML/]+)\s*$", line)
    systems = {*(before[1].split("/") if before else ()), "M"}
    return f"{base.without_seen(line)} seen: {'/'.join(one for one in 'WML' if one in systems)}"


def tick(folders):
    results = [one for folder in folders for file in folder.rglob("results.json") for one in json.loads(file.read_text(encoding="utf-8"))]
    if not results:
        sys.exit("There is no results.json with a check in it.")
    good, bad = ({line for one in results if bool(one["why"]) == is_bad for line in one["lines"]} for is_bad in (False, True))
    file = HERE.parents[1] / "FEATURES.md"
    lines, count = file.read_bytes().decode("utf-8").split("\n"), 0
    for n, line in enumerate(lines):
        end = "\r" if line.endswith("\r") else ""
        found = re.fullmatch(r"- \[[x~]\] (.*)", line.removesuffix("\r"))
        if found and base.without_seen(found[1]) in good - bad and base.is_for_mac(found[1]):
            new = f"- [x] {with_mac(found[1])}{end}"
            count += new != line
            lines[n] = new
    file.write_bytes("\n".join(lines).encode("utf-8"))
    print(f"{count} lines are new. {len(good - bad)} were seen, {len(bad)} belong to a check that failed.")


def look():
    known = "".join((HERE.parents[1] / "pages/src" / name).read_text(encoding="utf-8") for name in ("keys.rs", "buttons.rs", "values.rs"))
    lines, all_lines, names = base.features(), set(), set()
    for part in PARTS + WITH_DEVICES:
        before = len(base.CHECKS)
        importlib.import_module(file_of(part))
        print(f"{part}: {len(base.CHECKS) - before} checks")
    for one in base.CHECKS:
        for name in one.settings:
            if f'"{name}"' not in known:
                sys.exit(f"{one.name}: there is no setting {name}")
        if one.name in names:
            sys.exit(f"two checks are called {one.name!r}")
        names.add(one.name)
        all_lines.update(base.covered(one.covers, lines))
    print(f"{len(base.CHECKS)} checks for {len(all_lines)} lines.")


if asked.tick:
    tick(asked.tick)
elif asked.look:
    look()
elif not base.IS_MAC or os.environ.get("GITHUB_ACTIONS") != "true":
    sys.exit("This uses the mouse and the keys. It is only for a Mac of GitHub.")
elif not (asked.part and asked.program and asked.pictures):
    options.error("a part, --program and --pictures are needed")
else:
    importlib.import_module(file_of(asked.part))
    sys.exit(0 if base.run_all(asked.program.absolute(), asked.pictures.absolute(), asked.only) else 1)

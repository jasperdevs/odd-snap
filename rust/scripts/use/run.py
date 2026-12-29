"""Uses every part of OddSnap in the real app. See base.py. It takes the mouse and the keys, so only for GitHub's machines.

    run.py start --program OddSnap.exe --names names.exe --pictures <folder> [--only <word of a check>]
    run.py --look                                looks whether every check names lines that are there; opens nothing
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
options.add_argument("part", nargs="?", choices=PARTS)
options.add_argument("--program")
options.add_argument("--names")
options.add_argument("--pictures", type=Path)
options.add_argument("--only")
options.add_argument("--look", action="store_true")
options.add_argument("--tick", nargs="*", type=Path)
asked = options.parse_args()

if asked.tick is not None:
    results = [one for folder in asked.tick for file in folder.rglob("results.json") for one in json.loads(file.read_text(encoding="utf-8"))]
    seen, bad = ({line for one in results if bool(one["why"]) == is_bad for line in one["lines"]} for is_bad in (False, True))
    file = HERE.parents[1] / "FEATURES.md"
    text = file.read_bytes().decode("utf-8")
    count = 0

    def tick(found):
        global count
        line = found[2].rstrip("\r")
        if line not in seen - bad:
            return found[0]
        count += 1
        return f"- [x] {line} seen: W" + ("\r" if found[2].endswith("\r") else "")

    text = re.sub(r"^- \[(~)\] (.*)$", tick, text, flags=re.M)
    file.write_bytes(text.encode("utf-8"))
    print(f"{count} lines are new. {len(seen - bad)} were seen, {len(bad)} belong to a check that failed.")
elif asked.look:
    sys.path.insert(0, str(HERE))
    import base
    for part in PARTS:
        importlib.import_module(f"part_{part}")
    lines = base.features()
    known = (HERE.parents[1] / "pages/src/keys.rs").read_text(encoding="utf-8")
    for one in base.CHECKS:
        for name in one.settings:
            if f'"{name}"' not in known:
                sys.exit(f"{one.name}: there is no setting {name}")
    all_lines = {line for one in base.CHECKS for line in base.covered(one.covers, lines)}
    print(f"{len(base.CHECKS)} checks for {len(all_lines)} lines.")
else:
    if not os.environ.get("CI"):
        sys.exit("This uses the mouse and the keys. It is only for a machine of GitHub.")
    sys.path.insert(0, str(HERE))
    import base
    importlib.import_module(f"part_{asked.part}")
    sys.exit(0 if base.run_all(Path(asked.program).absolute(), Path(asked.names).absolute(), asked.pictures.absolute(), asked.only) else 1)

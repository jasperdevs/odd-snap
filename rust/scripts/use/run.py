"""Uses every part of OddSnap in the real app. See base.py. It takes the mouse and the keys, so only for GitHub's machines.

    run.py start --program OddSnap.exe --names names.exe --pictures <folder> [--only <word of a check>]
    run.py --shares                              the parts, long ones cut in pieces that take ten minutes or so
    run.py --look                                looks whether every check names lines that are there; opens nothing
    run.py --tick <folder with results.json>...  ticks the lines that were seen
"""
import argparse
import importlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).parent
PARTS = sorted(file.stem[5:] for file in HERE.glob("part_*.py"))
options = argparse.ArgumentParser()
options.add_argument("part", nargs="?", help="such as start, or \"editor 2 of 3\"")
options.add_argument("--program")
options.add_argument("--names")
options.add_argument("--pictures", type=Path)
options.add_argument("--only")
options.add_argument("--look", action="store_true")
options.add_argument("--shares", action="store_true")
options.add_argument("--tick", nargs="*", type=Path)
asked = options.parse_args()
AT_ONCE = 25
# Minutes each.
ALONE = ["clicking"]


# Needs the monitor, the sound card and the camera of devices.ps1, so it only runs where they are.
WITH_DEVICES = ["devices"] if (HERE / "devices.py").exists() else []


def file_of(part):
    return part if part in WITH_DEVICES else f"part_{part}"


def checks_of(part):
    """Some parts use the tools of another one, and leave out its checks."""
    code = f"import sys; sys.path.insert(0, {str(HERE)!r}); import base, {file_of(part)}; print(len(base.CHECKS))"
    return int(subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, check=True).stdout.split()[-1])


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
elif asked.shares:
    all_shares = []
    for part in [asked.part] if asked.part else PARTS:
        count = -(-checks_of(part) // (1 if part in ALONE else AT_ONCE))
        all_shares += [f"{part} {i + 1} of {count}" for i in range(count)] if count > 1 else [part]
    print(json.dumps(all_shares))
elif asked.look:
    sys.path.insert(0, str(HERE))
    import base
    checks = []
    for part in PARTS + WITH_DEVICES:
        # Each alone, as when it runs: one that uses the tools of another leaves out its checks.
        for name in [name for name in sys.modules if name.startswith("part_")]:
            del sys.modules[name]
        base.CHECKS.clear()
        importlib.import_module(file_of(part))
        checks += base.CHECKS
    base.CHECKS[:] = checks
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
    part, *share = asked.part.split()
    importlib.import_module(file_of(part))
    if share:
        i, count, whole = int(share[0]) - 1, int(share[2]), len(base.CHECKS)
        base.CHECKS[:] = base.CHECKS[whole * i // count:whole * (i + 1) // count]
    sys.exit(0 if base.run_all(Path(asked.program).absolute(), Path(asked.names).absolute(), asked.pictures.absolute(), asked.only) else 1)

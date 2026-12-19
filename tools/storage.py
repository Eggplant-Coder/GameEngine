"""Project-wide storage preflight. Run from the workspace with python tools/storage.py."""
import argparse
import math
import os
from pathlib import Path
import shutil


ROOT = Path(__file__).resolve().parents[1]
# Count the whole workspace when installed beside the original game.
if (ROOT.parent/'GOAL.md').is_file() and (ROOT.parent/'.cuda').is_dir():
    ROOT=ROOT.parent
GB = 1_000_000_000
LIMIT = 15 * GB
HEADROOM = GB


def project_bytes(directory=ROOT):
    """Logical file sizes, counting the bundled Python installation only once."""
    total = 0
    with os.scandir(directory) as entries:
        for entry in entries:
            try:
                if entry.is_symlink() or getattr(entry,'is_junction',lambda:False)():
                    continue
                if entry.is_dir(follow_symlinks=False):
                    total += project_bytes(entry.path)
                else:
                    total += entry.stat(follow_symlinks=False).st_size
            except FileNotFoundError:
                # An intermediate file may have been renamed during the scan.
                continue
    return total


def require_space(incoming=0):
    """Include existing outputs while their replacements are staged."""
    used = project_bytes()
    available = min(LIMIT - used, shutil.disk_usage(ROOT).free) - HEADROOM
    if incoming < 0 or incoming > available:
        raise SystemExit(
            f"Storage budget: {used/GB:.3f} / {LIMIT/GB:.5f} GB used, "
            f"{HEADROOM/GB:.0f} GB reserved. Need {incoming/GB:.3f} GB, "
            f"available {max(0, available)/GB:.3f} GB."
        )
    return used, available


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--check-gb", type=float, default=0, help="Expected additional GB")
    args = parser.parse_args()
    if not math.isfinite(args.check_gb) or args.check_gb < 0:
        parser.error("Expected a nonnegative, finite size.")
    used, available = require_space(math.ceil(args.check_gb * GB))
    print(f"Project {used/GB:.3f} GB / {LIMIT/GB:g} GB, "
          f"reserved {HEADROOM/GB:.0f} GB, available {available/GB:.3f} GB")

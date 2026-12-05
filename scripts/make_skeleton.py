#!/usr/bin/env python3
"""Generate a learner skeleton or a solved-through tree from the reference crate.

Two modes, both used by the companion mirror (`scripts/make_mirror.py`):

* `--stage NN` is the learner's start for stage NN: stages < NN are solved and
  stage NN's marked bodies (and every later stage's) become
  `todo!("stage NN: <one-line hint>")`. Tests and API snapshots only go up to NN.
* `--solved-through NN` is the stage-NN checkpoint: stages 1..NN are solved,
  stages NN+1.. are `todo!()`, and tests and API snapshots only go up to NN.
  NN = 19 is the reference tree, fully solved.

The solved-through tree is exactly the stage-NN+1 skeleton without that stage's
test file and API snapshot, which is how the mirror's `stage-NN` tags are built.

Usage:
    python3 scripts/make_skeleton.py --stage 04
    python3 scripts/make_skeleton.py --stage 04 --out /tmp/minidb-skeleton
    python3 scripts/make_skeleton.py --solved-through 04
    python3 scripts/make_skeleton.py --solved-through 19 --no-check

The script is std-only (Python 3.11+ for tomllib). It checks the result with
`cargo check --all-targets` unless `--no-check` is given.
"""

from __future__ import annotations

import argparse
import pathlib
import re
import shutil
import subprocess
import sys
import tomllib

CRATE_ROOT = pathlib.Path(__file__).resolve().parents[1]
STAGES = CRATE_ROOT / "stages.toml"
BEGIN = re.compile(r"^(\s*)// @stage (\d{1,2}) solution begin\s*$")
END = re.compile(r"^\s*// @stage (\d{1,2}) solution end\s*$")
SKIP = {"target", ".git", "make_mirror.py", "__pycache__"}


def hints() -> dict[int, str]:
    stages = tomllib.loads(STAGES.read_text())["stage"]
    return {stage["number"]: stage["hint"] for stage in stages}


def copy_tree(source: pathlib.Path, destination: pathlib.Path) -> None:
    destination.mkdir(parents=True)
    for entry in source.iterdir():
        if entry.name in SKIP:
            continue
        target = destination / entry.name
        if entry.is_dir():
            copy_tree(entry, target)
        else:
            shutil.copy2(entry, target)


def rust_string(text: str) -> str:
    return text.replace("\\", "\\\\").replace('"', '\\"')


def skeletonize(path: pathlib.Path, stage: int, hint_by_stage: dict[int, str]) -> int:
    lines = path.read_text().splitlines(keepends=True)
    output: list[str] = []
    index = 0
    replaced = 0
    while index < len(lines):
        line = lines[index]
        begin = BEGIN.match(line)
        if not begin:
            output.append(line)
            index += 1
            continue
        indent, region_stage = begin.group(1), int(begin.group(2))
        output.append(line)
        index += 1
        body: list[str] = []
        closed = False
        while index < len(lines):
            end = END.match(lines[index])
            if end:
                if int(end.group(1)) != region_stage:
                    raise SystemExit(
                        f"{path}: stage {end.group(1)} end closes stage {region_stage}"
                    )
                closed = True
                break
            body.append(lines[index])
            index += 1
        if not closed:
            raise SystemExit(f"{path}: unterminated stage {region_stage} solution region")
        if region_stage >= stage:
            hint = hint_by_stage.get(region_stage)
            if hint is None:
                raise SystemExit(f"{path}: no hint for stage {region_stage} in stages.toml")
            output.append(f'{indent}    todo!("{rust_string(hint)}")\n')
            replaced += 1
        else:
            output.extend(body)
        output.append(lines[index])
        index += 1
    path.write_text("".join(output))
    return replaced


def drop_later_stage_files(out: pathlib.Path, stage: int) -> None:
    """Keep only tests and API snapshots through `stage`."""
    for path in sorted((out / "tests").glob("stage_*.rs")):
        number = int(path.name.removeprefix("stage_")[:2])
        if number > stage:
            path.unlink()
    for path in sorted((out / "api").glob("stage-*.txt")):
        number = int(path.name.removeprefix("stage-")[:2])
        if number > stage:
            path.unlink()


def make_standalone(manifest: pathlib.Path) -> None:
    """Give the generated crate an empty workspace so it builds outside this repo."""
    text = manifest.read_text()
    if "[workspace]" not in text:
        text += "\n# Standalone: the tree ships outside the reference crate.\n[workspace]\n"
        manifest.write_text(text)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--stage", type=int, help="learner skeleton for stage NN")
    mode.add_argument(
        "--solved-through",
        type=int,
        metavar="NN",
        dest="solved_through",
        help="checkpoint tree with stages 1..NN solved",
    )
    parser.add_argument("--out", type=pathlib.Path)
    parser.add_argument("--no-check", action="store_true")
    args = parser.parse_args()

    hint_by_stage = hints()
    if args.stage is not None:
        stage = args.stage
        if stage not in hint_by_stage:
            print(f"make_skeleton: unknown stage {stage}", file=sys.stderr)
            return 1
        mode_name = "stage"
        default_name = f"skeleton-stage-{stage:02d}"
    else:
        stage = args.solved_through
        if stage not in hint_by_stage:
            print(f"make_skeleton: unknown stage {stage}", file=sys.stderr)
            return 1
        mode_name = "solved-through"
        default_name = f"solved-through-{stage:02d}"

    out = args.out or CRATE_ROOT / "target" / default_name
    out = out.resolve()
    if out == CRATE_ROOT or CRATE_ROOT.is_relative_to(out):
        print(f"make_skeleton: refusing to write over the crate: {out}", file=sys.stderr)
        return 1
    if out.exists():
        shutil.rmtree(out)

    copy_tree(CRATE_ROOT, out)
    replaced = 0
    if mode_name == "stage" or stage < 19:
        # Solved-through NN is the stage-NN+1 skeleton's source: stages 1..NN
        # stay solved and NN+1.. become todo!(). For NN = 19 there is nothing
        # to skeletonize.
        skeleton_stage = stage if mode_name == "stage" else stage + 1
        for path in sorted((out / "src").rglob("*.rs")):
            replaced += skeletonize(path, skeleton_stage, hint_by_stage)
    drop_later_stage_files(out, stage)
    if mode_name == "stage" and replaced == 0:
        print("make_skeleton: no solution region was found", file=sys.stderr)
        return 1

    make_standalone(out / "Cargo.toml")
    print(f"make_skeleton: stage {stage:02d} {mode_name} tree at {out} ({replaced} bodies)")

    if args.no_check:
        return 0
    result = subprocess.run(
        ["cargo", "check", "--quiet", "--all-targets"],
        cwd=out,
        check=False,
    )
    if result.returncode != 0:
        print("make_skeleton: the generated tree does not compile", file=sys.stderr)
        return 1
    print("make_skeleton: the generated tree compiles")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

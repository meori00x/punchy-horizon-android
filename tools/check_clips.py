#!/usr/bin/env python3
"""Check the shipped clips against what the engine will ask for.

`tools/gen_clips.py` writes the clips; this reads them back the way
`punchy_engine::clip::Clip::parse` does, and then works out every clip id the
state machine can ask for and fails if one is missing. Run it after either:

    python3 tools/check_clips.py
"""

import glob
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CLIP_DIR = os.path.join(ROOT, "native-mods", "punchy", "mixins", "punchy", "engine", "data", "clips")
ITEMS = os.path.join(CLIP_DIR, "..", "items.json")

CHANNELS = {"offset", "position", "pitch", "rotation_x", "yaw", "rotation_y", "roll", "rotation_z", "scale"}
EASES = {"linear", "in", "out", "in_out", "step"}
HANDS = {"main", "right", "primary", "off", "left", "secondary", "both"}

BASE = ["idle", "walk", "sprint", "swim", "climb", "crouch", "glide"]
ATTACK_STEMS = ["sword", "pickaxe", "axe", "shovel", "hoe", "shears", "other"]
DIG_STEMS = ["pickaxe", "axe", "shovel", "hoe", "shears", "other"]
USE_STEMS = ["eat", "drink", "block", "bow", "trident", "crossbow", "spear", "spyglass", "horn", "brush", "bundle"]
INSPECT_STEMS = ["sword", "pickaxe", "other"]


def wanted():
    """Every clip id `Action::clip_ids` and `Base::clip_id` can produce."""
    ids = {f"punchy.base.{name}" for name in BASE}
    for stem in ATTACK_STEMS:
        ids |= {f"punchy.attack.{stem}.{n}" for n in range(1, 7)}
        ids.add(f"punchy.attack.{stem}.crit")
    for stem in DIG_STEMS:
        for phase in ("start", "loop", "end"):
            ids.add(f"punchy.dig.{stem}.{phase}")
    ids.add("punchy.place")
    ids |= {f"punchy.use.{stem}" for stem in USE_STEMS}
    ids |= {f"punchy.inspect.{stem}" for stem in INSPECT_STEMS}
    ids |= {"punchy.attack.riptide", "punchy.jump", "punchy.land.soft", "punchy.land.hard"}
    return ids


def check_clip(path, clip, problems):
    def bad(message):
        problems.append(f"{os.path.basename(path)}: {message}")

    if not isinstance(clip, dict):
        return bad("a clip is a JSON object")
    length = clip.get("length")
    if not isinstance(length, (int, float)) or not length > 0:
        return bad(f"length is {length!r}")
    if not isinstance(clip.get("loop"), bool):
        bad("`loop` is not a boolean")
    hand = clip.get("hand", "main")
    if hand not in HANDS:
        bad(f"`hand` is {hand!r}")
    for key in ("blend_in", "blend_out"):
        value = clip.get(key, 0.0)
        if not isinstance(value, (int, float)) or value < 0 or value > length * 0.5:
            bad(f"`{key}` is {value!r}, outside 0..{length * 0.5}")
    channels = clip.get("channels")
    if channels is None:
        return bad("no `channels`")
    if not isinstance(channels, dict) or not channels:
        return bad("`channels` is not an object of channels")
    for name, keys in channels.items():
        if name not in CHANNELS:
            bad(f"no channel called `{name}`")
            continue
        if not isinstance(keys, dict) or not keys:
            bad(f"`{name}` is not an object of times")
            continue
        times = []
        values = []
        for time, frame in keys.items():
            try:
                times.append(float(time))
            except ValueError:
                bad(f"`{name}` has a keyframe at `{time}`, not a time")
                continue
            value = frame
            if isinstance(frame, dict):
                if "value" not in frame:
                    bad(f"`{name}` at {time} has no `value`")
                    continue
                value = frame["value"]
                ease = frame.get("ease")
                if ease is not None and ease not in EASES:
                    bad(f"`{name}` at {time} eases with {ease!r}")
            if isinstance(value, bool) or not isinstance(value, (int, float, list)):
                bad(f"`{name}` at {time} is {value!r}, not a number or three")
                continue
            if isinstance(value, list):
                if len(value) != 3 or any(
                    isinstance(x, bool) or not isinstance(x, (int, float)) for x in value
                ):
                    bad(f"`{name}` at {time} is {value!r}, not three numbers")
                    continue
            values.append(value)
        if times and sorted(times) != times:
            bad(f"`{name}`'s keyframes are out of order")
        if clip.get("loop") and values and values[0] != values[-1]:
            bad(f"`{name}` does not meet itself at the seam: {values[0]} != {values[-1]}")


def main():
    problems = []
    seen = set()
    for path in sorted(glob.glob(os.path.join(CLIP_DIR, "*.json"))):
        if os.path.basename(path) == "items.json":
            continue
        try:
            with open(path) as source:
                clip = json.load(source)
        except ValueError as err:
            problems.append(f"{os.path.basename(path)}: {err}")
            continue
        check_clip(path, clip, problems)
        clip_id = clip.get("id") if isinstance(clip, dict) else None
        if clip_id in seen:
            problems.append(f"{os.path.basename(path)}: duplicate id {clip_id}")
        seen.add(clip_id)

    missing = sorted(wanted() - seen)
    extra = sorted(seen - wanted())
    for clip_id in missing:
        problems.append(f"the engine asks for {clip_id}, which no file provides")
    for clip_id in extra:
        problems.append(f"{clip_id} is shipped but the engine never asks for it")

    # The item table is read by `ItemRules::parse`; it must at least be an
    # object whose lists are lists.
    with open(ITEMS) as source:
        items = json.load(source)
    if not isinstance(items, dict):
        problems.append("items.json: not an object")
    for key in ("classes", "swinging", "blacklist", "use_animation"):
        value = items.get(key)
        if value is not None and not isinstance(value, (dict, list)):
            problems.append(f"items.json: `{key}` is {type(value).__name__}, not an object or list")

    if problems:
        for problem in problems:
            print(f"  {problem}")
        print(f"{len(problems)} problem(s)")
        return 1
    print(f"{len(seen)} clips, all of them read the way the engine reads them")
    print(f"every id the state machine asks for is here ({len(wanted())} ids)")
    return 0


if __name__ == "__main__":
    sys.exit(main())

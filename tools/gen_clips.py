#!/usr/bin/env python3
"""Write the mod's own animation clips.

Punchy! ships its animations as resource-pack files, one per animation,
exported from Blockbench. Here they are the engine's built-in set, one JSON
file each in `native-mods/punchy/mixins/punchy/engine/data/clips/`, and `engine/src/clips.rs` (written by this
script) compiles them in with `include_bytes!`. A player's pack may replace
any of them by shipping a file with the same id.

Run it after changing a curve:

    python3 tools/gen_clips.py

The curves below are deliberately plain: every clip is a handful of waypoints
and each waypoint eases into the next. Times are seconds; `offset` is in
blocks and `pitch`/`yaw`/`roll` are degrees, in the hand's own view space,
which is the space Horizon's `render_hand_pose` hook applies them in.
"""

import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DATA_DIR = os.path.join(ROOT, "native-mods", "punchy", "mixins", "punchy", "engine", "data")
CLIP_DIR = os.path.join(DATA_DIR, "clips")
ITEMS_PATH = os.path.join(DATA_DIR, "items.json")
RUST = os.path.join(ROOT, "native-mods", "punchy", "mixins", "punchy", "engine", "src", "clips.rs")

# --------------------------------------------------------------------------
# small helpers
# --------------------------------------------------------------------------


def v(x, y=None, z=None):
    """A vector. A single number is a scalar channel's value."""
    if y is None:
        return round(x, 4)
    return [round(x, 4), round(y, 4), round(z or 0.0, 4)]


def ch(*keys):
    """Keyframes: (time, value) or (time, value, ease) -> {time: value}."""
    out = {}
    for key in keys:
        time, value = key[0], key[1]
        ease = key[2] if len(key) > 2 else None
        if ease:
            value = {"value": value, "ease": ease}
        out["%.3f" % time] = value
    return out


def beats(length, *stops):
    """Space stops evenly through a clip: stops at 0.2, 0.45, 0.75 of it."""
    span = (0.2, 0.45, 0.75)
    return [round(length * at, 3) for at in span[: len(stops)]]


CLIPS = {}


def add(clip_id, length, channels, loop=False, blend_in=0.04, blend_out=0.06, hand="main"):
    assert clip_id not in CLIPS, clip_id
    assert length > 0.0
    assert blend_in <= length * 0.5 and blend_out <= length * 0.5
    if loop:
        # A looping clip must meet itself at the seam.
        for name, keys in channels.items():
            values = list(keys.values())
            first = values[0]["value"] if isinstance(values[0], dict) else values[0]
            last = values[-1]["value"] if isinstance(values[-1], dict) else values[-1]
            assert first == last, f"{clip_id}: `{name}` does not loop: {first} != {last}"
    CLIPS[clip_id] = {
        "id": clip_id,
        "length": round(length, 3),
        "loop": loop,
        "blend_in": round(blend_in, 3),
        "blend_out": round(blend_out, 3),
        "hand": hand,
        "channels": channels,
    }


def swing(clip_id, length, wind, strike, recover, loop=False, scale=None, blend_out=0.06):
    """A wind-up, a strike, a recovery: the shape of every swing Punchy! has.

    Each stop is (offset, pitch, yaw, roll).
    """
    t0, t1, t2 = beats(length, 0, 1, 2)
    offset = ch((0.0, v(0, 0, 0)), (t0, v(*wind[0]), "out"), (t1, v(*strike[0]), "in"),
                (t2, v(*recover[0]), "in_out"), (length, v(0, 0, 0), "out"))
    pitch = ch((0.0, wind[1]), (t0, wind[1], "out"), (t1, strike[1], "in"),
               (t2, recover[1], "in_out"), (length, 0.0, "out"))
    yaw = ch((0.0, wind[2]), (t0, wind[2], "out"), (t1, strike[2], "in"),
             (t2, recover[2], "in_out"), (length, 0.0, "out"))
    roll = ch((0.0, wind[3]), (t0, wind[3], "out"), (t1, strike[3], "in"),
              (t2, recover[3], "in_out"), (length, 0.0, "out"))
    channels = {"offset": offset, "pitch": pitch, "yaw": yaw, "roll": roll}
    if scale:
        channels["scale"] = ch((0.0, 1.0), (t1, scale, "in"), (length, 1.0, "out"))
    add(clip_id, length, channels, loop=loop, blend_out=blend_out)


# --------------------------------------------------------------------------
# the styles: how each kind of tool is swung
# --------------------------------------------------------------------------
# (wind-up offset, wind-up pitch, wind-up yaw, wind-up roll,
#  strike offset, strike pitch, strike yaw, strike roll)

STYLES = {
    # A sword: drawn back to the right, then slashed across to the left.
    "sword": {
        "wind": ([0.10, 0.02, -0.02], -22.0, -32.0, 12.0),
        "strike": ([-0.09, -0.03, -0.15], 26.0, 36.0, -18.0),
        "reach": 0.15,
    },
    # A pickaxe: up over the shoulder, then down in front.
    "pickaxe": {
        "wind": ([0.03, 0.10, -0.03], -48.0, -6.0, 6.0),
        "strike": ([-0.02, -0.12, -0.14], 40.0, 4.0, -4.0),
        "reach": 0.14,
    },
    # An axe: chopped in from the side, like the sword but shorter.
    "axe": {
        "wind": ([0.12, 0.03, -0.02], -30.0, -22.0, 16.0),
        "strike": ([-0.10, -0.05, -0.12], 20.0, 28.0, 20.0),
        "reach": 0.12,
    },
    # A shovel: scooped up out of the ground.
    "shovel": {
        "wind": ([0.02, -0.07, -0.04], 20.0, -8.0, -8.0),
        "strike": ([0.0, 0.10, -0.13], -28.0, 6.0, 8.0),
        "reach": 0.13,
    },
    # A hoe: overhead, but flatter than the pickaxe.
    "hoe": {
        "wind": ([0.04, 0.08, -0.03], -36.0, -10.0, 8.0),
        "strike": ([-0.02, -0.10, -0.11], 30.0, 8.0, -6.0),
        "reach": 0.11,
    },
    # Shears: a short snap, no weight behind it.
    "shears": {
        "wind": ([0.05, 0.0, -0.01], -10.0, -12.0, -8.0),
        "strike": ([-0.05, -0.01, -0.07], 10.0, 14.0, 8.0),
        "reach": 0.07,
    },
    # Anything else: a plain punch.
    "other": {
        "wind": ([0.06, 0.0, -0.01], -14.0, -10.0, 0.0),
        "strike": ([-0.06, -0.02, -0.10], 16.0, 12.0, 0.0),
        "reach": 0.10,
    },
}

# Stems a tool's swing can be, and the ones a dig can be.
ATTACK_STEMS = ["sword", "pickaxe", "axe", "shovel", "hoe", "shears", "other"]
DIG_STEMS = ["pickaxe", "axe", "shovel", "hoe", "shears", "other"]


def mirror(style, turn):
    """The style, turned the other way for the second swing of a combo."""
    if not turn:
        return style
    wind, strike = style["wind"], style["strike"]
    return {
        "wind": ([-wind[0][0], wind[0][1], wind[0][2]], -wind[1], -wind[2], -wind[3]),
        "strike": ([-strike[0][0], strike[0][1], strike[0][2]], -strike[1], -strike[2], -strike[3]),
        "reach": style["reach"],
    }


def attack(style, combo, length):
    """One swing of a combo: the n-th swing of six, mirrored and varied."""
    turn = combo % 2 == 1
    style = mirror(style, turn)
    push = 1.0 + 0.06 * (combo // 2)
    wind, strike = style["wind"], style["strike"]
    wind = ([c * push for c in wind[0]], wind[1] * push, wind[2] * push, wind[3] * push)
    strike = ([c * push for c in strike[0]], strike[1] * push, strike[2] * push, strike[3] * push)
    recover = ([strike[0][0] * 0.35, strike[0][1] * 0.35, strike[0][2] * 0.35],
               strike[1] * 0.35, strike[2] * 0.35, strike[3] * 0.35)
    return wind, strike, recover


def build_attacks():
    for stem in ATTACK_STEMS:
        style = STYLES[stem]
        for combo in range(6):
            # Later swings of a combo are quicker.
            length = 0.34 - 0.012 * combo
            wind, strike, recover = attack(style, combo, length)
            swing(f"punchy.attack.{stem}.{combo + 1}", length, wind, strike, recover)
        # A critical hit: the same swing, thrown harder.
        length = 0.42
        wind = ([c * 1.2 for c in style["wind"][0]], style["wind"][1] * 1.15,
                style["wind"][2] * 1.15, style["wind"][3] * 1.15)
        strike = ([style["strike"][0][0] * 1.2, style["strike"][0][1] * 1.2,
                   style["strike"][0][2] - style["reach"] * 0.5],
                  style["strike"][1] * 1.2, style["strike"][2] * 1.2, style["strike"][3] * 1.2)
        recover = ([strike[0][0] * 0.4, strike[0][1] * 0.4, strike[0][2] * 0.4],
                   strike[1] * 0.4, strike[2] * 0.4, strike[3] * 0.4)
        swing(f"punchy.attack.{stem}.crit", length, wind, strike, recover, scale=1.05, blend_out=0.1)


def build_dig():
    for stem in DIG_STEMS:
        style = STYLES[stem]
        wind, strike = style["wind"], style["strike"]
        # Start: reach back and take the first swing.
        swing(f"punchy.dig.{stem}.start", 0.22, wind, strike,
              ([strike[0][0] * 0.3, strike[0][1] * 0.3, strike[0][2] * 0.3],
               strike[1] * 0.3, strike[2] * 0.3, strike[3] * 0.3),
              blend_out=0.02)
        # Loop: the same swing, over and over. It meets itself at the seam.
        length = 0.5
        t0, t1, t2 = 0.10, 0.22, 0.36
        offset = ch((0.0, v(*wind[0])), (t0, v(*wind[0])), (t1, v(*strike[0]), "in"),
                    (t2, v(*wind[0]), "in_out"), (length, v(*wind[0])))
        pitch = ch((0.0, wind[1]), (t0, wind[1]), (t1, strike[1], "in"),
                   (t2, wind[1], "in_out"), (length, wind[1]))
        yaw = ch((0.0, wind[2]), (t0, wind[2]), (t1, strike[2], "in"),
                 (t2, wind[2], "in_out"), (length, wind[2]))
        roll = ch((0.0, wind[3]), (t0, wind[3]), (t1, strike[3], "in"),
                  (t2, wind[3], "in_out"), (length, wind[3]))
        add(f"punchy.dig.{stem}.loop", length,
            {"offset": offset, "pitch": pitch, "yaw": yaw, "roll": roll},
            loop=True, blend_in=0.06, blend_out=0.06)
        # End: the last swing, then let go.
        swing(f"punchy.dig.{stem}.end", 0.26, strike, wind,
              ([0.0, 0.0, 0.0], 0.0, 0.0, 0.0), blend_out=0.08)


def build_base():
    # Idle: a slow breath, the hand rising and falling a little.
    length = 3.2
    add("punchy.base.idle", length, {
        "offset": ch((0.0, v(0, 0, 0)), (0.8, v(0.004, 0.008, 0.0), "in_out"),
                     (1.6, v(0.0, 0.0, 0.0), "in_out"), (2.4, v(-0.004, 0.006, 0.0), "in_out"),
                     (length, v(0, 0, 0), "in_out")),
        "pitch": ch((0.0, 0.0), (0.8, -1.4, "in_out"), (1.6, 0.0, "in_out"),
                    (2.4, -1.0, "in_out"), (length, 0.0, "in_out")),
        "yaw": ch((0.0, 0.0), (1.6, 1.6, "in_out"), (length, 0.0, "in_out")),
        "roll": ch((0.0, 0.0), (0.8, 1.0, "in_out"), (2.4, -1.0, "in_out"), (length, 0.0, "in_out")),
    }, loop=True, blend_in=0.2, blend_out=0.2)

    # Walk: a figure-eight, the hand falling with each step.
    length = 0.9
    add("punchy.base.walk", length, {
        "offset": ch((0.0, v(0, 0, 0)), (0.225, v(0.012, -0.012, 0.0), "in_out"),
                     (0.45, v(0.0, 0.0, 0.0), "in_out"), (0.675, v(-0.012, -0.012, 0.0), "in_out"),
                     (length, v(0, 0, 0), "in_out")),
        "pitch": ch((0.0, 0.0), (0.225, 5.0, "in_out"), (0.45, 0.0, "in_out"),
                    (0.675, 4.0, "in_out"), (length, 0.0, "in_out")),
        "yaw": ch((0.0, 0.0), (0.225, 3.0, "in_out"), (0.675, -3.0, "in_out"), (length, 0.0, "in_out")),
        "roll": ch((0.0, 0.0), (0.225, -2.0, "in_out"), (0.675, 2.0, "in_out"), (length, 0.0, "in_out")),
    }, loop=True, blend_in=0.16, blend_out=0.16)

    # Sprint: the same walk, harder and leaning forward.
    length = 0.6
    add("punchy.base.sprint", length, {
        "offset": ch((0.0, v(0, 0, 0)), (0.15, v(0.02, -0.02, -0.01), "in_out"),
                     (0.3, v(0.0, 0.004, -0.012), "in_out"), (0.45, v(-0.02, -0.02, -0.01), "in_out"),
                     (length, v(0, 0, 0), "in_out")),
        "pitch": ch((0.0, -4.0), (0.15, 8.0, "in_out"), (0.3, 2.0, "in_out"),
                    (0.45, 7.0, "in_out"), (length, -4.0, "in_out")),
        "yaw": ch((0.0, 0.0), (0.15, 5.0, "in_out"), (0.45, -5.0, "in_out"), (length, 0.0, "in_out")),
        "roll": ch((0.0, -2.0), (0.15, -4.0, "in_out"), (0.45, 4.0, "in_out"), (length, -2.0, "in_out")),
    }, loop=True, blend_in=0.16, blend_out=0.16)

    # Swim: slow, rolling strokes.
    length = 1.6
    add("punchy.base.swim", length, {
        "offset": ch((0.0, v(0, 0, 0)), (0.4, v(0.01, 0.01, -0.01), "in_out"),
                     (0.8, v(0.0, 0.0, -0.012), "in_out"), (1.2, v(-0.01, 0.01, -0.01), "in_out"),
                     (length, v(0, 0, 0), "in_out")),
        "pitch": ch((0.0, 0.0), (0.4, -4.0, "in_out"), (0.8, 0.0, "in_out"),
                    (1.2, -4.0, "in_out"), (length, 0.0, "in_out")),
        "yaw": ch((0.0, 0.0), (0.4, 4.0, "in_out"), (1.2, -4.0, "in_out"), (length, 0.0, "in_out")),
        "roll": ch((0.0, 0.0), (0.4, 3.0, "in_out"), (1.2, -3.0, "in_out"), (length, 0.0, "in_out")),
    }, loop=True, blend_in=0.2, blend_out=0.2)

    # Climb: reaching up, hand over hand.
    length = 1.2
    add("punchy.base.climb", length, {
        "offset": ch((0.0, v(0, 0, 0)), (0.3, v(0.0, 0.05, -0.01), "in_out"),
                     (0.6, v(0.0, 0.0, 0.0), "in_out"), (0.9, v(0.0, 0.05, -0.01), "in_out"),
                     (length, v(0, 0, 0), "in_out")),
        "pitch": ch((0.0, 0.0), (0.3, -14.0, "in_out"), (0.6, 0.0, "in_out"),
                    (0.9, -14.0, "in_out"), (length, 0.0, "in_out")),
        "yaw": ch((0.0, 0.0), (0.3, 2.0, "in_out"), (0.9, -2.0, "in_out"), (length, 0.0, "in_out")),
    }, loop=True, blend_in=0.16, blend_out=0.16)

    # Crouch: low and tight, a small sway.
    length = 2.4
    add("punchy.base.crouch", length, {
        "offset": ch((0.0, v(0, 0, 0)), (0.6, v(0.0, -0.01, 0.0), "in_out"),
                     (1.2, v(0.0, 0.0, 0.0), "in_out"), (1.8, v(0.0, -0.008, 0.0), "in_out"),
                     (length, v(0, 0, 0), "in_out")),
        "pitch": ch((0.0, 0.0), (0.6, 2.0, "in_out"), (1.8, 1.0, "in_out"), (length, 0.0, "in_out")),
        "yaw": ch((0.0, 0.0), (1.2, 2.0, "in_out"), (length, 0.0, "in_out")),
    }, loop=True, blend_in=0.2, blend_out=0.2)

    # Glide: held out steady, a little sway.
    length = 2.0
    add("punchy.base.glide", length, {
        "offset": ch((0.0, v(0, 0, 0)), (0.5, v(0.01, 0.0, 0.0), "in_out"),
                     (1.0, v(0.0, -0.006, 0.0), "in_out"), (1.5, v(-0.01, 0.0, 0.0), "in_out"),
                     (length, v(0, 0, 0), "in_out")),
        "pitch": ch((0.0, 0.0), (0.5, 3.0, "in_out"), (1.5, 2.0, "in_out"), (length, 0.0, "in_out")),
        "yaw": ch((0.0, 0.0), (0.5, 5.0, "in_out"), (1.5, -5.0, "in_out"), (length, 0.0, "in_out")),
        "roll": ch((0.0, 0.0), (0.5, 3.0, "in_out"), (1.5, -3.0, "in_out"), (length, 0.0, "in_out")),
    }, loop=True, blend_in=0.2, blend_out=0.2)


def build_actions():
    # Placing a block: a short push forward and down.
    swing("punchy.place", 0.2, ([0.0, 0.02, 0.02], -10.0, 0.0, 0.0),
          ([0.0, -0.03, -0.14], 14.0, 0.0, 0.0), ([0.0, -0.01, -0.05], 4.0, 0.0, 0.0))

    # Eating and drinking: the hand comes up to the mouth and back.
    for stem, lift, turn in (("eat", 0.16, 8.0), ("drink", 0.18, -6.0)):
        length = 1.0
        add(f"punchy.use.{stem}", length, {
            "offset": ch((0.0, v(0, 0, 0)), (0.2, v(0.03, lift, 0.05), "in_out"),
                         (0.5, v(0.02, lift * 0.9, 0.045), "in_out"),
                         (0.8, v(0.03, lift, 0.05), "in_out"), (length, v(0, 0, 0), "in_out")),
            "pitch": ch((0.0, 0.0), (0.2, -34.0, "in_out"), (0.5, -30.0, "in_out"),
                        (0.8, -34.0, "in_out"), (length, 0.0, "in_out")),
            "yaw": ch((0.0, 0.0), (0.2, turn, "in_out"), (0.8, turn, "in_out"), (length, 0.0, "in_out")),
            "roll": ch((0.0, 0.0), (0.2, -6.0, "in_out"), (0.8, -6.0, "in_out"), (length, 0.0, "in_out")),
        }, loop=True, blend_in=0.12, blend_out=0.12)

    # A shield, raised in the off hand.
    length = 0.9
    add("punchy.use.block", length, {
        "offset": ch((0.0, v(0, 0, 0)), (0.15, v(0.02, 0.06, 0.03), "out"),
                     (0.6, v(0.02, 0.06, 0.03)), (length, v(0, 0, 0), "in")),
        "pitch": ch((0.0, 0.0), (0.15, -18.0, "out"), (0.6, -18.0), (length, 0.0, "in")),
        "yaw": ch((0.0, 0.0), (0.15, 14.0, "out"), (0.6, 14.0), (length, 0.0, "in")),
        "roll": ch((0.0, 0.0), (0.15, 10.0, "out"), (0.6, 10.0), (length, 0.0, "in")),
    }, loop=True, blend_in=0.08, blend_out=0.12, hand="off")

    # A bow, drawn: the hand comes back and the arm steadies.
    length = 1.1
    add("punchy.use.bow", length, {
        "offset": ch((0.0, v(0, 0, 0)), (0.25, v(-0.02, 0.02, 0.10), "in_out"),
                     (0.7, v(-0.02, 0.02, 0.10)), (length, v(0, 0, 0), "in")),
        "pitch": ch((0.0, 0.0), (0.25, -8.0, "in_out"), (0.7, -8.0), (length, 0.0, "in")),
        "yaw": ch((0.0, 0.0), (0.25, -12.0, "in_out"), (0.7, -12.0), (length, 0.0, "in")),
        "roll": ch((0.0, 0.0), (0.25, -4.0, "in_out"), (0.7, -4.0), (length, 0.0, "in")),
    }, loop=True, blend_in=0.1, blend_out=0.1)

    # A trident or spear, thrown: raised, then a hard thrust.
    for stem in ("trident", "spear"):
        swing(f"punchy.use.{stem}", 0.5, ([0.02, 0.06, 0.06], -24.0, -6.0, 4.0),
              ([0.0, -0.02, -0.26], 12.0, 2.0, 0.0), ([0.0, 0.0, -0.06], 2.0, 0.0, 0.0),
              blend_out=0.1)

    # A crossbow, charged: the hand comes in close and turns.
    length = 1.2
    add("punchy.use.crossbow", length, {
        "offset": ch((0.0, v(0, 0, 0)), (0.2, v(0.04, 0.03, 0.06), "in_out"),
                     (0.8, v(0.04, 0.03, 0.06)), (length, v(0, 0, 0), "in")),
        "pitch": ch((0.0, 0.0), (0.2, -12.0, "in_out"), (0.8, -12.0), (length, 0.0, "in")),
        "yaw": ch((0.0, 0.0), (0.2, 18.0, "in_out"), (0.8, 18.0), (length, 0.0, "in")),
        "roll": ch((0.0, 0.0), (0.2, 6.0, "in_out"), (0.8, 6.0), (length, 0.0, "in")),
    }, loop=True, blend_in=0.1, blend_out=0.1)

    # A spyglass: raised to the eye, held steady.
    length = 1.0
    add("punchy.use.spyglass", length, {
        "offset": ch((0.0, v(0, 0, 0)), (0.2, v(0.0, 0.10, 0.12), "in_out"),
                     (0.8, v(0.0, 0.10, 0.12)), (length, v(0, 0, 0), "in")),
        "pitch": ch((0.0, 0.0), (0.2, -16.0, "in_out"), (0.8, -16.0), (length, 0.0, "in")),
        "yaw": ch((0.0, 0.0), (0.2, 6.0, "in_out"), (0.8, 6.0), (length, 0.0, "in")),
    }, loop=True, blend_in=0.1, blend_out=0.1)

    # A goat horn: up to the mouth, a little shake.
    length = 1.0
    add("punchy.use.horn", length, {
        "offset": ch((0.0, v(0, 0, 0)), (0.2, v(0.02, 0.14, 0.08), "in_out"),
                     (0.6, v(0.02, 0.14, 0.08)), (length, v(0, 0, 0), "in")),
        "pitch": ch((0.0, 0.0), (0.2, -30.0, "in_out"), (0.6, -30.0), (length, 0.0, "in")),
        "yaw": ch((0.0, 0.0), (0.2, -8.0, "in_out"), (0.4, -10.0, "in_out"),
                  (0.6, -6.0, "in_out"), (length, 0.0, "in")),
    }, loop=True, blend_in=0.1, blend_out=0.1)

    # A brush: swept back and forth.
    length = 0.8
    add("punchy.use.brush", length, {
        "offset": ch((0.0, v(0, 0, 0)), (0.2, v(0.05, -0.02, -0.06), "in_out"),
                     (0.5, v(-0.05, -0.02, -0.06), "in_out"), (0.8, v(0.05, -0.02, -0.06), "in_out"),
                     (length, v(0, 0, 0), "in_out")),
        "pitch": ch((0.0, 0.0), (0.2, 10.0, "in_out"), (0.5, 10.0, "in_out"),
                    (0.8, 10.0, "in_out"), (length, 0.0, "in_out")),
        "yaw": ch((0.0, 0.0), (0.2, 8.0, "in_out"), (0.5, -8.0, "in_out"),
                  (0.8, 8.0, "in_out"), (length, 0.0, "in_out")),
    }, loop=True, blend_in=0.08, blend_out=0.08)

    # A bundle: opened, the hand turning it over.
    length = 1.0
    add("punchy.use.bundle", length, {
        "offset": ch((0.0, v(0, 0, 0)), (0.25, v(0.02, 0.04, 0.04), "in_out"),
                     (0.75, v(0.02, 0.04, 0.04)), (length, v(0, 0, 0), "in")),
        "pitch": ch((0.0, 0.0), (0.25, -14.0, "in_out"), (0.75, -14.0), (length, 0.0, "in")),
        "yaw": ch((0.0, 0.0), (0.25, 20.0, "in_out"), (0.75, 20.0), (length, 0.0, "in")),
    }, loop=True, blend_in=0.1, blend_out=0.1)

    # Inspecting an item: turning it in the hand, slowly.
    for stem, yaw, roll in (("sword", 26.0, -10.0), ("pickaxe", -18.0, 14.0), ("other", 16.0, 6.0)):
        length = 2.4
        add(f"punchy.inspect.{stem}", length, {
            "offset": ch((0.0, v(0, 0, 0)), (0.3, v(0.02, 0.03, 0.03), "in_out"),
                         (2.1, v(0.02, 0.03, 0.03), "in_out"), (length, v(0, 0, 0), "in_out")),
            "pitch": ch((0.0, 0.0), (0.3, -12.0, "in_out"), (1.2, -16.0, "in_out"),
                        (2.1, -12.0, "in_out"), (length, 0.0, "in_out")),
            "yaw": ch((0.0, 0.0), (0.6, yaw, "in_out"), (1.8, yaw * 0.6, "in_out"),
                      (length, 0.0, "in_out")),
            "roll": ch((0.0, 0.0), (0.6, roll, "in_out"), (1.8, roll * 0.5, "in_out"),
                       (length, 0.0, "in_out")),
        }, loop=True, blend_in=0.2, blend_out=0.2)

    # Riptide's spin.
    add("punchy.attack.riptide", 0.6, {
        "offset": ch((0.0, v(0, 0, 0)), (0.2, v(0.0, 0.04, -0.06), "in_out"),
                     (0.4, v(0.0, 0.0, -0.02), "in_out"), (0.6, v(0, 0, 0), "in_out")),
        "yaw": ch((0.0, 0.0), (0.6, 360.0, "in_out")),
        "pitch": ch((0.0, 0.0), (0.3, -10.0, "in_out"), (0.6, 0.0, "in_out")),
        "roll": ch((0.0, 0.0), (0.3, 14.0, "in_out"), (0.6, 0.0, "in_out")),
    }, loop=False, blend_in=0.06, blend_out=0.1)

    # Jumping: the hand comes up as the player leaves the ground.
    swing("punchy.jump", 0.3, ([0.0, 0.03, 0.0], -12.0, 0.0, 0.0),
          ([0.0, 0.06, -0.02], -20.0, 0.0, 0.0), ([0.0, 0.02, 0.0], -4.0, 0.0, 0.0),
          blend_out=0.1)

    # Landing: a dip, deeper and with a squash on a hard one.
    swing("punchy.land.soft", 0.28, ([0.0, 0.0, 0.0], 0.0, 0.0, 0.0),
          ([0.0, -0.05, 0.0], 12.0, 0.0, 0.0), ([0.0, -0.01, 0.0], 2.0, 0.0, 0.0),
          blend_out=0.1)
    swing("punchy.land.hard", 0.4, ([0.0, 0.02, 0.0], -6.0, 0.0, 0.0),
          ([0.0, -0.12, 0.0], 24.0, 0.0, 0.0), ([0.0, -0.03, 0.0], 6.0, 0.0, 0.0),
          scale=0.94, blend_out=0.14)


# --------------------------------------------------------------------------
# the item table
# --------------------------------------------------------------------------

ITEMS = {
    "_comment": "What each item is, and how a held item should be animated. "
    "A pack may ship its own items.json; this is the table the mod ships.",
    "classes": {
        "sword": {"patterns": ["minecraft:*_sword"]},
        "axe": {"patterns": ["minecraft:*_axe"]},
        "pickaxe": {"patterns": ["minecraft:*_pickaxe"]},
        "shovel": {"patterns": ["minecraft:*_shovel"]},
        "hoe": {"patterns": ["minecraft:*_hoe"]},
        "shears": {"patterns": ["minecraft:shears", "minecraft:brush"]},
        "bow": {"patterns": ["minecraft:bow"]},
        "crossbow": {"patterns": ["minecraft:crossbow"]},
        "trident": {"patterns": ["minecraft:trident"]},
        "spear": {"patterns": ["minecraft:*_spear"]},
        "shield": {"patterns": ["minecraft:shield"]},
        "map": {"patterns": ["minecraft:filled_map", "minecraft:map"]},
        "block": {"patterns": [
            "minecraft:*_block", "minecraft:*_stairs", "minecraft:*_slab",
            "minecraft:*_log", "minecraft:*_planks", "minecraft:*_leaves",
            "minecraft:*_ore", "minecraft:*_wool", "minecraft:*_terracotta",
            "minecraft:*_concrete", "minecraft:*_glass", "minecraft:*_pane",
            "minecraft:*_fence", "minecraft:*_door", "minecraft:*_button",
            "minecraft:*_pressure_plate", "minecraft:*_torch", "minecraft:*_sapling",
        ]},
        "food": {"patterns": [
            "minecraft:apple", "minecraft:bread", "minecraft:cooked_*",
            "minecraft:golden_apple", "minecraft:melon_slice", "minecraft:carrot",
            "minecraft:potato", "minecraft:beetroot", "minecraft:beetroot_soup",
            "minecraft:chorus_fruit", "minecraft:spider_eye", "minecraft:rotten_flesh",
            "minecraft:chicken", "minecraft:beef", "minecraft:porkchop",
            "minecraft:mutton", "minecraft:rabbit", "minecraft:cod", "minecraft:salmon",
            "minecraft:sweet_berries", "minecraft:glow_berries", "minecraft:dried_kelp",
            "minecraft:enchanted_golden_apple", "minecraft:cookie", "minecraft:pumpkin_pie",
            "minecraft:honey_bottle",
        ]},
        "drink": {"patterns": ["minecraft:milk_bucket", "minecraft:honey_bottle"]},
        "potion": {"patterns": ["minecraft:potion", "minecraft:splash_potion",
                                "minecraft:lingering_potion"]},
        "swinging": {"patterns": [
            "minecraft:lantern", "minecraft:soul_lantern", "minecraft:torch",
            "minecraft:soul_torch", "minecraft:campfire", "minecraft:soul_campfire",
            "minecraft:end_rod", "minecraft:chain", "minecraft:amethyst_cluster",
        ]},
    },
    # Items that are never animated, whatever else is said about them.
    "blacklist": {"items": []},
    # Items whose first-person use animation the mod should override.
    "use_animation": {
        "minecraft:milk_bucket": "drink",
        "minecraft:honey_bottle": "drink",
    },
}


# --------------------------------------------------------------------------
# writing
# --------------------------------------------------------------------------


def fmt(value):
    """JSON for one value, with vectors and short objects kept on one line."""
    if isinstance(value, list):
        return "[" + ", ".join(fmt(item) for item in value) + "]"
    if isinstance(value, dict):
        inner = ", ".join(f'"{k}": {fmt(x)}' for k, x in value.items())
        return "{" + inner + "}"
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, str):
        return json.dumps(value)
    if isinstance(value, float):
        if value == int(value) and abs(value) < 1e6:
            return str(int(value))
        return repr(value)
    return str(value)


def render(clip):
    lines = ["{", f'  "id": "{clip["id"]}",', f'  "length": {fmt(clip["length"])},',
             f'  "loop": {fmt(clip["loop"])},', f'  "blend_in": {fmt(clip["blend_in"])},',
             f'  "blend_out": {fmt(clip["blend_out"])},']
    if clip["hand"] != "main":
        lines.append(f'  "hand": "{clip["hand"]}",')
    lines.append('  "channels": {')
    names = list(clip["channels"].items())
    for index, (name, keys) in enumerate(names):
        comma = "," if index + 1 < len(names) else ""
        body = ", ".join(f'"{t}": {fmt(x)}' for t, x in keys.items())
        lines.append(f'    "{name}": {{{body}}}{comma}')
    lines.append("  }")
    lines.append("}")
    return "\n".join(lines) + "\n"


def file_name(clip_id):
    return clip_id.replace("punchy.", "").replace(".", "_") + ".json"


def main():
    build_base()
    build_attacks()
    build_dig()
    build_actions()

    os.makedirs(CLIP_DIR, exist_ok=True)
    for stale in os.listdir(CLIP_DIR):
        if stale.endswith(".json"):
            os.remove(os.path.join(CLIP_DIR, stale))

    entries = []
    for clip_id in sorted(CLIPS):
        clip = CLIPS[clip_id]
        name = file_name(clip_id)
        with open(os.path.join(CLIP_DIR, name), "w") as out:
            out.write(render(clip))
        entries.append((clip_id, name))

    with open(ITEMS_PATH, "w") as out:
        json.dump(ITEMS, out, indent=2, sort_keys=True)
        out.write("\n")

    with open(RUST, "w") as out:
        out.write("""//! The mod's own clips and item table, compiled in.
//!
//! Written by `tools/gen_clips.py` from the files in `native-mods/punchy/mixins/punchy/engine/data/clips/`; do not
//! edit by hand. A pack may replace any clip by shipping a file with the same
//! id, and the engine reads that file over these.

""")
        out.write("/// One clip: its id and its bytes.\n")
        out.write("pub const CLIPS: &[(&str, &[u8])] = &[\n")
        for clip_id, name in entries:
            out.write(f'    ("{clip_id}", include_bytes!("../data/clips/{name}")),\n')
        out.write("];\n\n")
        out.write("/// The item table the mod ships.\n")
        out.write('pub const ITEMS: &[u8] = include_bytes!("../data/items.json");\n')
        out.write("""
/// Every clip this mod ships, as `Engine::new` wants them.
pub fn all() -> Vec<(&'static str, &'static [u8])> {
    CLIPS.to_vec()
}
""")

    print(f"wrote {len(entries)} clips to {CLIP_DIR} and items.json to {DATA_DIR}")
    print(f"wrote {RUST}")
    missing = [c for c in CLIPS if c.startswith("punchy.base.")]
    print("base clips:", ", ".join(sorted(missing)))


if __name__ == "__main__":
    sys.exit(main())

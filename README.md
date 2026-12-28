# Punchy! for Horizon

A clean-room reimplementation of [Punchy!](https://modrinth.com/mod/punchy-fpa) — the
first-person hand animation mod — as a **Horizon native mod** for
[Horizon Android](https://github.com/GoyDevv/Horizon-Android) (Minecraft Java 26.3).

Punchy! is ARR-licensed. Nothing here is copied from it: no jars, no textures, no
animation files. What is reimplemented is the *behaviour* — visible hands, a state
machine that picks an animation, a lantern that swings as you move — and the data
files that drive it are written from scratch.

## What it does

* **Visible first-person hands** that follow your movement instead of sitting still.
* **Attack combos**: up to six swings per tool, mirrored and varied, with a critical
  hit variant when you strike while falling.
* **Digging per tool**: a shovel digs, a pickaxe swings forward, an axe chops from
  the side — each with a start, a loop and an end.
* **Placing, using, eating, drinking, blocking, drawing a bow, charging a crossbow,
  throwing a trident or spear, raising a spyglass or a horn, sweeping a brush,
  opening a bundle.**
* **Inspect key** (rebindable in Controls, `V` by default): turn the held item in
  your hand and look at it.
* **Held-item physics**: a lantern, torch or end rod swings on a pendulum as you
  walk, sprint, jump, fall and land; the hand also lags a little behind a turning
  view.
* **Jump and land** animations, soft and hard.
* **Riptide**'s spin.
* **Options > Mods settings page**: every one of those on or off, plus intensity,
  animation speed, hand scale and a hand position preset. Everything is kept in the
  mod's own folder, so it survives a restart.

## Layout

```
native-mods/punchy/                 the bundle Horizon's build service compiles
  horizon-mixin.toml                the manifest: the crate, the module, the injections
  horizon-native.json               the launcher's index entry for the bundle
  mixins/punchy/
    punchy.rs                       the glue: the game's state into a frame, the pose back out
    *.rs                            one helper per injection
  engine/                           the engine: Punchy!'s behaviour with nothing of Minecraft in it
    Cargo.toml                      no dependencies, on purpose (see below)
    src/                            clips, the state machine, physics, settings, the JSON reader
    data/
      clips/*.json                  the 93 built-in animations
      items.json                    what each item is, and how it is animated
tools/
  gen_clips.py                      writes the clips and `engine/src/clips.rs`
  check_clips.py                    reads them back the way the engine does, and checks every id
```

### Why a separate crate

A bundle's own crate is staged as `native-crates/<mod>/<crate>/` and added to
`horizon-client`'s dependencies, so the helpers can call it as `punchy_engine::…`.
It may not depend on `horizon-client` (Cargo forbids the cycle), nor on any path or
git crate, and it may only name crates Horizon's own `Cargo.lock` already has —
otherwise the build refuses it with `E_CRATE_DEPENDENCY`. So the engine has **no
dependencies at all**: it reads its own JSON, does its own matrix maths and keeps
its own tests. That also means it can be tested on any machine:

```sh
cargo test -p punchy-engine
```

### The glue

`mixins/punchy/punchy.rs` is injected into `crates/horizon-client/src/game.rs` as
`crate::game::punchy`, which is what lets it read the game's own fields. Once per
frame it builds a `Frame` — how the player is moving, what each hand holds, what the
buttons are doing — and hands it to the engine; the engine answers with one `Pose`
per hand. The helpers in `mixins/punchy/*.rs` are the injections themselves: the
Options > Mods row, the settings page, the settings clicks, the frame, the key, and
the hand's pose.

### How the pose reaches the hand

Horizon's documented way is the `render_hand_pose` hook (API 369): a mod adds to the
hand's translation, rotation and scale, in hand view space, before the game's own
hand and item poses. That is the hook this bundle injects.

**The Android snapshot this was written against (`23ac685`) defines that hook and
documents it, but nothing in its hand draw calls it** — `native_render_hand_pose`
exists in `game/native_hooks.rs`, is listed in `native-hooks.json` and described in
`docs/native-mods.md`, and has no call site. A bundle that only used the hook would
therefore animate nothing there.

So the bundle also injects the same pose at the two places that snapshot builds the
hand's matrix — `first_person::item_pose` and `first_person::player_arm_pose`, both
`RETURN` injections — plus a `HEAD` on `Game::hand_geometry` that records which arm
the main hand is on, which those two need to tell the hands apart. The hook sets a
flag for the frame and the matrix path stands down when it sees it, so a Horizon
build that *does* wire the hook gets the pose once, through the hook.

Those three are raw targets, not hook points: a Horizon that renames
`hand_geometry`, `item_pose` or `player_arm_pose` fails the build with the
compiler's error. That is deliberate — the pose has to land somewhere, and a silent
no-op is worse than a build that says so.

## Data files

Every animation is a JSON file, in the same two shapes an author writes for
Punchy!: the flat `channels` form, or a Blockbench export's `bones` form. A clip is
five channels — `offset` in blocks, `pitch`/`yaw`/`roll` in degrees, `scale` — over
a length in seconds, with an optional `hand` (`main`, `off` or `both`),
`blend_in`/`blend_out`, and `loop`.

```json
{
  "id": "punchy.attack.sword.1",
  "length": 0.34,
  "loop": false,
  "blend_in": 0.04,
  "blend_out": 0.06,
  "channels": {
    "offset": {"0.000": [0, 0, 0], "0.068": {"value": [0.1, 0.02, -0.02], "ease": "out"}},
    "pitch":  {"0.000": -22, "0.153": {"value": 26, "ease": "in"}}
  }
}
```

A keyframe's value may also be an object, `{"value": …, "ease": "in_out"}`, to bend
the curve into it; `ease` is one of `linear`, `in`, `out`, `in_out`, `step`.

A player's pack replaces a clip by shipping a file with the same id, and the engine
reads it over these (`PackSet` layers files in order, last wins). The built-in set
is compiled in with `include_bytes!`, because a bundle's top-level `data/` folder is
retired under the prebuilt-SDK route — the clips live under the *crate's* `data/`,
which the launcher's index allows and the crate's `include_bytes!` can reach.

To change the curves, edit `tools/gen_clips.py` and run:

```sh
python3 tools/gen_clips.py    # writes engine/data/clips/*.json and engine/src/clips.rs
python3 tools/check_clips.py  # reads them back the way the engine does
```

`check_clips.py` also works out every clip id the state machine can ask for and
fails if one is missing, so a renamed clip can't quietly leave a hand still.

## Installing

The bundle is `native-mods/punchy/`: an unpacked `.hnmod`, with
`horizon-native.json` beside `mixins/punchy/`, where `horizon-mixin.toml`, the
helpers and `engine/` live. `[[crate]] path = "engine"` is relative to that bundle
folder, which is why the crate sits inside it.

Pack it:

```sh
python3 tools/pack.py          # writes punchy.hnmod
```

The archive has the manifest at its root and the bundle under `mixins/punchy/`, and
the packer checks the launcher's rules before writing: at most 512 entries, at most
64 MiB expanded, no path the index would refuse, and every file one of the kinds a
bundle may carry.

Then either open `punchy.hnmod` with Horizon (it lands in the instance's
`horizon-native-mods/`), or drop it there yourself, and press **Compile** on its row
in Options > Mods. On a phone that sends the bundle to Horizon's build service and
swaps in the library it returns at the next start; on a computer the launcher builds
the game with it (`horizon-launcher native-build --trust-native-code`). Options >
Mods then lists it as **Punchy 0.1.0**, with its settings page.

`horizon-native.json`'s `horizon` and `mixins` are the two revisions the bundle was
written against — the Android branch and horizon-mixins — and `hooks` is the native
hook API it needs (369, for `render_hand_pose`). The launcher rewrites the two
hashes when it indexes the bundle.

## Scope

Done: hands, attack combos and crits, per-tool digging, placing, every use
animation, inspect, lantern physics, turn lag, jump and land, Riptide, the settings
page, the data files, and the item table.

Not done, and deliberately left out rather than half-built: Better Combat combos,
Sword Blocking, First Person Model and Crawl compatibility, and enchant-table
particles. The settings page has switches for the first two, off by default, so a
later build can wire them without changing the page.

## Testing

The engine is a plain library with no game in it, so its tests run anywhere:

```sh
cargo test -p punchy-engine
```

They cover the clip parser (both file shapes, easing, looping, the seam), the state
machine (base crossfades, combo order and reset, crits, dig phases, eat, shield,
inspect, jump and land, lantern swing, turn lag, the master switch, blacklists, a
missing clip, a bad file, settings round-tripping, pack keys, use animations,
Riptide, clip-id fallbacks, per-action toggles, intensity scaling, and that a pose
never leaves the hook's limits), the physics (spring stability, the pendulum's
limit), the pack layering and the JSON reader.

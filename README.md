# Mimi's Police Overhaul

Mimi's police mod for PengVIn, a native Linux mod rebuilt in Rust from
[Mimis-police-overhall](https://github.com/Mimiasfff/Mimis-police-overhall).

- **Speeding police**: drive past an officer above the limit and they give you a star. Keep
  speeding and a second one follows (5 seconds by default).
- **Speed modes**: *Fixed speed* uses one speed everywhere (80 mph by default). *Road limit*
  follows the road you are on, with a margin over it (5 mph by default).
- **Highway cameras**: speed cameras stand beside highways, up to 70 of them, 1.5 km apart. Pass one
  speeding and it prints a ticket. **Camera fines** are off by default, so it's only a warning;
  switch them on and it takes the **fine amount** from your cash ($50 to $1,000).
- **Cameras on the map**: each camera shows on the map once you have driven within 250 m of it, so
  none appears in the fog of war. They get their own **Speed cameras** row in the pause map's
  left-hand bar and their own icon (changeable in the menu). **Unlock camera locations** in
  the HUD page shows every camera found so far at once; **Relock camera locations** hides them again.
  The main page shows the **nearest camera**'s distance and direction, and **Mark nearest camera**
  puts the game's waypoint on it.
  **Scan whole map** looks for camera spots on every highway at once (about 15 seconds) instead of
  as you drive; they stay hidden until you unlock them or drive near. This part needs
  [VISE](https://github.com/letilav0/VISE) installed and switched on; the rest of the mod works
  without it.
- **Analogue speedometer**: Mimi's dial in the bottom right while you drive.
- **Police speed gun**: when you pass an officer, it shows the speed they recorded.
- **Traffic scanner**: **F7**, or **LB + Right** on a controller, reads the speed and distance of
  the car you aim at. Press it again to stop.
- **Personal best**: your top driving speed is kept.

## The menu

**F6**, or **LB + Left** on a controller, opens Mimi's Police menu, laid out like Kerosene's:

- **Arrows** or the **D-pad** move and change values, **Enter** or **A** selects, **Backspace**,
  **Esc** or **B** goes back and closes it.
- **Speeding rules**: penalties on or off, speed mode, margin, fixed speed, detection distance,
  second star, height difference and highway cameras.
- **HUD**: the speedometer, the speed gun and debug logging.
- The traffic scanner, your personal best, the cameras found and **Restore defaults**.

PengVIn keeps your choices between sessions. The same rules are also in
**Pause → Settings → Mods**, where the menu and scanner keys can be changed.

## Build

```bash
cargo build --release
```

It builds against PengVIn's mod SDK in `~/.local/share/PengVIn/build/crates/pengvin-mod`. Install
by copying `target/release/libmimi_police.so`, `mod.toml` and `README.md` into
`~/.local/share/PengVIn/mods/mimi-police/`, then switch it on in the launcher's Mods page.

Not in this version yet: the ticket photo, BuckMe payments and the Super secret tab.

## Credits

`scripts/lib/` holds VISE's `game_ui` helpers, MIT licensed by letilav0 and contributors
(`scripts/lib/VISE-LICENSE.txt`).

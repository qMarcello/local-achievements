# Local Achievements

![Local Achievements](assets/banner.png)

Achievements for **GTA VI on PC** (VODKA, LarpCity and other builds), kept on **your PC only**.
A mod: one `local_achievements.dll` in the `mods` folder.

**Made by [Kindeeer](https://github.com/Kindeeer).** GPL-3.0-or-later.

- **Unlock notices** with a sound: a platinum one, and a count when several land at once.
- **The list on F7** (or the Xbox / PS button): unlocked and locked, progress bars, points, percent, dates, tabs and search.
- **Pads:** Xbox, DualSense, DualShock 4 (USB and Bluetooth); the prompts follow the pad you use. Keyboard and mouse too.
- **Polish and English**, picked from the game's language (or Windows').
- **No account, no network, no keys.** Nothing goes to Xbox Live or anywhere else.
  Game saves are never opened. Progress comes only from what the game itself reports.

| | |
|---|---|
| ![List](assets/gallery-1-list.png) | ![Pad](assets/gallery-2-pad.png) |
| ![Search](assets/gallery-3-search.png) | ![Notices](assets/gallery-5-notices.png) |

## Install

1. Close the game.
2. Download `local-achievements-<version>.zip` from [Releases](../../releases) and unzip it into your emulator's folder
   (where `vodka.exe` is), so that you have `mods\local_achievements.dll`.
3. Start the game. Press **F7**.

Play in **borderless window** mode: the overlay is a window over the game and may not show in exclusive fullscreen.

To turn it off, delete `mods\local_achievements.dll`.

## Files

Everything is in `mods\local-achievements\`:

| File | What |
|---|---|
| `achievements.txt` | Your progress. |
| `achievements.ini` | Settings: `language` (auto / en / pl), `key` (F7), popup position, seconds, sound, colour. Made on the first start. |
| `achievements-names.txt` | Your own names and descriptions (`12=Name \| Description \| 20`). `achievements-names-en.txt` / `-pl.txt` for one language. |
| `achievements-icons\<number>.png` | Your own icons, if you want pictures in place of the trophy. |
| `achievement.wav`, `achievement-platinum.wav` | Your own sounds, in place of the built-in ones. |
| `local-achievements.log` | What the mod did. Send it with a bug report. |

## How it works

At start the mod looks in the game's code for the routine that sends the game's achievement reports (by its bytes, not a fixed address,
so it can work on other game versions), and reads the reports there before they go on. If it is not found, the mod does nothing and says so in its log.
If the emulator already has these achievements built in, the mod stands aside so nothing shows twice.

## Known limits

- While the list is open, pad buttons also reach the game.
- Exclusive fullscreen may hide the overlay.
- Tested on VODKA 0.5.5 with GTA VI 1.0.2.1.

## Build

Windows, Rust (the version in `rust-toolchain.toml`) and the MSVC build tools:

```
cargo build --release -p local-achievements
```

The DLL is `target\release\local_achievements.dll`. GitHub Actions builds it on every push.

## Credits

- **Kindeeer**: this mod, the achievements code (also proposed to VODKA as [skuza-oss/vodka#501](https://github.com/skuza-oss/vodka/pull/501)).
- [VODKA](https://github.com/skuza-oss/vodka) by skuza (GPL-3.0-or-later): `crates/larp-formats` (its `gfx` part) and `crates/larp-opus` are taken from it unchanged.
- LarpCity [#3313](https://git.larpcity.xyz/larpcity/larp/pulls/3313) by **zorde23**: reading the progress from the game's report.
- LarpCity [#4686](https://git.larpcity.xyz/larpcity/larp/pulls/4686) by **Lucy (Amzi-01)**: the notice, list and chime design.
- [libopus](https://opus-codec.org) by Xiph.Org and others (BSD-3-Clause, `third-party/opus-1.5.2/COPYING`).
- The two sounds were synthesised for this mod (no samples).

No game files, icons or console sounds are in this repository.

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE). Copyright (C) 2026 Kindeeer.

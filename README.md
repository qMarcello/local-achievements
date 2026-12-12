# Local Achievements

![Local Achievements](assets/banner.png)

Achievements for **GTA VI on PC** (VODKA, LarpCity and other builds), kept on **your PC only**.
A mod: one `local_achievements.dll` in the `mods` folder.

**Made by [Kindeeer](https://github.com/Kindeeer).** GPL-3.0-or-later.

- **Unlock notices** with a sound: a platinum one, and a count when several land at once.
- **Notice styles:** Original, Xbox style (a round badge in a pill), PlayStation style (a cup coloured bronze, silver or gold by the points), Minimal and Glass (with a progress ring), and Custom: in its editor (Y / Triangle, or the Edit button) you pick the layout, the accent, the background, an effect (see-through or a glow) and whether the list takes the colours too. The mod's own drawings: no logos or console artwork.
- **The list on F7** (or the Xbox / PS button): unlocked and locked, progress bars, points, percent, dates, tabs and search (click it or just type; Ctrl+A selects all).
- **Settings in the game** (the gear: click it, press X / Square, or go up to it with the d-pad):
  - the key to open the list, alone or with Ctrl / Shift / Alt (such as Ctrl+Shift+A);
  - the Xbox / PS button or 2-3 pad buttons held together (such as LB+RB+Down); a Default button puts either back;
  - where notices show (the four corners, or the middle at the top or the bottom), with a sketch of the screen;
  - their style, with a sample in the settings; their seconds; their sound and its volume;
  - the language (the game's, Windows', or one you pick);
  - a copy of your progress, and putting the last copy back (press twice).
- **The game does not get the pad or keys while the list is open**, so you do not drive or shoot while you scroll.
- **Copies of your progress** are made at each start when it changed (`achievements.backup-<date>.txt`, the last 10 kept).
- **Looks of your own:** `themes\<name>.ini` sets the list's and the notices' colours (`themes\example-dusk.ini` shows how); pick it in the gear. Each built-in style also colours the list.
- **Pads:** Xbox, DualSense, DualShock 4 (USB and Bluetooth); the prompts follow the pad you use. Keyboard and mouse too.
  On a pad: the d-pad or stick chooses, LB / RB (L1 / R1) the tabs and the gear after them, LT / RT (L2 / R2) the next or previous section.
- **13 languages**, picked from the game's language (or Windows'): English, Polish, German, French, Italian, Spanish, Portuguese, Russian, Japanese, Korean, Chinese (Simplified and Traditional) and Turkish. Achievement names come in the languages they are publicly listed in (English, Polish, German, French, Italian, Spanish, Portuguese, Russian, Japanese); the others show the English names.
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
| `achievements.ini` | Settings (the custom style's are `custom_layout`, `custom_accent`, `custom_background`, `custom_effect`, `custom_list`): `language` (auto / windows / en / pl / de / fr / it / es / pt / ru / ja / ko / zh-hans / zh-hant / tr), `key` (F7, or Ctrl+Shift+A), `pad_button` (on / off / LB+RB+Down), `popup_position` (top-right / bottom-right / top-left / bottom-left / top / bottom), `popup_theme` (own / xbox / playstation / minimal / glass / custom, or a theme file's name), `popup_seconds`, `sound`, `volume` (10-100), `accent`, and the list's `list_scale` (70-130), `list_side` (middle / left / right) and `list_opacity` (50-100). Made on the first start; the gear writes it too. |
| `achievements.backup-<date>.txt` | Copies of your progress. |
| `themes\<name>.ini` | Looks of your own: `base` (a built-in style) and colours such as `accent`, `page`, `card`, `text`. |
| `achievements-names.txt` | Your own names and descriptions (`12=Name \| Description \| 20`). `achievements-names-en.txt` / `-pl.txt` / `-de.txt` ... for one language. |
| `achievements-icons\<number>.png` | Your own icons, if you want pictures in place of the trophy. |
| `achievement.wav`, `achievement-platinum.wav` | Your own sounds, in place of the built-in ones. |
| `local-achievements.log` | What the mod did. Send it with a bug report. |

## How it works

At start the mod looks in the game's code for the routine that sends the game's achievement reports (by its bytes, not a fixed address,
so it can work on other game versions), and reads the reports there before they go on. If it is not found, the mod does nothing and says so in its log.
If the emulator already has these achievements built in, the mod stands aside so nothing shows twice.

## Known limits

- If the Xbox button opens the Xbox Game Bar as well, turn that off in Windows: Settings → Gaming → Game Bar → "Open Game Bar using this button on a controller".
- Exclusive fullscreen may hide the overlay.
- Tested on VODKA 0.5.5 with GTA VI 1.0.2.1. VODKA 0.6.0 changes nothing the mod uses, but it is not tested on it yet.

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

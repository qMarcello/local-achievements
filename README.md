# Local Achievements

![Local Achievements](assets/banner.png)

Achievements for **GTA VI on PC** (VODKA, LarpCity and other builds), kept on **your PC only**.
One mod file: `local_achievements.dll` in the `mods` folder.

**Made by [Kindeeer](https://github.com/Kindeeer).** GPL-3.0-or-later. **[Download](../../releases/latest)**

[What's new](#whats-new-in-200) · [Install](#install) · [Controls](#controls) · [Settings](#settings) · [Languages](#languages) · [Files](#files) · [Known limits](#known-limits)

- **Unlock notices** with a sound: a platinum one, and a count when several land at once.
- **The list on F7** (or the Xbox / PS button): unlocked and locked, progress bars, points, percent, dates, tabs and search.
- **6 notice styles** that colour the list too, one of them your own.
- **Pads, keyboard and mouse**: the button prompts follow what you use.
- **13 languages.**
- **No account, no network, no keys.** Nothing goes to Xbox Live or anywhere else. Game saves are never opened: progress comes only from what the game itself reports.

## What's new in 2.0.0

- **Settings in the game**, behind the gear. No file to edit.
- **Notice styles**: Original, Xbox style, PlayStation style, Minimal, Glass, and Custom with its own editor.
- **The game does not get your pad or keys while the list is open.** In 1.0.0 the pad still reached the game.
- **13 languages**, up from 2.
- **Smooth notices**, however busy the game keeps the processor.
- **Your own keys**: combinations such as Ctrl+Shift+A, and pad buttons held together such as LB+RB+Down.
- **Six places for the notices**, and their time and volume.
- **Copies of your progress**, made by themselves and on request, and put back with two presses.
- **Pads**: L1 / R1 reach the gear, L2 / R2 jump between sections, and every button shows when you press it.

Coming from 1.0.0: replace `mods\local_achievements.dll`. Your progress and settings stay.

## Notice styles

![Notice styles](assets/gallery-5-notices.png)

| Style | What it looks like |
|---|---|
| **Original** | A card with the name, the points and a bar of how many you have. |
| **Xbox style** | A dark pill with a round badge. |
| **PlayStation style** | A compact banner with a bronze, silver or gold cup, by the points. |
| **Minimal** | Two lines of text beside a thin bar. |
| **Glass** | A tinted card with a progress ring. |
| **Custom** | Yours: the layout, 10 accent colours, 6 backgrounds, see-through or a glow. |

Each style also has its colours for the list:

![The list in each style](assets/gallery-6-looks.png)

The styles are the mod's own drawings: no logos or console artwork.

## Pictures

| | |
|---|---|
| ![The list](assets/gallery-1-list.png) | ![Pads](assets/gallery-2-pad.png) |
| ![Settings](assets/gallery-7-settings.png) | ![Custom style](assets/gallery-8-custom.png) |
| ![Search](assets/gallery-3-search.png) | ![On-screen keyboard](assets/gallery-4-keyboard.png) |

## Install

1. Close the game.
2. Download `local-achievements-<version>.zip` from [Releases](../../releases) and unzip it into your emulator's folder
   (where `vodka.exe` is), so that you have `mods\local_achievements.dll`.
3. Start the game. Press **F7**.

### Achievement Watcher Next

The mod also writes AW Next's Xbox 360 recompilation save to
`%USERPROFILE%\OneDrive\Documents\Grand Theft Auto VI\7952987A\SaveData\Achievements.json`.
In AW Next, add `%USERPROFILE%\OneDrive\Documents\Grand Theft Auto VI` under
**Settings → Folders** and enable **Xbox 360 Recomp** under **Settings → Consoles & ports**.
The file includes the achievement IDs, names, descriptions, points and unlock state.
AW Next reads it when it scans the folder; refresh its library after installing the mod.
Unlocks are exported as they happen. To use AW Next for notices without showing a second
notice from the mod, set `popup=off` in `mods\local-achievements\achievements.ini`.

Play in **borderless window** mode: the overlay is a window over the game and may not show in exclusive fullscreen.

To turn it off, delete `mods\local_achievements.dll`.

## Controls

| | Keyboard and mouse | Xbox | PlayStation |
|---|---|---|---|
| Open or close the list | F7 | Xbox button | PS button |
| Choose | arrows, mouse | d-pad, stick | d-pad, stick |
| Tabs, and the gear after them | Tab | LB / RB | L1 / R1 |
| Scroll a page, or the next section | PgUp / PgDn | LT / RT | L2 / R2 |
| Search | type, or click | Y | Triangle |
| Settings | the gear | X | Square |
| Back | Esc | B | Circle |

Works with Xbox pads, DualSense and DualShock 4, over USB and Bluetooth. The key and the pad button that open the list can be changed.

## Settings

Open the list and choose the gear:

- **Open with a key**: a key alone, or with Ctrl, Shift or Alt.
- **Open with the pad**: the Xbox / PS button, or 2-3 buttons held together. A Default button puts either back.
- **Where notices show**: the four corners, or the middle at the top or the bottom.
- **Notice style**, with a sample. On Custom, Y / Triangle or the Edit button opens its editor.
- **How long notices stay**, and their **sound** and volume.
- **Language**: the game's, Windows', or one you pick.
- **Back up** your progress, and **restore** the last copy.

A few more are only in `achievements.ini`: the list's size (`list_scale`), side (`list_side`) and opacity (`list_opacity`).

## Languages

![Languages](assets/gallery-9-languages.png)

Picked from the game's language, from Windows', or by you in the settings.

| Language | `language =` | Menus | Achievement names |
|---|---|:---:|:---:|
| English | `en` | ✅ | ✅ |
| Polski (Polish) | `pl` | ✅ | ✅ |
| Deutsch (German) | `de` | ✅ | ✅ |
| Français (French) | `fr` | ✅ | ✅ |
| Italiano (Italian) | `it` | ✅ | ✅ |
| Español (Spanish) | `es` | ✅ | ✅ |
| Português (Portuguese) | `pt` | ✅ | ✅ |
| Русский (Russian) | `ru` | ✅ | ✅ |
| 日本語 (Japanese) | `ja` | ✅ | ✅ |
| 한국어 (Korean) | `ko` | ✅ | in English |
| 简体中文 (Simplified Chinese) | `zh-hans` | ✅ | in English |
| 繁體中文 (Traditional Chinese) | `zh-hant` | ✅ | in English |
| Türkçe (Turkish) | `tr` | ✅ | in English |

Something sounds wrong in your language? Open an issue.

## Files

Everything is in `mods\local-achievements\`:

| File | What |
|---|---|
| `achievements.txt` | Your progress. |
| `achievements.backup-<date>.txt` | Copies of your progress, made at each start when it changed. The last 10 are kept. |
| `achievements.ini` | Settings. The gear writes it; every line is explained in it. |
| `themes\<name>.ini` | Looks of your own: `base` (a built-in style) and colours such as `accent`, `page`, `card`, `text`. `themes\example-dusk.ini` shows how. |
| `achievements-names.txt` | Your own names and descriptions (`12=Name \| Description \| 20`). `achievements-names-en.txt` / `-pl.txt` / `-de.txt` ... for one language. |
| `achievements-icons\<number>.png` | Your own icons, if you want pictures in place of the trophy. |
| `achievement.wav`, `achievement-platinum.wav` | Your own sounds, in place of the built-in ones. |
| `local-achievements.log` | What the mod did. Send it with a bug report. |

<details>
<summary>Every setting in <code>achievements.ini</code></summary>

| Setting | Values |
|---|---|
| `language` | `auto` (the game's), `windows`, or a code from the table above |
| `key` | `F7`, or a combination such as `Ctrl+Shift+A` |
| `pad_button` | `on`, `off`, or buttons such as `LB+RB+Down` |
| `popup`, `sound` | `on`, `off` |
| `popup_position` | `top-right`, `top-left`, `bottom-right`, `bottom-left`, `top`, `bottom` |
| `popup_theme` | `own`, `xbox`, `playstation`, `minimal`, `glass`, `custom`, or a theme file's name |
| `popup_seconds`, `volume` | seconds, and 10-100 |
| `accent` | a colour such as `#6BBF3A` |
| `custom_layout`, `custom_accent`, `custom_background`, `custom_effect`, `custom_list` | the Custom style, as its editor sets it |
| `list_scale`, `list_side`, `list_opacity` | 70-130, `middle` / `left` / `right`, 50-100 |

</details>

For Achievement Watcher Next, the mod also writes `%USERPROFILE%\OneDrive\Documents\Grand Theft Auto VI\<title ID>\SaveData\Achievements.json` (`7952987A` for this title). That file uses AW Next's Xbox 360 recompilation format and is updated as progress changes.

## How it works

At start the mod looks in the game's code for the routine that sends the game's achievement reports (by its bytes, not a fixed address,
so it can work on other game versions), and reads the reports there before they go on. If it is not found, the mod does nothing and says so in its log.
If the emulator already has these achievements built in, the mod stands aside so nothing shows twice.
For Achievement Watcher Next, the mod exports its list and unlocks to `%USERPROFILE%\OneDrive\Documents\Grand Theft Auto VI\<title ID>\SaveData\Achievements.json`, the format AW Next reads for Xbox 360 recompilations. This stays local; the mod does not sign in to Xbox or send unlocks to an account.

## Known limits

- If the Xbox button opens the Xbox Game Bar as well, turn that off in Windows: Settings → Gaming → Game Bar → "Open Game Bar using this button on a controller".
- Exclusive fullscreen may hide the overlay.
- Tested on VODKA 0.5.5 with GTA VI 1.0.2.1. Not tested on VODKA 0.6.0 yet.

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
- The two built-in sounds were synthesised for this mod (no samples).

Not affiliated with Rockstar Games, Take-Two, Microsoft or Sony.

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE). Copyright (C) 2026 Kindeeer.

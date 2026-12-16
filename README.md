<div align="center">

# seraph

> Enhanced fork of [rmcl](https://github.com/objz/rmcl) - mostly for my own personal use.

[![Contributors][contributors-shield]][contributors-url]
[![Forks][forks-shield]][forks-url]
[![Stargazers][stars-shield]][stars-url]
[![Issues][issues-shield]][issues-url]
[![GPL-3.0 License][license-shield]][license-url]

Rust based Minecraft CLI/TUI launcher

![screenshot](assets/screenshot.png)

![modpage](assets/modpage.png)

[Report Bug](https://github.com/xsyanic/seraph/issues) · [Request Feature](https://github.com/xsyanic/seraph/issues)

</div>

---

## about

we all love TUIs. and we all know the official Minecraft launcher is not exactly a joy to use (performance wise; no hatespeech here). so here's rmcl, a fully featured Minecraft launcher that lives in your terminal. written in Rust.

it does everything you'd expect from a launcher.

![showcase](assets/showcase.gif)

## features
| Mod Loader | Supported |
|------------|-----------|
| Vanilla    | ✅ |
| Fabric     | ✅ |
| Forge      | ✅ |
| NeoForge   | ✅ |
| Quilt      | ✅ |
| LiteLoader | ❌ |
| Rift       | ❌ |


### modpacks and accounts

Browse Modrinth and CurseForge modpacks or import Modrinth, CurseForge, and MultiMC/Prism archives (including GTNH packs in that format). Direct imports accept a local archive, Modrinth URL, or Modrinth project slug. CurseForge requires a build-time [API key](#curseforge-api). Multiple Microsoft accounts and offline accounts are supported.

---

## installation

[![GitHub release](https://img.shields.io/github/v/release/xsyanic/seraph?style=for-the-badge&logo=github)](https://github.com/xsyanic/seraph/releases)

---

## navigation

Use `Ctrl` + arrow keys to move between the Instances, Content, Accounts,
Settings, and Overview panels. In Content, use plain `Left` / `Right` or `h` / `l`
to switch tabs, and `Tab` to switch between installed content and discovery.

Content can be installed, updated, removed, or enabled/disabled while a game is
running. Mods normally apply on the next launch; packs and configs may reload
live, and the operating system can still reject changes to open files. Instance
deletion, renaming, world deletion/renaming, runtime changes, and whole-modpack replacement require stopping it.

## exporting modpacks

Export modpacks from the TUI or CLI as CurseForge (`curseforge`, the default),
Modrinth (`mrpack`) or MultiMC/Prism (`mmc`) archives.

```sh
rmcl export "My Instance" --format curseforge --output pack.zip
```

Worlds, logs and personal settings are excluded by default. Add files with
repeatable `--include` options. CurseForge and Modrinth reference matching downloads;
`--bundle-unmatched` allows copying unmatched content after you check redistribution
permissions. MultiMC/Prism bundles files and works offline.

Choose a new output path outside the game folder. For standalone folders, use
`--directory` instead of an instance name; see `rmcl export --help` for options.

## authentication

rmcl uses its own Microsoft client ID for Minecraft account authentication.

Authentication is performed through Microsoft’s official services.

## CurseForge API

Git, source, and Cargo builds use rmcl's dedicated API key unless `CURSEFORGE_API_KEY` is set at compile time. An empty or whitespace-only override disables CurseForge.
Use of the API is subject to the [CurseForge 3rd Party API Terms and Conditions](https://support.curseforge.com/en/support/solutions/articles/9000207405-curse-forge-3rd-party-api-terms-and-conditions).
Keys supplied for rmcl are for rmcl builds only. Forks, rebranded applications,
and unrelated projects must use their own key. Keys included in source or compiled
binaries are extractable; do not publish a private key.

---

## where things live

### config & data

settings, accounts, instances, and cached game metadata.

| what | Linux | macOS | Windows |
|---|---|---|---|
| config (`config.toml`, `theme.toml`, `accounts.json`) | `~/.config/rmcl/` | `~/Library/Application Support/rmcl/` | `%APPDATA%\rmcl\` |
| instances | `~/.local/share/rmcl/instances/` | `~/Library/Application Support/rmcl/instances/` | `%APPDATA%\rmcl\instances\` |
| metadata (versions, libraries, assets, loader profiles) | `~/.local/share/rmcl/meta/` | `~/Library/Application Support/rmcl/meta/` | `%APPDATA%\rmcl\meta\` |

These are default locations. On Linux, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, and
`XDG_CACHE_HOME` override the corresponding base directories. Instance and metadata
paths can also be changed in `config.toml`.

each instance has an `instance.json` for its config and a `minecraft/` directory with the actual game files.

Launcher settings saved through the TUI apply immediately, except changes to
`instances_dir`, `meta_dir`, and `image_protocol`, which require a restart.
Settings files opened through rmcl's editor shortcut are reloaded after saves;
otherwise, restart rmcl after editing `config.toml` externally. When neither global nor instance
`java_path` is set, rmcl selects Java automatically. Global JVM arguments and
environment variables are applied before per-instance values. Instances can
explicitly inherit the launcher window mode and resolution defaults.

```toml
[general]
check_modpack_updates = true
check_content_updates = true

[defaults]
memory_min = "512M"
memory_max = "2G"
jvm_args = []
environment = {}
window_mode = "windowed"
resolution = [854, 480]

[ui]
image_protocol = "auto"
hidden_shortcut_hints = [] # all, main, instances, content, accounts, settings, popups

[content]
preferred_provider = "modrinth"
preferred_provider_only = false
ask_on_provider_conflict = true
```

Use `hidden_shortcut_hints = ["main"]` to keep only popup guides,
`["all"]` to hide every guide, or list individual areas to hide them selectively.

### logs

launcher logs are per-session and contain rmcl's own output. instance launch logs capture game stdout/stderr per launch.

| what | Linux | macOS | Windows |
|---|---|---|---|
| launcher logs | `~/.cache/rmcl/` | `~/Library/Caches/rmcl/` | `%LOCALAPPDATA%\rmcl\` |
| instance launch logs | `<instances>/<name>/minecraft/logs/launches/` | same | same |

---

## performance

the following measurements were taken from a release build on a Linux development system. they are intended as a practical reference, since terminal, window size, content count, and hardware all affect the result.

### idle instance list

over a `60` second sample, the instance list used `497.81 ms` of CPU time. that is about `0.83%` of one CPU core. resident memory was `15.1 MiB`.

### idle mods list

with a populated mods list and its icons loaded, a `60` second sample used `664.77 ms` of CPU time. that is about `1.11%` of one CPU core. resident memory was `67.2 MiB`, with a peak of `69.9 MiB`.

### scrolling mods list

continuously scrolling through the populated mods list used `1000.02 ms` of CPU time over 30 seconds. that is about `3.33%` of one CPU core.

In comparison, the Modrinth AppImage used approximately `14-30%` of a CPU core and about `327 Mib` of memory while browsing the mod list.

---

## themes

rmcl ships with 10 built-in themes:

`catppuccin` · `dracula` · `nord` · `gruvbox` · `one-dark` · `solarized` · `tailwind` · `tokyo-night` · `rose-pine` · `terminal`

pick one in `~/.config/rmcl/theme.toml`:

```toml
theme = "gruvbox"
border_style = "rounded"   # rounded | plain | double | thick
```

### custom themes

drop a TOML file in `~/.config/rmcl/theme/` and reference it by name, or point `theme` at an absolute path. keys are flat and top level, don't nest them under `[theme]`. only `name`, `id` and `accent` are required, the rest falls back to a default:

```toml
# ~/.config/rmcl/theme/my-theme.toml
name = "My Theme"
id = "my-theme"

accent = { Rgb = [249, 115, 22] }
accent_dim = "#7f5539"
text = "#cdd6f4"
text_dim = "DarkGray"
text_bright = "#ffffff"
success = "#a6e3a1"
error = "#f38ba8"
warning = "#f9e2af"
info = "#89dceb"
diff_added = "#a6e3a1"
diff_removed = "#f38ba8"
diff_context = "DarkGray"
border = "#585b70"
surface = "#313244"
background = "#1e1e2e"
```

then set `theme = "my-theme"` in `theme.toml`.

colors accept `"#f97316"`, ANSI names (`"Red"`, `"LightBlue"`), `{ Rgb = [r, g, b] }` or `{ Indexed = n }`.

note that `[custom]` in `theme.toml` overrides colors of the selected theme, whether built-in or loaded from a file; it doesn't define a standalone theme. `border_style` belongs at the top level of `theme.toml`, not in a custom theme file.

---

## contributing

contributions are welcome. fork it, branch it, PR it. see [CONTRIBUTING.md](CONTRIBUTING.md)

---

## license
Copyright (C) 2026 xsyanic, Constantin Bauer

This project is licensed under the GNU General Public License v3.0. see [LICENSE](LICENSE).

---

[contributors-shield]: https://img.shields.io/github/contributors/xsyanic/seraph.svg?style=for-the-badge
[contributors-url]: https://github.com/xsyanic/seraph/graphs/contributors
[forks-shield]: https://img.shields.io/github/forks/xsyanic/seraph.svg?style=for-the-badge
[forks-url]: https://github.com/xsyanic/seraph/network/members
[stars-shield]: https://img.shields.io/github/stars/xsyanic/seraph.svg?style=for-the-badge
[stars-url]: https://github.com/xsyanic/seraph/stargazers
[issues-shield]: https://img.shields.io/github/issues/xsyanic/seraph.svg?style=for-the-badge
[issues-url]: https://github.com/xsyanic/seraph/issues
[license-shield]: https://img.shields.io/github/license/xsyanic/seraph.svg?style=for-the-badge
[license-url]: https://github.com/xsyanic/seraph/blob/master/LICENSE

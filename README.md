<div align="center">

# seraph

> Fork of [rmcl](https://github.com/objz/rmcl) - mostly for my own personal use.
> 
> Rust based Minecraft CLI/TUI launcher

[![Contributors][contributors-shield]][contributors-url]
[![Forks][forks-shield]][forks-url]
[![Stargazers][stars-shield]][stars-url]
[![Issues][issues-shield]][issues-url]
[![GPL-3.0 License][license-shield]][license-url]

| Screenshot | Mod Page |
|:---:|:---:|
| ![screenshot](assets/screenshot.png) | ![modpage](assets/modpage.png) |

[Report Bug](https://github.com/xsyanic/seraph/issues) · [Request Feature](https://github.com/xsyanic/seraph/issues)

</div>

---

## about

we all know Minecraft launchers is not exactly a joy to use (performance wise). so here's seraph, a fully featured Minecraft launcher that lives in your terminal. written in Rust.

and it does everything you'd expect from a launcher.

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
seraph uses rmcl's Microsoft client ID for Minecraft account authentication (will change in future)
Authentication is performed through Microsoft’s official services.

---

## where things live

### config & data

settings, accounts, instances, and cached game metadata.

| what | Linux | macOS | Windows |
|---|---|---|---|
| config (`config.toml`, `theme.toml`, `accounts.json`) | `~/.config/.seraph/` | `~/Library/Application Support/.seraph/` | `%APPDATA%\.seraph\` |
| instances | `~/.local/share/.seraph/instances/` | `~/Library/Application Support/.seraph/instances/` | `%APPDATA%\.seraph\instances\` |
| metadata (versions, libraries, assets, loader profiles) | `~/.local/share/.seraph/meta/` | `~/Library/Application Support/.seraph/meta/` | `%APPDATA%\.seraph\meta\` |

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

the following memory measurements were taken from a release build in a windows 10 ltsc machine.

| ⭐ Windows Terminal (Recommended) | Windows CMD |
|:---:|:---:|
| ![](/assets/memorytest-windows-terminal.png) | ![](/assets/memorytest-windows-cmd.png) |
| Uses around/less than **30 MB RAM**. Recommended for its image preview support, allowing mod icons and images to display properly. [Download Windows terminal](https://apps.microsoft.com/detail/9n0dx20hk701) and [set it as your default terminal](https://devblogs.microsoft.com/commandline/windows-terminal-as-your-default-command-line-experience/) for it. | Uses around/less than **20 MB RAM**. However, CMD does not support image previews and may occasionally freeze when running TUI applications. |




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

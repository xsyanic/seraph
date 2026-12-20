<div align="center">

# seraph

**A fast, fully featured Minecraft launcher that lives in your terminal.**

Written in Rust. Fork of [rmcl](https://github.com/objz/rmcl), mostly for personal use.

[![GitHub release][release-shield]][release-url]
[![Contributors][contributors-shield]][contributors-url]
[![Forks][forks-shield]][forks-url]
[![Stargazers][stars-shield]][stars-url]
[![Issues][issues-shield]][issues-url]
[![GPL-3.0 License][license-shield]][license-url]

<img src="assets/showcase.gif" alt="seraph showcase" width="600">

| Instances | Mod browser |
|:---:|:---:|
| ![screenshot](assets/screenshot.png) | ![modpage](assets/modpage.png) |

[Report a bug](https://github.com/xsyanic/seraph/issues) · [Request a feature](https://github.com/xsyanic/seraph/issues)

</div>

## why seraph

Most Minecraft launchers are heavy for what they do. seraph is a complete launcher that runs in your terminal and stays light on memory, without giving up the features you'd expect: instance management, mod and modpack browsing, multiple accounts, and import/export.

## features

- **Instances** for Vanilla and every major mod loader (see below)
- **Mod and modpack browsing** on Modrinth and CurseForge
- **Modpack import** from Modrinth, CurseForge, and MultiMC/Prism archives (including GTNH packs in that format)
- **Modpack export** to CurseForge, Modrinth, or MultiMC/Prism formats, from the TUI or CLI
- **Multiple accounts**: Microsoft, offline & ely.by (skins only; auth won't work for ely.by)
- **Live content management**: install, update, remove, or toggle content while a game is running
- **Themes**: 10 built-in themes plus custom TOML themes
- **Image previews** for mod icons and screenshots in supported terminals

| Mod loader | Supported |
|------------|:---------:|
| Vanilla    | ✅ |
| Fabric     | ✅ |
| Forge      | ✅ |
| NeoForge   | ✅ |
| Quilt      | ✅ |
| LiteLoader | ❌ |
| Rift       | ❌ |

## importing modpacks

Direct imports accept a local archive, a Modrinth URL, or a Modrinth project slug. Importing from CurseForge requires a build-time [API key](#curseforge-api-key).

## performance

Memory measurements were taken from a release build on a Windows 10 LTSC machine.

| ⭐ Windows Terminal (recommended) | Windows CMD |
|:---:|:---:|
| ![](/assets/memorytest-windows-terminal.png) | ![](/assets/memorytest-windows-cmd.png) |
| About **30 MB RAM** or less. Supports image previews, so mod icons and images display properly. [Download Windows Terminal](https://apps.microsoft.com/detail/9n0dx20hk701) and [set it as your default terminal](https://devblogs.microsoft.com/commandline/windows-terminal-as-your-default-command-line-experience/). | About **20 MB RAM** or less. No image preview support, and it may occasionally freeze when running TUI applications. |


## installation

### prebuilt binaries

Download the latest build for your platform from the [releases page](https://github.com/xsyanic/seraph/releases).

### build from source

Requires a recent stable [Rust toolchain](https://rustup.rs).

```sh
git clone https://github.com/xsyanic/seraph.git
cd seraph
cargo build --release
```

The binary is written to `target/release/seraph`.

### curseForge API key

CurseForge support needs an API key provided at build time.

<!-- TODO: document how the key is supplied (env var name or file) -->

## quick start

```sh
seraph                      # launch the TUI
seraph export --help        # list CLI export options
```

Add an account in the **Accounts** panel, create or import an instance in **Instances**, then browse and install content from the **Content** panel.

## navigation

| Action | Keys |
|---|---|
| Move between Instances, Content, Accounts, Settings, and Overview panels | `Ctrl` + arrow keys |
| Switch tabs in Content | `Left` / `Right` or `h` / `l` |
| Toggle installed content and discovery in Content | `Tab` |

### changing things while a game is running

Content can be installed, updated, removed, or enabled/disabled while a game is running. Mods normally apply on the next launch, while packs and configs may reload live. The operating system can still reject changes to files that are open.

These actions require stopping the game first: instance deletion or renaming, world deletion or renaming, runtime changes, and whole-modpack replacement.

## exporting modpacks

Export from the TUI or the CLI as CurseForge (`curseforge`, the default), Modrinth (`mrpack`), or MultiMC/Prism (`mmc`) archives.

```sh
seraph export "My Instance" --format curseforge --output pack.zip
```

- Worlds, logs, and personal settings are excluded by default. Add files with the repeatable `--include` option.
- CurseForge and Modrinth exports reference matching downloads. `--bundle-unmatched` copies unmatched content into the pack, so check redistribution permissions first.
- MultiMC/Prism exports bundle files and work offline.
- Choose an output path outside the game folder.
- For standalone folders, use `--directory` instead of an instance name.

Run `seraph export --help` for all options.

## configuration

### locations

| What | Linux | macOS | Windows |
|---|---|---|---|
| Config (`config.toml`, `theme.toml`, `accounts.json`) | `~/.config/.seraph/` | `~/Library/Application Support/.seraph/` | `%APPDATA%\.seraph\` |
| Instances | `~/.local/share/.seraph/instances/` | `~/Library/Application Support/.seraph/instances/` | `%APPDATA%\.seraph\instances\` |
| Metadata (versions, libraries, assets, loader profiles) | `~/.local/share/.seraph/meta/` | `~/Library/Application Support/.seraph/meta/` | `%APPDATA%\.seraph\meta\` |
| Launcher logs | `~/.cache/.seraph/` | `~/Library/Caches/.seraph/` | `%LOCALAPPDATA%\.seraph\` |
| Instance launch logs | `<instances>/<name>/minecraft/logs/launches/` | same | same |

These are the defaults. On Linux, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, and `XDG_CACHE_HOME` override the corresponding base directories. Instance and metadata paths can also be changed in `config.toml`.

Each instance has an `instance.json` for its config and a `minecraft/` directory with the game files. Launcher logs are per-session and contain seraph's own output; launch logs capture game stdout/stderr per launch.

### `config.toml`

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

### "good to know"

- Settings saved through the TUI apply immediately, except `instances_dir`, `meta_dir`, and `image_protocol`, which need a restart.
- Files opened through seraph's editor shortcut reload after saving. If you edit `config.toml` externally, restart seraph.
- If neither the global nor the instance `java_path` is set, seraph selects Java automatically.
- Global JVM arguments and environment variables apply before per-instance values.
- Instances can inherit the launcher's window mode and resolution defaults.
- `hidden_shortcut_hints = ["main"]` keeps only popup guides, `["all"]` hides every guide, and individual areas can be listed to hide them selectively.

## themes

seraph ships with rmcl's 10 built-in themes:

`catppuccin` · `dracula` · `nord` · `gruvbox` · `one-dark` · `solarized` · `tailwind` · `tokyo-night` · `rose-pine` · `terminal`

Pick one in `theme.toml` (in your config directory):

```toml
theme = "gruvbox"
border_style = "rounded"   # rounded | plain | double | thick
```

### custom themes

Drop a TOML file in the `theme/` folder of your config directory and reference it by name, or point `theme` at an absolute path. Keys are flat and top level (don't nest them under `[theme]`). Only `name`, `id`, and `accent` are required; everything else falls back to a default.

```toml
# <config dir>/theme/my-theme.toml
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

Then set `theme = "my-theme"` in `theme.toml`.

Colors accept `"#f97316"`, ANSI names (`"Red"`, `"LightBlue"`), `{ Rgb = [r, g, b] }`, or `{ Indexed = n }`.

> **Note:** `[custom]` in `theme.toml` overrides colors of the selected theme, built-in or loaded from a file. It does not define a standalone theme. `border_style` belongs at the top level of `theme.toml`, not in a custom theme file.

## authentication

seraph currently uses rmcl's Microsoft client ID for Minecraft account authentication (this will change in the future). Sign-in is performed through Microsoft's official services.

## contributing

Contributions are welcome. Fork the repo, create a branch, and open a pull request. See [CONTRIBUTING.md](CONTRIBUTING.md).

## license

Copyright (C) 2026 xsyanic, Constantin Bauer

Licensed under the GNU General Public License v3.0. See [LICENSE](LICENSE).

[contributors-shield]: https://img.shields.io/github/contributors/xsyanic/seraph?style=flat
[contributors-url]: https://github.com/xsyanic/seraph/graphs/contributors
[forks-shield]: https://img.shields.io/github/forks/xsyanic/seraph?style=flat
[forks-url]: https://github.com/xsyanic/seraph/network/members
[stars-shield]: https://img.shields.io/github/stars/xsyanic/seraph?style=flat
[stars-url]: https://github.com/xsyanic/seraph/stargazers
[issues-shield]: https://img.shields.io/github/issues/xsyanic/seraph?style=flat
[issues-url]: https://github.com/xsyanic/seraph/issues
[license-shield]: https://img.shields.io/github/license/xsyanic/seraph?style=flat
[license-url]: https://github.com/xsyanic/seraph/blob/master/LICENSE
[release-shield]: https://img.shields.io/github/v/release/xsyanic/seraph?style=flat&logo=github
[release-url]: https://github.com/xsyanic/seraph/releases

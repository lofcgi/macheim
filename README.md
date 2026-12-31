# Macheim

### Valheim Mod Manager for macOS

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-macOS-blue.svg)]()
[![Latest Release](https://img.shields.io/github/v/release/lofcgi/macheim)](https://github.com/lofcgi/macheim/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/lofcgi/macheim/total.svg)](https://github.com/lofcgi/macheim/releases)
[![Stars](https://img.shields.io/github/stars/lofcgi/macheim.svg?style=flat)](https://github.com/lofcgi/macheim/stargazers)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%20v2-orange.svg)](https://tauri.app)

> [r2modman](https://github.com/ebkr/r2modmanPlus) and Thunderstore Mod Manager don't support macOS.
> **Macheim** fills that gap.

A native macOS mod manager for [Valheim](https://store.steampowered.com/app/892970/Valheim/), built with Tauri v2. Browse, install, and manage mods from [Thunderstore](https://thunderstore.io/c/valheim/) and Hexium with a single click. Works with Valheim from Steam and from the Mac App Store. No terminal required.

## Screenshots

| Mod Browser | Installed Mods | Modpacks |
|:---:|:---:|:---:|
| ![Browse Mods](screenshots/browse-mods.png) | ![Installed Mods](screenshots/installed-mods.png) | ![Modpacks](screenshots/modpacks.png) |

## Features

- **Auto-detect Valheim** - Finds your Valheim installation in your Steam libraries, or the Mac App Store version in Applications
- **One-click BepInEx install** - Downloads and configures BepInEx from Thunderstore, handles macOS Gatekeeper automatically
- **Thunderstore mod browser** - Browse, search, and filter thousands of mods (Popular / Newest / Top Rated / A-Z)
- **One-click mod install** - Automatic dependency resolution using topological sort
- **Modpack support** - Install entire modpacks with all dependencies in one click
- **Install from a file** - Add a mod from a `.zip` or `.dll` that you downloaded, for example from Nexus Mods
- **Follow moved mods** - Notices when an author stopped updating a mod on Thunderstore and goes on at Hexium, and moves it over with your OK
- **Profile management** - Create and switch profiles; remember the active profile across restarts and preserve manual mods
- **Share a profile** - Save your mod list, exact versions and chosen settings as one file, or import one from Macheim, r2modman or Gale as a new profile
- **Command line tool and AI agents** - Do the same from Terminal, or let Claude Code or Codex find, install and fix mods for you
- **Mac Compatibility** - On Apple Silicon, recommends the ShaderHelperForMac mod for pink items and installs it in one click if you want it
- **BepInEx config editor** - Edit mod configuration files directly in the app
- **Backup & restore** - Back up profile metadata and configs (not mod binaries or worlds); restore into a separate profile
- **Sync & Clean** - Re-download missing enabled mod files; confirm before moving unmanaged folders to recoverable storage
- **Play Modded** - Launch Valheim with mods. On Apple Silicon it runs natively, without Rosetta, and a second button starts it through Rosetta
- **Dark viking-themed UI** - Built for the Valheim aesthetic
- **Small** - 12 MB to download, 37 MB installed, with the command line tool

## Requirements

- **macOS 12+** (Monterey or later)
- **Apple Silicon** (M1 or later) or **Intel** Mac
- **Valheim** from Steam or the Mac App Store
- Rosetta is optional on Apple Silicon (see [Rosetta](#rosetta))
- Internet connection for downloading mods

## Installation

### Download

1. Download `Macheim.dmg` from the [Releases](https://github.com/lofcgi/macheim/releases) page
2. Open the DMG and drag **Macheim** to your Applications folder
3. **Important:** The app is ad-hoc signed, but not Apple-notarized, so macOS may block it. First try **System Settings → Privacy & Security → Open Anyway**. If macOS instead reports that the app is damaged, open Terminal and run:
   ```bash
   xattr -cr /Applications/Macheim.app
   ```
4. Now open Macheim normally. Only remove the quarantine attribute after confirming that you downloaded Macheim from this repository's Releases page.

### Updating (1.4.0+)

Macheim checks the latest GitHub release when it starts. If a newer version exists, a bar at the top of the window offers **Install and restart** and links to the release notes. **Settings → App updates** shows the installed version and can check again. The download must match Macheim's update signing key before it replaces the app; profiles, mods and settings are not touched. Versions before 1.4.0 have no updater, so download the 1.4.0 DMG once by hand.

### Build from Source

Prerequisites: [Node.js](https://nodejs.org/) 24 LTS, current stable [Rust/Cargo](https://rustup.rs/), and Xcode Command Line Tools. The Tauri CLI is a project dependency. If the build says `cargo metadata` cannot be found, install Rust with rustup and restart your terminal.

```bash
git clone https://github.com/lofcgi/macheim.git
cd macheim
npm ci
npm test
npm run verify:release
npm run tauri build
```

The built DMG will be in `src-tauri/target/release/bundle/dmg/`.

The application embeds one small DLL of its own, a BepInEx patcher used only for the Mac
App Store version of Valheim, alongside its source and a SHA-256/source manifest. Building
the manager does not require Valheim or .NET. To rebuild the patcher, install .NET 9 and run
`scripts/build-working-directory.sh`; it only needs the `BepInEx/core` folder. No game or
third-party DLLs are redistributed.

## Catalogs, updates and custom game locations (1.2.0)

- Setup and Settings accept the Valheim app path or its containing folder, including external Steam libraries. The selection is checked and saved. If that drive is disconnected, reconnect it or select another installation; Macheim does not silently switch installations.
- **Thunderstore + Hexium in the same profile (1.3.0):** Browse Mods and Modpacks offer All sources / Thunderstore / Hexium filters. Each installed mod records its source; updates and sync keep that origin. Existing profiles retain their previous catalog as the origin of legacy managed mods. Manual mods remain unknown-source.
- New dependencies prefer the explicitly selected mod's catalog; a dependency, or a pinned version of it, that only the other catalog has can be installed from there. Existing dependency sources stay pinned. Ambiguous new dependencies during batch updates require explicit installation from the desired source first. Version conflicts stop before live files change; catalog listings are not silently merged or migrated (see [Mods that moved to another catalog](#mods-that-moved-to-another-catalog)). Both catalogs must load successfully; errors are shown with retry, not hidden by a fallback.
- **Needed mods that were taken down:** many packs name versions that Thunderstore or Hexium no longer offer. Versions in a pack are minimums, so Macheim takes the next newer version that is offered. When no version is left for Valheim, it names the mods and asks whether to go on without them.
- **Blocked downloads:** when a security program or network blocks Thunderstore's usual server, choose another of its servers under Settings → Mod downloads. The choice applies to mods and to the mod list. Macheim never switches servers by itself.
- **Files inside a package** go where r2modman and Gale put them: folders named `plugins`, `patchers` and `config` are found at any depth, for example inside `BepInEx/`. Patchers lie in a folder of their mod, so turning the mod off or removing it also takes its patcher away. Settings that exist are never overwritten.
- BepInEx is installed once through Setup, independently of catalog browsing. Mixed sources do not guarantee compatibility between arbitrary mods or with a server's modpack.
- **Installed Mods → Check updates** fetches current catalog data. Updates are opt-in; match your server/modpack's requirements first. A dependency that is too old or disabled must be addressed first.
- A mod's details now include **Version to install**, including older releases. Open them from Browse Mods, or with **Change version** on an installed mod. Version changes stage the profile before replacing live files and preserve existing configuration and disabled state. Keep independent backups of saves and manually installed mods.
- **Keep version** on an installed mod leaves it out of update checks and **Update all** until you choose **Allow updates**. **Change version** still works on it.
- Catalog errors stay visible with a retry button. BepInEx setup uses a dedicated package lookup instead of waiting for the entire catalog.

See [the 1.2.0 release audit](RELEASE-1.2.0.md) for tested behavior and remaining limitations.

## Mac Compatibility

Many mods only include Windows shaders, so their items and effects show up solid pink on a
Mac. [ShaderHelperForMac](https://thunderstore.io/c/valheim/p/DrummerCraig/ShaderHelperForMac/),
a separate mod by DrummerCraig, swaps those shaders while the game runs.

On Apple Silicon, Macheim recommends it in **Mac Compatibility** and **Installed Mods** when
the active profile doesn't have it. Nothing is installed until you click the button. It then
comes from Thunderstore like any other mod, and you can update it, turn it off or remove it in
**Installed Mods**.

Macheim 1.1.0 to 1.4.3 also shipped an item patch of its own that needed ShaderHelperForMac
3.3.0. It only ran on Valheim 0.221.12, so 1.4.4 removes it. If your profile still has the
patch, Macheim moves its files to `BepInEx/.macheim-compat-backups` by itself. You no longer
need to stay on ShaderHelperForMac 3.3.0.

## Valheim from the Mac App Store

macOS keeps the App Store version in a sandbox, so it can't use a BepInEx folder next to the
game. Macheim puts BepInEx, mods and configs here instead:

`~/Library/Containers/com.coffeestain.valheim/Data/Macheim`

1. Start Valheim once the normal way and quit it, so macOS creates that folder.
2. Open Macheim and install BepInEx. If macOS asks about accessing data from other apps, allow it.
3. Install mods and click **Play Modded**.

**If Macheim can't find or open Valheim's data, or it stopped working after an update:**
open **System Settings → Privacy & Security → Full Disk Access** and turn **Macheim** on. If it
is already on, turn it off and on again, then restart Macheim. Updating macOS or Macheim can
reset this permission.

If both versions are installed, Macheim uses the Steam one unless you choose the other in
**Settings**. Mods that write next to the game app itself can still fail, because the sandbox
only lets the game write to its own data folder.

## Sharing a profile

**Profiles → Share** saves a `.r2z` file with the mod list, the exact versions, which mods
are off and the settings files you tick. The mods themselves are not in the file.

- Settings can hold server passwords, keys or folder names from your Mac. Macheim leaves the
  files where it spots something like that unticked, but it can miss some, so look through the
  list. Programs, caches and `BepInEx.cfg` are never included.
- Mods you installed by hand are only named in the file. Your friend has to get them from you.

**Profiles → Import** opens such a file, or a profile code made by Macheim, r2modman, Thunderstore
Mod Manager or Gale. It shows the list before anything is downloaded, then makes a new profile
with the same versions from Thunderstore and Hexium. Your current profile and the game folder
stay as they are until you switch.

- Mods or versions that neither catalog offers any more are listed, along with the mods that
  need them.
- Files that try to write outside the profile, hold links or unpack to more than 100 MB are
  refused. Anything in them that isn't a settings file is left out.
- Mods are programs, so import only from people you trust.

The format is the one r2modman and Gale use. They read the list and the settings, but
r2modman only knows Thunderstore, so it can't download mods that are only on Hexium.

To send only a code, use **Profiles → Share → Make a code…**. It uploads the same list and settings
to Thunderstore, where anyone who has the code can read them, so look through the settings first.

## Installing from a file

**Installed Mods → Install from file** takes a `.zip` or `.dll`, for example from Nexus Mods. It shows
which programs are inside and which other mods they need, and installs nothing before you confirm.
Macheim can't check or update such a mod. A mod can do anything that you can do on your Mac, so only
install files from people you trust.

## Mods that moved to another catalog

Many authors stopped updating their mods on Thunderstore and go on at Hexium. A mod keeps the catalog
it was installed from, so it would silently stay at its last Thunderstore version, and old mods are
the usual reason why a modded game breaks after a Valheim update. **Installed Mods → Check updates**
lists these mods and moves them to Hexium if you agree. Your settings stay. It also names mods that
no author supports any more.

## Command line and AI agents

`macheim-cli` comes with the app and does the same things on the same profiles, also while the app is
open:

```bash
M=/Applications/Macheim.app/Contents/MacOS/macheim-cli
$M search craft containers
$M install Azumatt-AzuCraftyBoxes          # shows what would change
$M install Azumatt-AzuCraftyBoxes --yes    # changes it
$M undo --yes                              # takes it back
$M logs                                    # errors of the last start, and which mod they may come from
$M --help
```

- Commands that change something only show it until you add `--yes`. `undo` takes back the last ones.
- `--json` prints one object for scripts. Failures say why and what to do next. The exit code is 0 for
  success, 1 for a failure and 2 for wrong arguments.
- `--profile NAME` works on a profile that isn't active, without touching the game.
- The app and the tool never change files at the same time: the second one waits or stops.

**For Claude Code, Codex and other agents:** [skills/macheim/SKILL.md](skills/macheim/SKILL.md) teaches
them the tool. **Settings → AI agents and command line** installs it, or run `$M skill --install all`.
Then ask in your own words: "find me a mod to craft from nearby chests and try it in a new profile".
[prompts/](prompts/README.md) has ready-made prompts, and you can share yours with a pull request.

Mod descriptions, readmes, settings and logs are written by strangers, and some try to give orders to
AI agents. The tool marks such text, leaves out the obvious cases, and the skill tells the agent not to
follow it. That lowers the risk, but doesn't remove it. Keep your agent's permission questions on.

There is no MCP server. An agent with a terminal doesn't need one: the tool describes itself with
`--help`, and answers in JSON. A server would only help chat apps without a terminal, and it would be a
second way to change your files that needs its own checks.

## Profile and recovery notes

When upgrading an older installation with multiple profiles and no active-profile
record, the live mod files are preserved in a new `Recovered-…` profile. Existing
profiles are not overwritten. Switch to your preferred profile after reviewing it.
Symlinked mod/profile paths are refused during replacement; back them up and resolve
the links first. Do not change profiles while Valheim is running.

Saved profiles: `~/Library/Application Support/com.macheim/profiles`.
Removed profiles: `~/Library/Application Support/com.macheim/deleted-profiles`.
Cleaned mod folders: `<Valheim>/BepInEx/.macheim-clean-backups`.
Files of the item patch removed in 1.4.4: `<Valheim>/BepInEx/.macheim-compat-backups`.
These are local recovery copies; keep your own backup of worlds and manual mods.

## Getting Started

1. **Launch Macheim** - The Setup Wizard will automatically detect your Valheim installation
2. **Install BepInEx** - Click "Install BepInEx" to set up the mod framework
3. **Browse Mods** - Go to Browse Mods to search Thunderstore and Hexium
4. **Install** - Click any mod to see details, then click "Install" to download with all dependencies
5. **Play Modded** - Click "Play Modded" to launch Valheim with your mods enabled

## Known Issues

### Pink/Magenta Objects

Some mod-added objects (buildings, creatures, effects) may render as pink/magenta or with incorrect transparency. Causes include missing Metal shader variants and incompatible material/shader settings. A shader reported as supported can still render incorrectly.

Try [ShaderHelperForMac](#mac-compatibility) first. It fixes many mods, but not all of them. If something stays pink, report the mod version, the object and a screenshot to the author of ShaderHelperForMac. Do not assume that every pink object has the same cause.

### Rosetta

On Apple Silicon, **Play Modded** runs the Apple Silicon version of the game, without Rosetta. The smaller button below it, **Play Modded (Rosetta)**, runs the slower Intel version. Use it for mods that include Intel-only native code. Without Rosetta the game starts with such a mod, but the mod fails and only the log says so, so Macheim names these mods above the button. You can switch between them at any time.

Running without Rosetta needs BepInExPack 5.4.2360 or newer. With an older one, **Play Modded** goes through Rosetta, and the smaller button is **Play Modded (no Rosetta)**. Click **Settings → BepInEx → Update BepInEx** to change that.

Up to 1.4.4, **Play Modded** always used Rosetta.

If you want to use Rosetta and it isn't installed, run `softwareupdate --install-rosetta --agree-to-license` in Terminal.

### Multiplayer and other mod managers

Macheim does not translate mods or synchronize a server's mod requirements. Use the
required compatible mod versions on every client/server. Cross-platform multiplayer has
not been tested end to end. To give someone else the same mods, versions and settings, see
[Sharing a profile](#sharing-a-profile).

### macOS Gatekeeper

After BepInEx installation, macOS may block some libraries. Macheim automatically removes quarantine attributes, but if you encounter issues, go to **System Settings > Privacy & Security** to allow blocked items.

## Tech Stack

| Layer | Technology |
|-------|-----------|
| Framework | [Tauri v2](https://tauri.app/) |
| Backend | Rust |
| Frontend | React 19 + TypeScript + Tailwind CSS v4 |
| State | Zustand |
| UI Icons | Lucide React |

## How It Works

Macheim uses Tauri v2 to bridge a Rust backend with a React frontend:

- **Game detection**: Parses Steam's `libraryfolders.vdf` to locate Valheim, then looks for the Mac App Store version in Applications
- **BepInEx management**: Downloads from Thunderstore, patches config for macOS (`Type = GameObject`), removes Gatekeeper quarantine from dylibs
- **Mod installation**: Downloads mod ZIPs, extracts to the correct profile directory, resolves dependencies via Kahn's algorithm (topological sort)
- **Game launch**: Uses `arch -x86_64` (Rosetta) or `arch -arm64` (native) with `DYLD_INSERT_LIBRARIES=libdoorstop.dylib` to load BepInEx into the game; SIP is not disabled
- **Mac App Store version**: Unity uses the folder that holds the game app as its working directory. The sandbox can't write there, so a small BepInEx patcher moves the game into its mod folder before any mod loads

## Contributing

Contributions are welcome! Please feel free to submit a Pull Request.

1. Fork the repository
2. Create your feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add some amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

## Acknowledgments

- [Tauri](https://tauri.app/) - Lightweight app framework
- [BepInEx](https://github.com/BepInEx/BepInEx) - Unity mod loader framework
- [Thunderstore](https://thunderstore.io/) - Mod repository and API
- [r2modmanPlus](https://github.com/ebkr/r2modmanPlus) - Inspiration for this project
- The Valheim modding community

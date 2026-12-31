# Macheim 1.6.0 — Command line, AI agents, and packs that install completely

## Changes

### New
- **`macheim-cli`** comes inside the app and does what the app does, on the same profiles: search, install, update, turn on and off, remove, profiles, settings, logs, start the game. Commands only show a change until `--yes` is added, and `undo` takes changes back. `--json` is for scripts.
- **AI agents.** A skill teaches Claude Code, Codex and others the tool. **Settings → AI agents and command line** installs it. `prompts/` has ready-made prompts.
- **Install from a file.** Installed Mods takes a `.zip` or `.dll`, for example from Nexus Mods, and shows what is inside and what else it needs first.
- **Make a profile code.** Profiles → Share uploads the list and the chosen settings to Thunderstore after a warning, and shows the code.
- **Mods that moved to another catalog.** Check updates finds mods whose authors went from Thunderstore to Hexium, and moves them if the user agrees. It also names mods that nobody supports any more.

### Fixed
- **Packs that could not be installed.** Many packs name versions that Thunderstore or Hexium took down. Macheim now takes the next newer version that is offered. When there is none, it names the mods and asks whether to go on without them. Before, about 1,800 of the 19,000 listed packages stopped with an error.
- **Settings and patchers of some mods were never used.** Files inside a `BepInEx/` folder of the package were copied next to the mod, where nothing reads them. In a sample of the most downloaded packages this affected the settings of 42 packs and the patchers of 8 mods. **To get them, remove such a mod or pack and install it again.** Settings that exist are never overwritten.
- **Patchers stayed behind** when their mod was turned off or removed. They belong to their mod now.
- Packages with a manifest saved as UTF-16 ("JSON error"), and versions such as `1.0.0-beta.1`, can be installed. Betas are only offered to those who already use one.
- **Blocked downloads** (#17). The server chosen in Settings now applies to the mod list too, not only to mods. Errors name the server that failed and say what to do.
- **Less memory.** 256 MB instead of 650 MB for the app itself after the start, and at most 670 MB instead of 1.2 to 1.5 GB while the list is refreshed.
- The saved mod list shows at once after the start, while the new one is downloaded.
- Four mods are downloaded at a time. A lost connection is tried again, and an error names the mod.

## QA — 2026-12-31

Automatic tests, on an Apple Silicon Mac:

- `cargo test --lib`: 113 passed, 6 ignored (live-network tests, run separately and passed). `cargo test --test cli`: 18 passed, with the real program against a stand-in server and game folder. `npm test`: 51 passed. `npm run build` and `npm run verify:release` pass.
- **Mods installed by hand** (#1): files in nine different shapes stay byte for byte the same through start, install, update, turning off and on, undo, remove, export, import, copy, switch and delete.

With the live catalogs and separate home folders:

- **Install plans** for all 15,848 Thunderstore and 3,189 Hexium packages: none is refused any more. 994 ask to go on without a mod that nobody offers for Valheim.
- **A 94-mod pack** (1.9 GB) that was reported as not installable was installed in 3:37.
- **The app and the tool at the same time**: 2,040 changes by the app and 182 by the tool on the same profiles in 25 seconds, and nothing was lost or mixed up.
- **A blocked server**, imitated with a proxy that refused, cut, garbled or delayed the answers: a clear message within 15 seconds and no change to the profile. After choosing another server, the list and a mod were downloaded.
- **r2modman 3.2.23**: its own code read a file from Macheim and wrote one that Macheim imported, with the same mods, versions and settings. **Gale**: its own types read Macheim's file, and Macheim imported a file written by them.
- **The window**: usable 0.5 seconds after the start, no dropped frames while scrolling through mods, 25 to 40 ms per typed letter in the search.

In the game (macOS 26, M4 Pro, a copy of the Steam game, a new world):

- **31 popular mods with new items and buildings** were installed with the tool and loaded without errors, along with patchers in folders of their mods.
- Without ShaderHelperForMac, 172 of their 4,730 objects had a material that a Mac can't draw, in 27 kinds. With version 4.0.17, 26 kinds were gone. 87 objects still had a part with no usable shader in the mod's own files.
- All but 2 of 3,182 item and building icons were fine, with and without ShaderHelperForMac.

## Known limitations

- A profile code was only made with a stand-in server. Nothing was uploaded to Thunderstore.
- r2modman and Gale were not run as complete apps.
- A real security program was not tested, and neither was a block page that replaces a file on an encrypted connection.
- A real Mac App Store copy of Valheim was not tested.
- Both catalogs must load. If Thunderstore or Hexium is down, nothing new can be installed.
- r2modman can't write down Hexium-only versions such as `1.0.0-beta.1`.
- Macheim can't repair mods: some objects stay pink, and mods that nobody updates can hang the game.

## Updating

1.4.0 and later show this release in the update bar at launch and in **Settings → App updates**. 1.3.3 and older have no updater, so download the DMG by hand once.

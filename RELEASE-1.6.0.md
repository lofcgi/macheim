# Macheim 1.6.0 — New look, shared profiles, and packs that install completely

There was no 1.5.0. Its changes are part of this release.

## New

- **New look**, the same as on the website, and a new icon: a goat that carries your packs. Mods are rows now, so about 20 fit in the window instead of 4. All side panels work with the keyboard and close with Escape.
- **Play Modded starts the game without Rosetta** on Apple Silicon. Up to 1.4.4 it used Rosetta. On an M4 Pro with 28 mods, starting the game took 36% less time than with Rosetta, and the frame rate was 19 to 51% higher. The smaller button, **Play Modded (Rosetta)**, is for mods with Intel-only code. With a BepInExPack older than 5.4.2360 or a game without an Apple Silicon version, Play Modded goes through Rosetta as before. `macheim-cli play` decides the same way, and `--rosetta` forces Rosetta.
- **Share a profile** (#36, tavurth). **Profiles → Share** saves a `.r2z` file with the mod list, the exact versions, which mods are off or kept, each mod's catalog and the settings files the user ticks. It can also make a **code**, which uploads the same things to Thunderstore after a warning. **Profiles → Import** reads files and codes from Macheim, r2modman, Thunderstore Mod Manager and Gale, shows the list first and makes a new profile.
  - Mods are never in the file. Import downloads the exact versions of the list and changes nothing else: not the active profile, and not the game folder.
  - Mods that neither catalog offers, and mods installed by hand, are named.
  - Settings can hold passwords, keys and personal folder names. Files that seem to hold one start unticked. This is a hint and can miss things.
  - Files from others are checked before anything is written. Refused are paths that leave the folder, links, more than 10,000 files, more than 100 MB unpacked and lists for another game. Left out are programs, hidden files, files over 10 MB and `BepInEx.cfg`.
- **Keep a mod at its version** (#22, pumrum). **Keep version** in Installed Mods leaves a mod out of update checks and **Update all**. **Change version** still works on it.
- **Install from a file.** Installed Mods takes a `.zip` or `.dll`, for example from Nexus Mods, and shows what is inside and what else it needs first.
- **Mods that moved to another catalog.** Check updates finds mods whose authors went from Thunderstore to Hexium, and moves them if the user agrees. It also names mods that nobody supports any more.
- **`macheim-cli`** comes inside the app and does what the app does, on the same profiles. Commands only show a change until `--yes` is added, and `undo` takes changes back. `--json` is for scripts.
- **AI agents.** A skill teaches Claude Code, Codex and others the tool. **Settings → AI agents and command line** installs it. `prompts/` has ready-made prompts.

## Fixed

- **Packs that could not be installed.** Many packs name versions that Thunderstore or Hexium took down. Macheim now takes the next newer version that is offered. When there is none, it names the mods and asks whether to go on without them. Before, about 1,800 of the 19,000 listed packages stopped with an error.
- **Settings and patchers of some mods were never used.** Files inside a `BepInEx/` folder of the package were copied next to the mod, where nothing reads them. Among 2,200 of the most downloaded packages this affected the settings of 42 packs and the patchers of 8 mods. **To get them, remove such a mod or pack and install it again.** Settings that exist are never overwritten.
- **Patchers stayed behind** when their mod was turned off or removed. They belong to their mod now.
- **Newest, Top Rated and A-Z** didn't change the order in Browse Mods.
- **Install on a modpack** opened its details as well. It only installs now.
- Packages with a manifest saved as UTF-16 ("JSON error"), and versions such as `1.0.0-beta.1`, can be installed. Betas are only offered to those who already use one.
- **Blocked downloads** (#17). The server chosen in Settings now applies to the mod list too, not only to mods. Errors name the server that failed and say what to do.
- **Less memory.** 256 MB instead of 650 MB for the app itself after the start, and at most 670 MB instead of 1.2 to 1.5 GB while the list is refreshed.
- **Less waiting.** The saved mod list shows at once after the start, Modpacks opens in 25 instead of 330 ms, four mods are downloaded at a time, and a lost connection is tried again.

## QA — 2026-12-31

Automatic tests, on an Apple Silicon Mac:

- `cargo test --lib`: 114 passed, 6 ignored (live-network tests, run separately and passed). `cargo test --test cli`: 18 passed, with the real program against a stand-in server and game folder. `npm test`: 61 passed. `npm run build` and `npm run verify:release` pass.
- **Mods installed by hand** (#1): files in nine different shapes stay byte for byte the same through start, install, update, turning off and on, undo, remove, export, import, copy, switch and delete.

With the live catalogs and separate home folders, while the parts were built:

- **Install plans** for all 15,848 Thunderstore and 3,189 Hexium packages: none is refused any more. 994 ask to go on without a mod that nobody offers for Valheim.
- **A 94-mod pack** (1.9 GB) that was reported as not installable was installed in 3:37.
- **A real profile** with 47 catalog mods, one mod installed by hand and 781 settings files was shared and imported. All versions, every mod file and the 656 shared settings files were identical, and the original was unchanged.
- **The app and the tool at the same time**: 2,040 changes by the app and 182 by the tool on the same profiles in 25 seconds, and nothing was lost or mixed up.
- **A blocked server**, imitated with a proxy that refused, cut, garbled or delayed the answers: a clear message within 15 seconds and no change to the profile. After choosing another server, the list and a mod were downloaded.
- **r2modman 3.2.23**: its own code read a file from Macheim and wrote one that Macheim imported, with the same mods, versions and settings. **Gale**: its own types read Macheim's file, and Macheim imported a file written by them.
- **Play Modded** in the built app and `macheim-cli play`, with a stand-in for the game: they started its Apple Silicon version with BepInEx's loader. With a loader or a game without an Apple Silicon version they chose Rosetta, which this Mac doesn't have, and said so. After **Update BepInEx** they started without Rosetta again.
- **The new screens** in the built app, clicked through by a script: first setup, installing, turning off, keeping, changing and removing mods, installing a file and a pack, editing settings, sharing, importing, switching and restoring profiles, Settings. They were also checked with the keyboard only, with reduced motion and in the smallest window.

In the game (macOS 26, M4 Pro, a copy of the Steam game, a new world):

- **31 popular mods with new items and buildings** were installed with the tool and loaded without errors, along with patchers in folders of their mods.
- Without ShaderHelperForMac, 172 of their 4,730 objects had a material that a Mac can't draw, in 27 kinds. With version 4.0.17, 26 kinds were gone. 87 objects still had a part with no usable shader in the mod's own files.
- All but 2 of 3,182 item and building icons were fine, with and without ShaderHelperForMac.

## Known limitations

- A profile code was only made with a stand-in server. No code made by another app was imported either.
- r2modman and Gale were not run as complete apps. r2modman doesn't know Hexium, so it can't download mods that are only there, and it can't write down versions such as `1.0.0-beta.1`.
- A real security program was not tested, and neither was a block page that replaces a file on an encrypted connection.
- A real Mac App Store copy of Valheim and an Intel Mac were not tested.
- Both catalogs must load. If Thunderstore or Hexium is down, nothing new can be installed.
- Macheim can't repair mods: some objects stay pink, and mods that nobody updates can hang the game.
- The app is ad-hoc signed, not Apple-notarized.

## Updating

1.4.0 and later show this release in the update bar at launch and in **Settings → App updates**. 1.3.3 and older have no updater, so download the DMG by hand once.

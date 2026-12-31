# Macheim 1.5.0 — Sharing a mod list, and keeping a mod at its version

## Changes

- **Share a profile as one file** (#36, tavurth). **Profiles → Share** saves a `.r2z` file with the mod list, the exact versions, which mods are off, which versions are kept, each mod's catalog and the settings files the user ticks. **Profiles → Import** reads it and makes a new profile.
  - The format is the one r2modman and Gale use (`export.r2x` plus `config/`), so files can go both ways. Extra details that only Macheim needs are additional fields, which those apps ignore. The catalog is stored the way Gale does it.
  - Import also takes a **profile code** from r2modman, Thunderstore Mod Manager or Gale. Macheim doesn't make codes, because that uploads the settings to Thunderstore.
  - Mods are never in the file. Import downloads the exact versions of the list from the sender's catalog, or from the other one if that version is only there now. It doesn't add or update anything else.
  - Mods and versions that neither catalog offers are listed before the import, with the mods that need them. Mods installed by hand are named.
  - The new profile is built in a separate folder and moved into place when it is complete. A lost connection leaves nothing behind. Existing profiles, the active profile and the game folder are not changed.
- **Private data when sharing.** The Share panel warns that settings can hold passwords, keys and personal folder names, and lets the user choose files and folders. Files that seem to hold one start unticked. This is a hint and can miss things.
- **Checks on a file from someone else.** It is read in memory first. Refused: paths that leave the folder, absolute paths, links and special files, more than 10,000 files, more than 100 MB unpacked (counted while unpacking, not taken from the archive), lists for another game, unsafe mod names and YAML aliases. Left out: anything that isn't a settings, text, image or sound file, programs renamed to look like one, hidden files, files over 10 MB, files outside the settings folder and `BepInEx.cfg`.
- **Keep a mod at its version** (#22, pumrum). **Keep version** in Installed Mods leaves a mod out of update checks and **Update all**. **Change version** still works on it and keeps the setting.
- **New app icon.** Until now the app had the default icon of its framework. The new one is the M from the website, in the shape and margins of macOS icons, with a separate drawing for 16 and 32 pixels. The sidebar and the first setup screen show it too, instead of a shield. The sources are in `src-tauri/icons/source`, and `scripts/make-icons.sh` draws all sizes.
- The old `export_profile` and `import_profile` commands, which no screen used, are replaced.
- The hint about **Full Disk Access** for the App Store version says that updating Macheim can reset it too, not only updating macOS.

## QA — 2026-12-31

Automatic tests, on an Apple Silicon Mac:

- `cargo test --lib`: 79 passed, 5 ignored (live-network tests, run separately and passed). `npm test`: 35 passed. `npm run build` and `npm run verify:release` pass.
- The share tests cover the round trip, files in the shape of r2modman and Gale, hostile paths, links, archives that unpack to too much or lie about their size, renamed programs, broken lists, taken names, a lost connection and a package that doesn't match its catalog entry.
- **Live catalogs**: four mods at an older or pre-release version, two from Thunderstore (one turned off) and two that only Hexium has, were shared, imported and downloaded at exactly those versions.

In the built app, with a separate home folder and a stand-in game folder, clicked through by a script:

- **A real profile** with 47 catalog mods, one mod installed by hand and 781 settings files was shared and imported. All 47 versions matched, every mod file was identical to the original, and so were the 656 shared settings files. The original profile's mods and settings were unchanged, and switching to the new profile worked.
- A settings file with a test token was found and left out, and so were caches, saved bounties and `BepInEx.cfg`.
- r2modman's own YAML and ZIP libraries, following the steps in its source, read the file: 47 mods plus BepInExPack and 656 settings files.
- A file with an unsafe path, an unknown code and a name that was already taken were refused, and nothing was created.

In the built app, signed ad hoc with the hardened runtime, like 1.4.4:

- **Starting the game** (macOS 26, M4 Pro, a copy of the Steam game): **Play Modded** and **Play Modded (no Rosetta)** both started it with BepInEx, as x64 and as arm64, and both reached the main menu with Steam connected.
- **Updating from 1.4.4**: the 1.4.4 code, built with a test key and a local feed, downloaded 1.5.0, replaced itself and restarted without a prompt.

## Known limitations

- r2modman, Thunderstore Mod Manager and Gale themselves were not run. The file was read with r2modman's libraries and the same steps as its source, and files in the shape both apps write were imported in tests.
- A real profile code was not imported, because we had none. An unknown code was looked up on the live servers, and the format of the answer is covered by tests.
- The file dialogs were answered by a test script, not clicked by hand.
- The game was not started with an imported profile. The mod files were compared instead.
- r2modman doesn't know Hexium, so it can't download mods that are only there.
- Unchanged: the app is ad-hoc signed, not Apple-notarized.

## Updating

1.4.0 and later show this release in the update bar at launch and in **Settings → App updates**. 1.3.3 and older have no updater, so download the DMG by hand once.

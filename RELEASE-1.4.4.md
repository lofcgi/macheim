# Macheim 1.4.4 — App Store config folders and ShaderHelperForMac

## Changes

- **App Store build: the game now runs in its mod folder.** PianoZen reported on Reddit that Enigma Mode 4.0.1 only partly worked: biomes loaded, but the starting temples, boss chests and Deposit Box didn't, and BepInEx logged refused access to `/Applications/BepInEx/config/data` and `/Applications/BepInEx/config/PlanBuild`.
  - Cause: Unity makes the folder that contains the game app its working directory, whatever folder the game was started from. For Steam that folder also holds BepInEx. For the App Store build it is `/Applications`, where the sandbox refuses writes, while BepInEx and the mods live in `~/Library/Containers/com.coffeestain.valheim/Data/Macheim`. Expand World Data and Expand World Prefabs open `BepInEx/config/...` relative to the working directory, so they failed and never read their rules. The `cd` in the launch script had no effect on this.
  - Fix: before an App Store launch, Macheim installs a small BepInEx preloader patcher, `BepInEx/patchers/Macheim-WorkingDirectory/Macheim.WorkingDirectory.dll`. It sets the working directory to the folder that contains `BepInEx` before any plugin loads, and does nothing else. The source is in `tools/app-store-working-directory`, and `npm run verify:release` checks the DLL against it.
  - The Steam launch doesn't install the patcher, and its launch script is unchanged.
- **ShaderHelperForMac recommendation** (#41). On Apple Silicon, **Mac Compatibility** and **Installed Mods** recommend DrummerCraig's ShaderHelperForMac when the active profile doesn't have it. The button installs the current Thunderstore version through the normal mod install. Nothing is bundled or installed without a click, and the line in Installed Mods can be dismissed.
- **The bundled item patch is retired.** It only ran on Valheim 0.221.12 with ShaderHelperForMac 3.3.0. Its plugin, catalog, settings and build steps are gone, and so is the 3.3.0 requirement.
  - Profiles that still have it are cleaned when Macheim starts, when a profile is switched and before a launch. The plugin folder, its config and its receipt are moved to `BepInEx/.macheim-compat-backups/retired-…`. If a file can't be moved, Macheim logs it and carries on.
- **A new setup keeps its profile** (#37). Setup detects the game before BepInEx is installed, so the first session never saved which profile was active. After installing mods, the next start found a profile with mods and no saved name, and moved the user to a `Recovered-…` profile. How the app was quit didn't matter.
  - Installing BepInEx into a game folder without mods now saves the active profile.
  - If the saved name is missing, there is only one profile and all of its mods are in the game folder, Macheim uses that profile. This covers people whose first session was on an older version. With several profiles, or if a mod is missing, it still makes a `Recovered-…` profile.
- **Pinned versions can come from the other catalog** (#35). A modpack's dependencies came from the pack's own catalog whenever it listed the mod, even if it didn't have the pinned version, and the install stopped with `Required version … is unavailable`. Now that one version is taken from the other catalog. Installed mods keep their origin, the mod you click still comes from its own catalog, and a version that both have still comes from the pack's catalog.
- **Clearer messages.** The README covers both the Steam and the App Store build, and says that Rosetta is optional. The missing-Rosetta message points to **Play Modded (no Rosetta)**. When macOS refuses access to the App Store build's data, the message now says to turn Full Disk Access off and on again if it already looks on (reported by No-Pudding8843).

## QA — 2026-12-31

Automatic tests, on an Apple Silicon Mac:

- `cargo test --lib`: 64 passed, 4 ignored (live-network tests, run separately and passed). `npm test`: 28 passed. `npm run build` and `npm run verify:release` pass. The patcher DLL has the same hash when built from two different folders.
- **Item patch clean-up**, run on a copy of a real 1.4.3 setup (two profiles with 47 and 49 mods, patch active): only the patch's three files moved to the backup folder, every other mod and config file in the game folder kept its hash, and both profiles kept all of their mods through two profile switches.
- **ShaderHelperForMac**: the app's install code downloaded 4.0.17 from Thunderstore into that copy, and it could be turned off, on and removed. The screens were checked in a browser with mocked data.
- **#37** was reproduced with the 1.4.3 code: the second start switched to `Recovered-…`. With the fix it stays on Default, both after a new setup and with the saved name missing as 1.4.3 left it.
- **Pinned versions**, against the live catalogs: an install plan can now be made for 3,148 of 3,188 Hexium packages, up from 2,915. No plan that worked before changed, including a sample of 1,321 Thunderstore packages. One pack was downloaded and staged with a dependency from the other catalog. The pack from #35 (Vandies-VandiesServer) still can't be installed: it now also needs `sinai-dev-UnityExplorer`, which neither catalog lists.

In the game, on a MacBook Pro (M4 Pro, macOS 26.2) with the **Steam** build, BepInExPack 5.4.2360, no Rosetta, Enigma Mode 4.0.1 and its dependencies, a new character and new worlds with the same seed:

- **Before the fix**, with a copy of the game in a folder that a sandbox rule made read-only, standing in for `/Applications`: the same errors as in the report, and Expand World Prefabs loaded no rules.
- **After the fix**, same folder: the patcher logged the change of folder before the plugins loaded, those errors were gone, and Expand World Prefabs loaded 39,298 rules. The world had Enigma's StartTemple variants, the character started inside the decorated temple, and typing `box` opened the Deposit Box chest.
- **Normal Steam layout**, without the patcher: the same 39,298 rules, StartTemple variants, starting temple and Deposit Box, and no refused folders. The launch script for Steam is byte-for-byte what 1.4.3 writes.
- **ShaderHelperForMac 4.0.17**: Royal Lox Saddle, Stone Paver, Wizardry's Blackforge and the Valheim Enchantment System scrolls rendered correctly in the world and as icons. Without it, all four were solid pink.

## Known limitations

- **The real Mac App Store build was not tested**, because we don't have it. The fix was tested with the Steam build in a read-only folder. The real sandbox and Full Disk Access may behave differently.
- Enigma's boss chests were not checked. Neither were Rosetta, multiplayer and Intel Macs for this release.
- The new button and messages were not clicked through in the built app before release.
- ShaderHelperForMac can't fix every mod, and Macheim only recommends it on Apple Silicon.
- Unchanged from 1.4.3: the app is ad-hoc signed, not Apple-notarized.

## Updating

1.4.0 and later show this release in the update bar at launch and in **Settings → App updates**. 1.3.3 and older have no updater, so download the DMG by hand once.

# Macheim 1.4.1 — recovered profiles and modpack pins

## Changes

- **Recovered profiles keep mod details** (#37, #38). When the file that records the active profile (`<Valheim>/.macheim-active-profile`) is missing at startup and a profile with mods exists, Macheim keeps the live files in a new `Recovered-<time>` profile. Mod folders store no manifest, so every mod used to come back as an unverified manual mod: `v0.0.0`, no icon, no source and no **Change version**. The recovered profile now takes version, icon, source and dependencies from the profiles that installed the same mod. A mod whose version those profiles disagree on stays unverified, because the live version is unknown.
- **Modpack pins come first** (#35, by @callum202). A modpack lists each mod at the version its author tested, but its mods often pin older versions of shared libraries. The resolver used to fix a library at the first version it met, so a later, higher pin, including the pack's own, failed as a conflict. The pack's own pins are now applied first. A pin is still only a minimum: if a mod below the pack needs a newer version of a pinned library, the newer version is used. A conflict between two transitive pins is still rejected.

## QA — 2026-11-29

Machine: macOS, Apple Silicon.

- `cargo test --lib`: 50 passed, 4 ignored (live-network tests). New tests: `recovery_keeps_metadata_other_profiles_agree_on`, `modpack_pins_win_over_older_transitive_pins` and `direct_pin_is_raised_by_a_higher_transitive_pin`.
- Modpack resolution was checked against the live Thunderstore and Hexium catalogs with the 95-mod Hexium pack `Vandies-VandiesServer`, versions 1.0.18 to 1.0.29. 1.4.0 fails on `JereKuusela-Server_devcommands needs at least 1.112.0, but 1.110.0 is selected`. 1.4.1 resolves all 95 packages when every pinned version is in the catalog. Nothing was downloaded or installed.

## Known limitations

- That pack still cannot be installed from Hexium. It pins versions that Hexium does not list: 1.0.29 pins `blacks7ar-FineWoodPieces` 1.6.7, while Hexium has 1.6.6 and Thunderstore has 1.6.7. Macheim takes a mod from the pack's own catalog whenever that catalog lists it, so the install stops with `Required version 1.6.7 of blacks7ar-FineWoodPieces is unavailable`. Using the other catalog for such versions is a separate change.
- Why the active-profile file went missing for the #37 reporter is not known yet. Quitting with Cmd+Q is not the cause: Macheim has no exit handler, so every way of quitting leaves the same state.
- Valheim from the Mac App Store is not supported. Detection accepts only the Steam bundle ID `com.coffeestain.valheim-steam`.
- Unchanged from 1.4.0: the modded game still runs through Rosetta, and the Intel update path has not been tested on an Intel Mac.

## Updating

1.4.0 shows this release in the update bar at launch and in **Settings → App updates**. 1.3.3 and older have no updater, so download the DMG by hand once.

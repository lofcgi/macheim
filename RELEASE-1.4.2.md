# Macheim 1.4.2 — experimental Mac App Store support

## Changes

- **Valheim from the Mac App Store (experimental).** A Reddit user with the App Store build sent its bundle ID and code signature (2026-11-29 and 2026-11-30):
  - The bundle ID is `com.coffeestain.valheim`. Macheim accepted only the Steam ID `com.coffeestain.valheim-steam`, so detection failed.
  - The signature has `flags=0x0(none)`, so there is no hardened runtime to strip `DYLD_INSERT_LIBRARIES`.
  - The entitlements include `com.apple.security.app-sandbox`, so the game can read only its own bundle and container. It can't read a BepInEx folder next to `/Applications/Valheim.app`, and Macheim couldn't write there without admin rights anyway.

  So for the App Store build:
  - Detection checks `/Applications/Valheim.app` and `~/Applications/Valheim.app` after every Steam location. A Steam copy still wins.
  - BepInEx, mods, configs and the active-profile marker live in `~/Library/Containers/com.coffeestain.valheim/Data/Macheim`. The container appears the first time the game runs, so installing BepInEx before that asks the user to start Valheim once.
  - Play Modded starts the game's executable through Rosetta with doorstop, as for Steam, but without Steam: no `open Steam.app`, no `SteamAppId`, no overlay libraries. The Terminal script is written to Macheim's own data folder, and Terminal starts in `/Applications`, so Terminal never touches Valheim's container.
  - Play Vanilla opens the app directly instead of `steam://rungameid/892970`.
  - If macOS refuses Macheim access to the container, the error says to allow it or to give Macheim Full Disk Access.

  Steam installs take the same code paths as 1.4.1. The modded launch script for Steam is byte-for-byte the same, apart from reading the executable from the detected app bundle instead of `<root>/valheim.app`, which is the same file.

## QA — 2026-12-04

Machine: macOS, Apple Silicon, Steam Valheim only.

- `cargo test --lib`: 55 passed, 4 ignored (live-network tests). New tests: `app_store_build_is_accepted_and_keeps_mods_in_its_container`, `app_store_root_needs_the_container_macos_creates_on_first_launch`, `permission_denied_in_the_container_explains_what_to_allow`, `app_store_script_skips_steam_and_stays_out_of_the_container` and `steam_script_is_unchanged_by_the_app_store_option`.
- `npm test`: 26 passed. `npm run build` succeeded.

## Known limitations

- **Not tested with the App Store build.** Nobody on the team owns it. These are the parts that could still fail, and none of them could be checked:
  - Whether the sandboxed game loads BepInEx's DLLs from its container once doorstop is injected.
  - Whether macOS lets Macheim write into the container after the "access data from other apps" prompt.
  - Whether the App Store build runs the same game version that Thunderstore mods target.
- Mods that write next to the game executable (`Paths.GameRootPath`) will probably fail to, because that is `/Applications` and the sandbox should block it.
- Unchanged from 1.4.1: the Hexium version gap, the unknown trigger for #37, Rosetta for the modded game, and the untested Intel update path.

## Updating

1.4.0 and later show this release in the update bar at launch and in **Settings → App updates**. 1.3.3 and older have no updater, so download the DMG by hand once.

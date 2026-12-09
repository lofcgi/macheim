# Macheim 1.4.3 — Play Modded without Rosetta

## Changes

- **Play Modded (no Rosetta)** (#41, #29). Modded Valheim depended on Rosetta because BepInEx's Doorstop library was x86_64 only. BepInExPack_Valheim 5.4.2360 (2026-10-28) ships Doorstop 4.6.0 as a universal library (x86_64, arm64, arm64e), and BepInEx 5.4.23.6 fixes plugin loading in a native arm64 process. On Apple Silicon, the sidebar now has a second button that runs the same launch as **Play Modded** with `arch -arm64` instead of `arch -x86_64`: the same Doorstop, preloader, Steam variables and Steam overlay libraries, which are also universal. **Play Modded** is unchanged and still runs through Rosetta, for mods that ship Intel-only native code.
  - Before launching, Macheim checks the Mach-O headers: the Mac must be Apple Silicon, Doorstop must have an arm64 slice, and the game executable must have one. Each failure has its own message.
  - The native and Rosetta scripts differ only in the `arch` flag; a test pins that.
- **Update BepInEx** in Settings. Setup was the only place that installed BepInEx, so older installs could not get the universal Doorstop. The button installs the latest BepInExPack over the current one.
  - The pack ships a default `BepInEx/config/BepInEx.cfg`. Installing used to overwrite the user's copy; now an existing one is kept. A first install still gets the pack's file.
  - Doorstop is now looked up in `doorstop_libs/` before the game root, so a stale copy left in the root by a very old pack can't shadow the updated one.
  - Settings shows whether the installed Doorstop can run without Rosetta.
- The Mac App Store support from 1.4.2 was confirmed by one user on 2026-12-04: BepInEx installed into the container, and Plant Everything loaded. They saw a slower start than unmodded.

## QA — 2026-12-09

Machine: macOS, Apple Silicon (Rosetta installed), Steam Valheim 1.0.31 / Unity 6000.0.85f2, a 48-plugin profile.

- `cargo test --lib`: 60 passed, 4 ignored (live-network tests). New tests cover the native script, the requirement messages, arm64 detection in thin and universal Mach-O headers, and keeping BepInEx.cfg on update. `npm test`: 28 passed, including the sidebar buttons on Apple Silicon and Intel. `npm run build` succeeded.
- Updated this Mac's BepInEx from Doorstop 4.4.0 (x86_64 only) to BepInExPack 5.4.2360 the same way the button does. BepInEx.cfg was byte-identical afterwards.
- Launched through Macheim's own `launch_modded` code, opening Terminal like the app:
  - No Rosetta: `vmmap` reported `Code Type: ARM64`. BepInEx logged `System platform: Bits64, iOS, ARM` and `Chainloader startup complete (48 loaded, 0 skipped, 0 failed)`.
  - Rosetta, same files: `Code Type: X86-64 (translated)`, the same 48 loaded, 0 failed.
  - Both logs have the same five errors (Epic Loot, ValheimEnchantmentSystem and two other Harmony patches). Since they appear in both modes, they don't come from the launch mode.
- The first Rosetta launch, started seconds after the native game was killed, never opened the game. The same launch worked twice afterwards, once from a shell and once through Terminal. The cause is unknown.
- Only the main menu was reached. No world was loaded and multiplayer was not tried.

## Known limitations

- Native launch has been tried on one Mac with one profile. A mod that loads native x86_64 code will fail without Rosetta; use Play Modded for it.
- The App Store build and Intel Macs were not retested.
- The new Settings section and sidebar button were checked in component tests, not in the built app.
- Unchanged from 1.4.2: the Hexium version gap and the unknown trigger for #37.

## Updating

1.4.0 and later show this release in the update bar at launch and in **Settings → App updates**. 1.3.3 and older have no updater, so download the DMG by hand once.

# Install Macheim on this Mac

> Picks the right download, compares its checksum with GitHub's, and checks Apple's notarization before the app is opened.

---
Install Macheim, an open-source Valheim mod manager, on this Mac. Explain each step in a sentence before you do it.

1. Check the Mac. Run `sysctl -n hw.optional.arm64`: `1` means Apple silicon, an error or `0` means Intel. Run `sw_vers -productVersion`: Macheim needs macOS 12 or later. Check whether /Applications/Macheim.app already exists. If it does, stop and tell me its version; it can update itself in Settings.
2. Read https://api.github.com/repos/lofcgi/macheim/releases/latest. Take the asset ending in `_aarch64.dmg` for Apple silicon or `_x64.dmg` for Intel. Use only this repository, not a fork or a mirror. Tell me the version and the known limitations from its release notes.
3. Download that DMG to ~/Downloads. Compare `shasum -a 256` of the file with the `digest` of the asset. If they differ, delete the file and stop.
4. Mount the DMG without opening a window, copy Macheim.app to /Applications, and unmount it. Do not use sudo.
5. Run `spctl -a -vv /Applications/Macheim.app`. It has to say `source=Notarized Developer ID`. If it doesn't, stop and tell me. Do not remove the quarantine attribute, and do not turn off Gatekeeper or System Integrity Protection.
6. Open Macheim. Tell me to click Install BepInEx on the setup screen. If my Valheim is from the Mac App Store, tell me to start the game once and quit it first.

Finish with what you installed, where it is, and how to remove it. Remind me to back up my worlds before I add mods.

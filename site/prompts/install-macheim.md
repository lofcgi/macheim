# Install Macheim on this Mac

> Picks the right file of the 1.6.0 beta, checks it against GitHub, and explains the macOS warning before anything is changed.

---
Install Macheim, an open-source Valheim mod manager, on this Mac. Explain each step in a sentence before you do it.

1. Check the Mac. Run `sysctl -n hw.optional.arm64`: `1` means Apple silicon, an error or `0` means Intel. Run `sw_vers -productVersion`: Macheim needs macOS 12 or later. Check whether /Applications/Macheim.app already exists. If it does, stop and tell me its version; it can update itself in Settings.
2. Tell me that 1.6.0-beta.1 is a test version, and ask whether I want it or the latest finished release. For the beta, read https://api.github.com/repos/lofcgi/macheim/releases/tags/beta-1.6.0-1, otherwise https://api.github.com/repos/lofcgi/macheim/releases/latest. Take the asset ending in `_aarch64.dmg` for Apple silicon or `_x64.dmg` for Intel. Use only this repository, not a fork or a mirror. Tell me the version and the known limitations from its release notes.
3. Download that DMG to ~/Downloads. Compare `shasum -a 256` of the file with the `digest` of the asset. If they differ, delete the file and stop.
4. Mount the DMG without opening a window, copy Macheim.app to /Applications, and unmount it. Do not use sudo.
5. The app is signed without an Apple certificate and is not notarized, so macOS may block it. Tell me that, then ask me before you run `xattr -cr /Applications/Macheim.app`. Do not turn off Gatekeeper or System Integrity Protection.
6. Open Macheim. Tell me to click Install BepInEx on the setup screen. If my Valheim is from the Mac App Store, tell me to start the game once and quit it first.

Finish with what you installed, where it is, and how to remove it. Remind me to back up my worlds before I add mods.

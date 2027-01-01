# Valheim from the Mac App Store

[Back to the README](../README.md)

1. Start Valheim once the normal way and quit it. macOS then creates the game's own folder.
2. Open Macheim and click **Install BepInEx**. If macOS asks about data from other apps, allow it.
3. Install mods and click **Play Modded**.

We don't own this version and only tested with a copy that imitates it. One player told us in December 2026 that mods load in it. [Tell us](https://github.com/lofcgi/macheim/issues) how it goes for you.

## Macheim can't open the game's data

Open **System Settings → Privacy & Security → Full Disk Access** and turn **Macheim** on. If it is already on, turn it off and on again. Then restart Macheim.

An update of macOS or Macheim can reset this. If you update from 1.4.4 or older, do it once, because the app has a new signature since then.

## If you also have the Steam version

Macheim uses the Steam one unless you choose the other in **Settings**.

## Where the mods are

macOS only lets an App Store game write to its own folder (a sandbox), so BepInEx can't be next to the game. Macheim puts BepInEx, mods and settings here:

`~/Library/Containers/com.coffeestain.valheim/Data/Macheim`

Mods that try to write next to the game itself can still fail.

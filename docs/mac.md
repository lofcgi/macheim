# Pink items, Rosetta and other Mac questions

[Back to the README](../README.md)

## Pink items

Many mods only include graphics code (shaders) for Windows. On a Mac their items, buildings or creatures then look solid pink, or glass and glow look wrong.

[ShaderHelperForMac](https://thunderstore.io/c/valheim/p/DrummerCraig/ShaderHelperForMac/), a free mod by DrummerCraig, swaps that code while the game runs. On Macs with an M1 chip or later, Macheim recommends it in **Mac Compatibility** and **Installed Mods**. Nothing is installed until you click **Install ShaderHelperForMac**. You can update it, turn it off or remove it in **Installed Mods** like any other mod. It was only tested on these Macs. On Intel you can install it from **Browse Mods**.

It fixes many mods, not all of them, and pink can have more than one cause. If something stays pink, tell the author of ShaderHelperForMac the name and version of the mod, which item it is, and add a picture.

Macheim 1.1.0 to 1.4.3 came with an item patch of its own that needed ShaderHelperForMac 3.3.0. It only ran on Valheim 0.221.12, so Macheim no longer uses it and moves its files to `BepInEx/.macheim-compat-backups`. You don't need to stay on ShaderHelperForMac 3.3.0.

## Rosetta

Rosetta is Apple's helper that runs Intel programs on Macs with an M1 chip or later. You usually don't need it.

- **Play Modded** runs the version of the game that is made for your Mac. It starts sooner and runs faster.
- **Play Modded (Rosetta)**, the smaller button, runs the slower Intel version. Use it for mods that include Intel-only code. Without Rosetta the game starts with such a mod, but the mod doesn't work and only the log says so. That's why Macheim names these mods above the button.

You can switch between them at any time.

If the smaller button says **Play Modded (no Rosetta)** instead, your BepInEx is older than BepInExPack 5.4.2360, and **Play Modded** uses Rosetta. Click **Settings → BepInEx → Update BepInEx** to change that.

If you want to use Rosetta and don't have it, open Terminal and run `softwareupdate --install-rosetta --agree-to-license`.

## Opening Macheim the first time

macOS asks once if you want to open an app from the internet. Click **Open**. Macheim is signed and notarized: Apple scanned it for malware. That is not a review of the app.

If macOS says that it can't check Macheim or that it is damaged, the copy is old (1.4.4 or older) or broken. Delete it and download it again.

## macOS blocks a part of BepInEx

Macheim removes the download mark from the BepInEx files it installs, so macOS shouldn't ask about them. If it still blocks one, open **System Settings → Privacy & Security** and allow it there.

## Updating Macheim

Macheim looks for a newer version when it starts. If there is one, a bar at the top offers **Install and restart** and links to what changed. **Settings → App updates** shows your version and can check again. Your profiles, mods and settings stay. An update is only installed if it carries Macheim's own signature.

Versions before 1.4.0 can't do this. Download the newest version by hand once.

## Where the game can be

Macheim looks in your Steam libraries and, for the App Store version, in Applications. In the setup and in **Settings** you can also choose the game or the folder it is in, for example on an external drive. Macheim remembers it. If that drive isn't connected, connect it or choose another copy. Macheim doesn't switch to another copy by itself.

## Playing with others

Macheim doesn't find out which mods a server needs. Use the versions it asks for on every computer and on the server. Playing together across Mac and Windows hasn't been tested from start to end. To give someone the same mods, see [sharing](profiles.md#share-your-mods-with-a-friend).

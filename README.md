# Macheim

[![Downloads](https://img.shields.io/endpoint?url=https%3A%2F%2Fmacheim.com%2Fdownloads.json)](https://github.com/lofcgi/macheim/releases)
[![Latest release](https://img.shields.io/github/v/release/lofcgi/macheim)](https://github.com/lofcgi/macheim/releases/latest)
[![Stars](https://img.shields.io/github/stars/lofcgi/macheim?style=flat)](https://github.com/lofcgi/macheim/stargazers)
[![License: MIT](https://img.shields.io/badge/license-MIT-yellow)](LICENSE)

**Play Valheim with mods on your Mac.** Macheim is a free app that finds mods, installs them and starts the game with them. You don't need Terminal.

### [Website and download](https://macheim.com/)

Works on Macs with an M1 chip or later and on older Intel Macs, with macOS 12 or later. You need Valheim from Steam or the Mac App Store.

![Macheim's list of mods, with an Install button next to each mod and the Play Modded button on the left](screenshots/browse-mods.png)

## Install it

1. **Download.** Open the [website](https://macheim.com/), click **Download for Mac** and choose your Mac. Not sure which one you have? Open the Apple menu and choose **About This Mac**. "Chip" means Apple silicon (M1 or later), "Processor" means Intel.
2. **Open it.** Open the file and drag Macheim to Applications. The first time, macOS asks if you want to open an app from the internet. Click **Open**.
3. **Set up and play.** Macheim looks for your game. Click **Install BepInEx**. That's the free program that runs the mods, and you install it only once. Then pick your mods in **Browse Mods** and click **Play Modded**.

**Copy your worlds before you add mods.** A mod can change a world for good. For the Steam game: in Finder, choose **Go → Go to Folder…** and enter `~/Library/Application Support/IronGate`. Click the **Valheim** folder, press ⌘C, click your desktop and press ⌘V. Worlds that you keep in the Steam Cloud are not in it.

The files are also on [GitHub](https://github.com/lofcgi/macheim/releases/latest): `aarch64.dmg` is for Apple silicon, `x64.dmg` for Intel.

## What you can do

- **Add mods with one click.** Click **Install**, and Macheim also gets the other mods it needs. The mods come from Thunderstore and Hexium, two websites where mod makers share their work. **Modpacks** installs a whole collection at once.
- **Join a friend's server.** Ask which mods and versions the server uses. Open each mod, choose the same version and install it. Then click the pin next to it in **Installed Mods** (**Keep version**), so that updates leave it alone.
- **Use the same mods as a friend.** In **Profiles**, click **Share** and send your friend the file or the code. Your friend clicks **Import** and gets the same mods and versions. This also works with r2modman and Gale, two mod managers that many Windows players use.
- **Keep several sets of mods.** A profile is one set of mods. Make one for your friends and another for building, and switch between them.
- **Fix pink items.** Some mods were only made for Windows, so their items look pink on a Mac. **Mac Compatibility** installs a free helper mod that fixes many of them.
- **Play without mods.** Click **Play Vanilla**. Your mods stay installed for next time.

## If something goes wrong

- **The game stops or closes at the start.** Usually a mod is older than the last Valheim update. Open **Installed Mods** and click **Check updates**. If that doesn't help, turn off half of your mods to find the one that causes it.
- **Items are pink.** Install the helper in **Mac Compatibility**. If something stays pink, [report it](docs/mac.md#pink-items).
- **A friend can't join, or you can't.** Everyone needs the same mods in the same versions as the server.
- **A mod is named above the Play Modded (Rosetta) button.** It only works that way. Use that button. [Why?](docs/mac.md#rosetta)
- **Downloads fail.** A network or a security program may block the server. Choose another one in **Settings → Mod downloads**.
- **macOS says that Macheim is damaged or can't be checked.** That copy is old or broken. Delete it and download Macheim again.
- **Macheim can't open the App Store game's data.** [Allow it in System Settings](docs/app-store.md#macheim-cant-open-the-games-data).

Still stuck? [Tell us on GitHub](https://github.com/lofcgi/macheim/issues/new). Say which Mac and which Macheim version you have, and the names of your mods.

## Limits

- **Some items stay pink** until their author makes a Mac version.
- **Macheim can't find out which mods a server uses.** Joining a server that checks your mods, and playing together with Windows PCs, hasn't been tested from start to end.
- **The App Store game is hardly tested.** We don't own it and only tested with a copy that imitates it. One player told us in December 2026 that mods load in it.
- **Intel is hardly tested.** Recent versions weren't tried on a real Intel Mac.
- **Mods that you installed from a file** don't get updates through Macheim.

## More help

- [Mods, versions and updates](docs/mods.md)
- [Profiles, sharing and backups](docs/profiles.md)
- [Pink items, Rosetta and other Mac questions](docs/mac.md)
- [Valheim from the Mac App Store](docs/app-store.md)
- [Use it from Terminal or with an AI assistant](docs/command-line.md)
- [For developers: build it, how it works, contribute](docs/development.md)
- [What changed in each version](https://github.com/lofcgi/macheim/releases)

## About

Macheim is free and open source under the [MIT license](LICENSE). It is not made or supported by Iron Gate or Coffee Stain, the makers of Valheim.

Thanks to [BepInEx](https://github.com/BepInEx/BepInEx), which runs the mods, to [Thunderstore](https://thunderstore.io/), to [r2modman](https://github.com/ebkr/r2modmanPlus), which inspired this app, to DrummerCraig for [ShaderHelperForMac](https://thunderstore.io/c/valheim/p/DrummerCraig/ShaderHelperForMac/), and to everyone who makes Valheim mods.

# Mods, versions and updates

[Back to the README](../README.md)

![The mods you have installed, each with its version and a switch](../screenshots/installed-mods.png)

## Find and install

- **Browse Mods** lists the mods from [Thunderstore](https://thunderstore.io/c/valheim/) and Hexium together. Sort by Popular, Newest, Top Rated or A-Z, or choose one website under **Mod source**.
- **Install** also downloads the other mods that a mod needs.
- **Modpacks** installs a whole collection with everything it needs.
- **Config Editor** changes the settings of your mods inside the app.
- Macheim loads both lists together. If one can't be loaded, it says so and offers **Retry catalog download**.

![Modpacks in Macheim](../screenshots/modpacks.png)

## Choose a version

Open a mod in **Browse Mods**, or click its version in **Installed Mods** (**Change version**). **Version to install** also lists older versions. Your settings stay, and a mod that was turned off stays off.

**Keep version** leaves a mod out of update checks and **Update all** until you choose **Allow updates**. **Change version** still works on it.

## Update

**Installed Mods → Check updates** looks for newer versions. Nothing is updated until you click. If you play on a server or use a pack, check first which versions it needs.

A needed mod that is too old or turned off has to be updated or turned on first. If two mods need versions that don't go together, Macheim stops before it changes any files.

## Mods that moved to Hexium

Many authors stopped updating their mods on Thunderstore and go on at Hexium. A mod keeps the website it was installed from, so it would stay at its last Thunderstore version without telling you. Old mods are the usual reason why a modded game breaks after a Valheim update.

**Check updates** lists these mods and moves them to Hexium if you agree. Your settings stay. It also names mods that no author supports any more.

## Packs that name old versions

Many packs name versions that Thunderstore or Hexium no longer offer. Versions in a pack are minimums, so Macheim takes the next newer one that is offered. If none is left, it names the mods and asks whether to go on without them.

If a pack needs newer versions of mods that you already have, Macheim lists them and asks first. To keep your old set as it is, cancel, make a new profile and install the pack there.

## Install from a file

**Installed Mods → Install from file** takes a `.zip` or `.dll`, for example from Nexus Mods. It shows which programs are inside and which other mods they need, and installs nothing before you confirm.

Macheim can't check or update such a mod. A mod can do anything that you can do on your Mac, so only install files from people you trust.

## Downloads that are blocked

A security program or a network can block Thunderstore's usual server. Choose another of its servers in **Settings → Mod downloads**. The choice applies to mods and to the mod list. Macheim never switches servers by itself. You don't need to turn off your security software.

## Repair and clean up

**Installed Mods → Sync & Clean** downloads missing files of your mods again. If it finds mod folders that Macheim didn't install, it names them and asks before it moves them to `BepInEx/.macheim-clean-backups`, where you can get them back.

## The details

- Each installed mod remembers its website. Updates and **Sync & Clean** stay with it.
- A needed mod comes from the same website as the mod you chose. If only the other one has it, or has the right version, it comes from there.
- If you update many mods at once and a newly needed mod could come from either website, install that mod yourself first.
- The two lists are never merged. Mods from both can be in one profile, but that doesn't mean that they work together, or with a server.
- Mods that you copied in by hand have an unknown source. Macheim leaves them alone.
- Files go where r2modman and Gale put them: folders named `plugins`, `patchers` and `config` are found at any depth, for example inside `BepInEx/`. Patchers lie in a folder of their mod, so turning the mod off or removing it also takes its patcher away. Settings that exist are never overwritten.
- BepInEx is installed once in the setup, on its own, without waiting for the mod lists.
- A version change is prepared in a copy of the profile before your files are replaced. Keep your own copies of worlds and of mods that you installed by hand.

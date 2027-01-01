# Profiles, sharing and backups

[Back to the README](../README.md)

A profile is one set of mods with its settings. Macheim remembers which one is active. Don't switch profiles while Valheim is running.

## Share your mods with a friend

**Profiles → Share** makes a `.r2z` file with your mod list, the exact versions, which mods are off, and the settings files you tick. The mods themselves are not in it: your friend's app downloads them.

- Settings can hold server passwords, keys or folder names from your Mac. Macheim leaves files unticked where it spots something like that, but it can miss some, so look through the list. Programs, temporary files and `BepInEx.cfg` are never included.
- Mods that you installed from a file are only named. Your friend has to get them from you.

**Make a code…** uploads the same list and settings to Thunderstore and gives you a short code. Anyone who has the code can read them, and you can't delete them later. Codes stop working after some time, so save a file if you want to keep the profile.

## Use a friend's mods

**Profiles → Import** opens such a file, or a code made by Macheim, r2modman, Thunderstore Mod Manager or Gale. You see the whole list before anything is downloaded. Then Macheim makes a new profile with the same versions. Your current profile and the game stay as they are until you switch.

- Mods or versions that are no longer offered are listed, along with the mods that need them.
- Files that try to write outside the profile, hold links or unpack to more than 100 MB are refused. Anything in them that isn't a settings file is left out.
- Mods are programs, so import only from people you trust.

r2modman and Gale can read Macheim's files too. r2modman only knows Thunderstore, so it can't download mods that are only on Hexium.

## Backups

**Settings → Backups → Create Backup** saves the mod list and the settings of your profiles. It doesn't save your worlds or the mods themselves. Restoring one makes a separate profile and doesn't overwrite the one you use.

Your worlds and characters from the Steam game are in `~/Library/Application Support/IronGate/Valheim`. [Copy that folder](https://lofcgi.github.io/macheim/install.html#worlds) yourself. Worlds that you keep in the Steam Cloud are not in it.

## Where things are

| What | Folder |
|---|---|
| Your profiles | `~/Library/Application Support/com.macheim/profiles` |
| Profiles you deleted | `~/Library/Application Support/com.macheim/deleted-profiles` |
| Mod folders that **Sync & Clean** moved away | `<Valheim>/BepInEx/.macheim-clean-backups` |
| Files of the old item patch ([why?](mac.md#pink-items)) | `<Valheim>/BepInEx/.macheim-compat-backups` |

If you update from a very old Macheim with several profiles, it may not know which one was active. It then keeps the mods that are in the game as a new `Recovered-…` profile and overwrites nothing. Look through it, then switch to the profile you want.

Macheim refuses to replace mod or profile folders that are links to other places (symlinks). Back them up and replace the link with a real folder first.

# Find the mod that breaks my game

> Reads the log and the mod folder, then tells you which mod to switch off first. Changes nothing.

---
My modded Valheim on this Mac has a problem. Find the likely cause. Only read files. Do not change, move or delete anything.

First ask me what happens, when it started, and what I installed or updated just before.

The mod folder is one of these:
- Steam: ~/Library/Application Support/Steam/steamapps/common/Valheim/BepInEx
- Mac App Store: ~/Library/Containers/com.coffeestain.valheim/Data/Macheim/BepInEx
If Steam uses another drive, find the library in ~/Library/Application Support/Steam/steamapps/libraryfolders.vdf.

Read there:
- LogOutput.log, the log of the last modded start. Check its date. If it is older than the problem, ask me to start the game once more.
- plugins (mods that are on) and plugins_disabled (mods that are off). Folder names are Author-Mod.
- config, only the files of the mods you suspect.
The versions are in ~/Library/Application Support/com.macheim/profiles/<profile>/profile.json.

Look for the first real error, not the last. Errors at the end are often caused by an earlier one. Check for missing dependencies, two mods that change the same thing, and a mod older than the current game version. An error in the log is not proof: many mods log errors and still work.

If items are solid pink, that is a Windows shader on a Mac, not a broken install. Check whether ShaderHelperForMac is on and current. It does not fix every mod.

Answer with: the most likely mod and the log lines that point to it, how sure you are, and one thing to try in Macheim, such as turning that mod off, or clicking its version number in Installed Mods (Change version in Macheim 1.4.4) to choose an older one. One change at a time. If it is a bug in a mod, write a short report for its author. If it is a bug in Macheim, write one for https://github.com/lofcgi/macheim/issues. Leave my name and home folder out of both.

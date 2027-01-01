# Match my mods to a server

> Compares your mods with the server's list and shows what to add, change or switch off.

---
I want to join a modded Valheim server from this Mac. Compare my mods with the server's list. Only read files. I make the changes myself in Macheim.

Ask me for the server's mod list: a modpack page, a text list, or a screenshot. Ask which mods the server owner says are required, and which are optional.

My mods are in ~/Library/Application Support/com.macheim/profiles/<profile>/profile.json. Each entry in `mods` has `full_name`, `version` and `enabled`. Ask me which profile if there is more than one.

Compare by full name and exact version, and include the dependencies of each mod. Then give me four lists:
1. Missing: name, version, and whether Thunderstore or Hexium has it.
2. Wrong version: mine, the server's, and which one to choose. I click the version number in Installed Mods for that, or Change version in Macheim 1.4.4.
3. Mods I have and the server does not list. Say which may stop me from joining, and which only change my own screen.
4. Not in either catalog. I would have to get these from the server owner.

Suggest a new profile in Macheim for this server, so my other mods stay as they are. Tell me what you could not check. Macheim does not read a server's requirements, and playing between Mac and Windows has not been tested end to end, so the server owner has the last word.

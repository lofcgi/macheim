# For developers

[Back to the README](../README.md)

## Build it

You need [Node.js](https://nodejs.org/) 24 LTS, current stable [Rust/Cargo](https://rustup.rs/), and the Xcode Command Line Tools. The Tauri CLI is a project dependency. If the build says that `cargo metadata` cannot be found, install Rust with rustup and restart your terminal.

```bash
git clone https://github.com/lofcgi/macheim.git
cd macheim
npm ci
npm test
npm run verify:release
npm run tauri build
```

The DMG will be in `src-tauri/target/release/bundle/dmg/`. Building doesn't require Valheim or .NET.

The app embeds one small DLL of its own, a BepInEx patcher used only for the Mac App Store version of Valheim, alongside its source and a SHA-256/source manifest. To rebuild the patcher, install .NET 9 and run `scripts/build-working-directory.sh`; it only needs the `BepInEx/core` folder. No game or third-party DLLs are redistributed.

## What it is made of

| Layer | Technology |
|-------|-----------|
| Framework | [Tauri v2](https://tauri.app/) |
| Backend | Rust |
| Frontend | React 19 + TypeScript + Tailwind CSS v4 |
| State | Zustand |
| UI icons | Lucide React |

The 1.6.0 download is 14 MB (Intel: 15 MB) and the installed app 38 MB, with the command line tool.

## How it works

- **Finding the game**: parses Steam's `libraryfolders.vdf`, then looks for the Mac App Store version in Applications.
- **BepInEx**: downloads it from Thunderstore with a lookup of its own, patches the config for macOS (`Type = GameObject`) and removes the Gatekeeper quarantine from its dylibs.
- **Mods**: downloads ZIPs, extracts them to the profile, and resolves dependencies with Kahn's algorithm (topological sort). Changes are staged before live files are replaced.
- **Starting the game**: uses `arch -arm64` (native) or `arch -x86_64` (Rosetta) with `DYLD_INSERT_LIBRARIES=libdoorstop.dylib` to load BepInEx into the game. SIP is not disabled. Native needs BepInExPack 5.4.2360 or newer.
- **Mac App Store version**: Unity uses the folder that holds the game app as its working directory. The sandbox can't write there, so a small BepInEx patcher moves the game into its mod folder before any mod loads.
- **App updates**: the download must match Macheim's update signing key before it replaces the app.

Older notes: [DEVLOG.md](../DEVLOG.md), and what was tested for each version in the [releases](https://github.com/lofcgi/macheim/releases), for example the [1.2.0 audit](../RELEASE-1.2.0.md).

The website is in [site/](../site/README.md).

## Contribute

Pull requests are welcome. Fork the repository, make a branch (`git checkout -b feature/my-feature`), commit and push your change, and open a pull request.

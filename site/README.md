# The Macheim website

https://macheim.com/

Plain HTML, CSS and a little JavaScript. There is no build step. Links between files are relative, so it also runs from any folder on a server of your own.

To look at it: `python3 -m http.server -d site 8000`, then open http://localhost:8000.

| What | Where |
|---|---|
| Home page | `index.html` |
| Install help, copying worlds, removing, building | `install.html` |
| What to do if something goes wrong, all limits, questions, open source, thanks | `faq.html` |
| Styles and script for all pages | `style.css`, `site.js` |
| Prompts and the rules for sharing one | `prompts/` |
| Facts for AI agents | `llms.txt` |
| Code that draws the forest, the goat, the textures and the heading font | `art/` |

On a phone, `site.js` turns the download button into "Send link to my Mac". Both downloads are still on `install.html`.

Write for someone who plays Valheim on a Mac and has never used mods or Terminal. Say what they can do, not how it is built, use the names of the buttons in the app, and explain a word like BepInEx where it first appears. What only developers need goes last on a page or into the repository's `docs/`.

The home page stays short: under 450 words. Downloading, installing and common questions come before the part about AI assistants. Details go on the other two pages.

`.github/workflows/website.yml` puts this folder, without this file and `art/`, on GitHub Pages when a change to it reaches `main`, and once a day. It also counts how often the `.dmg` files were downloaded and adds `downloads.json`, which the home page and the badge in the main README read. That file isn't in the repository, so a local copy of the site doesn't show the number. Link previews need full addresses, so `canonical`, `og:url` and `og:image` in the HTML files name that address. Change them if the site moves.

The address is set in the repository under Settings → Pages → Custom domain, so there is no `CNAME` file here. The old address, https://lofcgi.github.io/macheim/, leads to the new one as long as it is set there. Keep links between files relative: then the site works at both.

## When a new version comes out

The version, file sizes, checksums and download links come from GitHub's latest release. If GitHub doesn't answer, the links go to the releases page.

- `data-since="2.0.0"` on an element (and `"since"` in `prompts/index.json`) hides it until that release is out.
- `data-until="2.0.0"` hides it from that release on.

Hidden text is still in the public files. Don't add text about something that hasn't been announced.

The limits, the questions and `llms.txt` hold facts about testing. Read them against the release notes each time.

## Pictures of the app

`img/app-*.webp`, `img/demo.webp` and `img/demo.mp4` show version 1.6.0's own interface, run in a browser with the real mod lists and with stand-ins for the parts that touch the Mac and the game. They must not show anything the released app can't do. If the recording changes, correct `INSTALLED` and `STARTED` in `site.js`: the goat follows those two moments.

## The command line tool

The home page has one sentence about it (`id="cli"`), and `llms.txt` says where the program is. The commands are listed in `docs/command-line.md` and in `skills/macheim/SKILL.md`, not here.

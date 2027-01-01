# The Macheim website

https://lofcgi.github.io/macheim/

Plain HTML, CSS and a little JavaScript. There is no build step. Links between files are relative, so it also runs from any folder on a server of your own.

To look at it: `python3 -m http.server -d site 8000`, then open http://localhost:8000.

| What | Where |
|---|---|
| Home page | `index.html` |
| Install help, removing, building | `install.html` |
| All limits, questions, open source, thanks | `faq.html` |
| Styles and script for all pages | `style.css`, `site.js` |
| Prompts and the rules for sharing one | `prompts/` |
| Facts for AI agents | `llms.txt` |
| Code that draws the forest, the goat, the textures and the heading font | `art/` |

On a phone, `site.js` turns the download button into "Send link to my Mac". Both downloads are still on `install.html`.

The home page stays short: under 450 words, and a heading with two sentences at most per section. Details go on the other two pages.

`.github/workflows/website.yml` puts this folder, without this file and `art/`, on GitHub Pages when a change to it reaches `main`. Link previews need full addresses, so `canonical`, `og:url` and `og:image` in the HTML files name that address. Change them if the site moves.

## The 1.6.0 beta

The site offers 1.6.0-beta.1, because 1.6.0 isn't released yet. The links to its two files are in `index.html` and `install.html`. Its tag is also in `site.js` (`BETA`), `llms.txt` and `prompts/install-macheim.md`. For another beta, change all of them: search for `beta-1.6.0-1` and `1.6.0-beta.1`.

When 1.6.0 is released, revert the commit "Offer the 1.6.0 beta on the website". Everything then points to GitHub's latest release again, and the texts are about 1.6.0. If that release is notarized, also correct the texts about the macOS warning: search for `notariz`, `damaged` and `Open Anyway`.

## When a new version comes out

The number of the latest finished release comes from GitHub, and so do the sizes and checksums of the beta. If GitHub doesn't answer, the links still work.

- `data-since="2.0.0"` on an element (and `"since"` in `prompts/index.json`) hides it until that release is out.
- `data-until="2.0.0"` hides it from that release on.

Hidden text is still in the public files. Don't add text about something that hasn't been announced.

The limits, the questions and `llms.txt` hold facts about testing. Read them against the release notes each time.

## Pictures of the app

`img/app-*.webp`, `img/demo.webp` and `img/demo.mp4` show the interface of the 1.6.0 beta, run in a browser with the real mod lists and with stand-ins for the parts that touch the Mac and the game. They must not show anything the released app can't do. If the recording changes, correct `INSTALLED` and `STARTED` in `site.js`: the goat follows those two moments.

## The command line tool

The home page has one sentence about it (`id="cli"`), and `llms.txt` says where the program is. The commands are listed in the repository's README and in `skills/macheim/SKILL.md`, not here.

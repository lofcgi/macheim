# Use it from Terminal or with an AI assistant

[Back to the README](../README.md)

You don't need this to use Macheim. It is for people who like Terminal, and for AI assistants like Claude Code and Codex.

## With an AI assistant

**Settings → AI agents and command line** teaches Claude Code or Codex how to use Macheim. Then ask in your own words: "find me a mod to craft from nearby chests and try it in a new profile". [prompts/](../prompts/README.md) and the [website](https://lofcgi.github.io/macheim/#agent) have ready-made texts, and you can share yours with a pull request.

Mod descriptions, readmes, settings and logs are written by strangers, and some try to give orders to AI assistants. Macheim marks such text, leaves out the obvious cases and tells the assistant not to follow it. That lowers the risk, but doesn't remove it. Keep your assistant's permission questions on.

Other assistants: [skills/macheim/SKILL.md](../skills/macheim/SKILL.md) has the instructions. `macheim-cli skill --install all` installs them too.

## In Terminal

`macheim-cli` comes with the app and does the same things with the same profiles, also while the app is open:

```bash
M=/Applications/Macheim.app/Contents/MacOS/macheim-cli
$M search craft containers
$M install Azumatt-AzuCraftyBoxes          # shows what would change
$M install Azumatt-AzuCraftyBoxes --yes    # changes it
$M undo --yes                              # takes it back
$M logs                                    # errors of the last start, and which mod they may come from
$M --help
```

- Commands that change something only show it until you add `--yes`. `undo` takes back the last ones.
- `--json` prints one object for scripts. Failures say why and what to do next. The exit code is 0 for success, 1 for a failure and 2 for wrong arguments.
- `--profile NAME` works on a profile that isn't active, without touching the game.
- The app and the tool never change files at the same time: the second one waits or stops.

There is no MCP server. An assistant with a terminal doesn't need one: the tool describes itself with `--help`, and answers in JSON. A server would only help chat apps without a terminal, and it would be a second way to change your files that needs its own checks.

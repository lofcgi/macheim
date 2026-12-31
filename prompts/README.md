# Prompts for AI agents

Copy one of these into Claude Code, Codex or another agent that can use the terminal on your Mac.

| Prompt | Use it to |
|---|---|
| [find-and-install.md](find-and-install.md) | describe what you want and get mods for it, in a new profile |
| [update-safely.md](update-safely.md) | update everything and go back if something breaks |
| [fix-errors.md](fix-errors.md) | find the mod behind a crash, a black screen or an error |
| [change-settings.md](change-settings.md) | make the game easier, harder or more convenient |

They need Macheim 1.6.0 or newer. They work better with the skill: **Settings → AI agents and command
line → Add to Claude Code** or **Add to Codex**.

Keep your agent's permission questions on. Mods are programs that run with your rights, and their
descriptions are written by strangers. `macheim-cli` shows each change before it makes it and can take
it back, but it can't judge whether a mod is good.

## Share your own prompt

1. Fork the repository and copy [TEMPLATE.md](TEMPLATE.md) to `prompts/your-prompt.md`.
2. Try it with a real agent. Say which agent and which Macheim version you used.
3. Add a line to the table above and open a pull request.

What gets merged:

- It does one job that other players have too, in plain words.
- It lets the user see mods and changes before they are installed. No "don't ask me", no switched-off
  permissions.
- It uses `macheim-cli` and doesn't tell the agent to edit the game's files by hand, to download from
  other places, or to run a script from the internet.
- It has no names, server addresses, passwords or invite codes.

Any language is fine. Please add one English line on what it does.

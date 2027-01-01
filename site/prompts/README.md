# Share a prompt

These prompts are shown on the Macheim website. They are plain text you give to an AI agent that can read files on your Mac.

To add one:

1. Add a file to this folder, for example `my-prompt.md`, in this form:

   ```
   # What it does, in a few words

   > One sentence: what the agent does, and what it does not touch.
   > By your-github-name

   ---
   The prompt itself.
   ```

   The `By` line is optional.
2. Add its file name to `index.json`.
3. Open a pull request. Say which agent you used and what happened when you ran it.

A prompt is accepted if

- you ran it on a Mac, and it did what it says;
- it asks before it changes, moves or deletes anything, and doesn't use `sudo`;
- it doesn't turn off macOS security or skip a warning without telling the reader;
- it only uses commands that exist, and has no passwords, names or home folders in it;
- it sends people to the mod's own page or to the two catalogs, not to file mirrors.

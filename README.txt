OpenSmash mods

Private snapshot of the installed mod folders and mods.json load order.
Includes the Cuphead compact HUD repair for larger matches.

UPDATING
Run Update.bat from OpenSmash/mods. It downloads the latest main branch,
closes the game and launcher from this installation, replaces local edits,
and deletes extra files and mod folders that are not in GitHub.
It then applies the mods and builds the required OpenSmash plugins.
After the initial setup, Git downloads only new repository data.
Keep local development and personal extras outside this mods folder.

The repository is private. GitHub may ask you to sign in with an account
that has access. No credentials are included in this repository.
Git must be available (Git for Windows, or the bundled Git in Codex).
If Git is missing, install it from https://git-scm.com/download/win.

Place these contents in OpenSmash/mods. The updater also handles a folder
downloaded as a ZIP without existing Git history. OpenSmash regenerates
the .characters cache after it is removed during synchronization.
Game files, keys, saves, and OpenSmash build outputs are not included.

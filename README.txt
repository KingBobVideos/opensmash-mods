OpenSmash mods

Mod folders and mods.json load order for OpenSmash.
Includes the Cuphead compact HUD repair for larger matches.

FIRST SETUP
Download the single Setup.bat file, put it inside OpenSmash/mods,
and double-click it. It populates the folder and applies/builds the mods.
The initial mod collection is approximately 7.5 GB.
No GitHub account is needed: this repository is public.
If Git is unavailable, setup downloads a verified portable copy once
into your local application-data folder, without an administrator install.

UPDATING
Run Update.bat from OpenSmash/mods. After initial setup, Git downloads
only new repository data. The updater closes the game and launcher from
this installation, replaces local edits, and deletes extra files and mod
folders that are not in GitHub. It then applies/builds the mods.
Keep local development and personal extras outside this mods folder.

OpenSmash regenerates the .characters cache during the apply step.
Game files, keys, saves, and OpenSmash build outputs are not included.

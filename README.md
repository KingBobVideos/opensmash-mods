# OpenSmash plugin source

Source snapshot from December 27, 2026. Development included AI assistance. This branch is for reviewing source and keeping backups. Install playable mods from the main branch.

## Projects

- [Super Mario and Elephant Mario](Tools/Rust/Projects/super-mario-link-test) contains the shared plugin and its local attacks crate. This is the working project used for the Cloud Mario changes. The local build is ahead of the December 23 main branch.
- [Echo Selector](Tools/Rust/Projects/echo-selector) and [Echo Controller Shortcut](Tools/Rust/Projects/echo-controller-shortcut-recovered) contain the UI plugins. The latter is a recovered source snapshot.
- [Custom movesets](Mod%20Library/Custom%20Movesets) contains historical Waluigi, Bandana Dee and Mario iterations. Folder names identify the individual experiments.
- [Echo fighters](Mod%20Library/Movesets) contains the Barrel Blast DK and Dread Samus custom projects.
- [Elephant Mario](Animation%20Projects/Elephant%20Mario) includes earlier hitbox projects.

## Building

Use each project's Cargo.toml, lockfile and build scripts. The main Mario project uses the Skyline toolchain and expects Smashline 2.0.0 next to the project directory. Other snapshots reference different versions and local paths. See the project READMEs for details. External dependencies, the game, working Blender scenes and local test environments are separate.

Historical versions are retained for reference. They may differ from installed binaries. This is a plugin source backup, with upstream notices preserved where present.

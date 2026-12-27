# OpenSmash plugin source

Source snapshot from December 27, 2026. Development included AI assistance. This branch is for reviewing source and keeping backups. Install playable mods from the main branch.

## Projects

- [Super Mario and Elephant Mario](Super%20Mario/super-mario-link-test) contains the shared plugin and its local attacks crate. This is the working project used for the Cloud Mario changes. The local build is ahead of the December 23 main branch.
- [Echo Selector](Echo%20Selector/echo-selector) and [Echo Controller Shortcut](Echo%20Selector/echo-controller-shortcut-recovered) contain the UI plugins. The latter is a recovered source snapshot.
- [Waluigi](Waluigi), [Bandana Dee](Other%20Fighters/Bandana%20Dee) and [Mario](Super%20Mario/Mario%20Down%20Taunt%20Test) contain historical moveset iterations. Folder names identify the individual experiments.
- [Echo fighters](Other%20Fighters/Echo%20Fighters) contains the Barrel Blast DK and Dread Samus custom projects.
- [Elephant Mario](Super%20Mario/Elephant%20Mario) includes earlier hitbox projects.

## Building

This is a source snapshot. The original PowerShell builds for Super Mario and Echo Selector resolve the Rust toolchain two directories above each crate. In this layout that is the checkout root. Supply cargo and rustup there or configure the scripts for your local toolchain. Keep dependencies and build outputs outside published commits. Use each project's Cargo.toml, lockfile and build scripts. The main Mario project uses the Skyline toolchain and expects Smashline 2.0.0 next to the project directory. Other snapshots reference different versions and local paths. See the project READMEs for details. External dependencies, the game, working Blender scenes and local test environments are separate.

Historical versions are retained for reference. They may differ from installed binaries. This is a plugin source backup, with upstream notices preserved where present.

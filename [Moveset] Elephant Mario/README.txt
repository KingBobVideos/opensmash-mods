Elephant Mario body layout — Luigi c120 only

This folder supplies the Elephant assets for [Moveset] Super Mario. The single super_mario.nro handles the swap, hurtbox reset and attacks. Keep the two folders and Adjustments - Super Mario enabled together.
Source and rebuild instructions are in Ultimate Mod Lab/Tools/Rust/Projects/super-mario. The module uses the 18 original capsule definitions, including four trunk capsules. Training verified 18 records with distinct collision handles and four moving trunk bounds during jab one. Individual incoming hit tests were not performed.
Layout authoring copy and JSON: Animation Projects/Elephant Mario/Exports/Hurtbox Draft.

OpenSmash compatibility (2026-12-11): removed 7,602 legacy Luigi visibility nodes targeting meshes absent from Elephant, across 284 body clips. Normalized the dummy-body visibility channel from c00bodyShape to the game controller name c00body in 46 clips. Bone transforms and authored valid Elephant visibility keys are preserved. Lab originals remain unchanged.

Running compatibility repair: five clips had odd relative name-string offsets that the native game treats as tagged pointers. Aligned270 string references without changing animation payload bytes. All355 body clips now pass the alignment check. Stale Luigi eye-material channels and orphan bone channels were also removed from fallback clips. Tested running/braking/falls/jumps/basic attacks and form switching for4200frames without a crash. For future exports, .source/align_animation_strings.py checks this condition without external dependencies; use --fix only on a backed-up export.

Elephant Mario body layout — Luigi c120 only

Installs 18 user-placed hurtbox capsules, including four trunk capsules. No ear capsules.
Uses the native full-list reset audited against the installed 13.0.5 binary; startup signatures disable the change on unsupported text. Restores the custom defaults after native reset, without resetting hurtbox status every frame.
Source: Codex workspace work/migration-1305/elephant-body.
Rebuild: work/migration-1305/build-elephant-body.ps1.
Layout authoring copy and JSON: Animation Projects/Elephant Mario/Exports/Hurtbox Draft.
This full moveset folder includes models, animations and the body/hurtbox plugin. Disable the entire folder to disable Elephant Mario. Do not disable it expecting only a hurtbox change.
Build/offline checks passed; in-game verification pending.

Consolidated in the Lab on 2026-12-10. Former asset folder: Experiment - Elephant Mario Luigi c120. Former body folder: Adjustments - Elephant Mario. In OpenSmash, Adjustments - Super Mario/elephant_forms.nro connects Super Mario and this fighter.

OpenSmash compatibility (2026-12-11): removed 7,602 legacy Luigi visibility nodes targeting meshes absent from Elephant, across 284 body clips. Normalized the dummy-body visibility channel from c00bodyShape to the game controller name c00body in 46 clips. Bone transforms and authored valid Elephant visibility keys are preserved. Lab originals remain unchanged.

Running compatibility repair: five clips had odd relative name-string offsets that the native game treats as tagged pointers. Aligned270 string references without changing animation payload bytes. All355 body clips now pass the alignment check. Stale Luigi eye-material channels and orphan bone channels were also removed from fallback clips. Tested running/braking/falls/jumps/basic attacks and form switching for4200frames without a crash. For future exports, .source/align_animation_strings.py checks this condition without external dependencies; use --fix only on a backed-up export.

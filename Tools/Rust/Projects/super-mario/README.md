# Super Mario for OpenSmash

Run build.ps1 from PowerShell to build super_mario.nro. The target is OpenSmash 13.0.5. Keep the desktop signature checks in place. Recompile the desktop plugin after changing the NRO.

The plugin combines the form manager in src/lib.rs, the Elephant body reset in src/body.rs, and the local attacks crate. The capsule data came from the previous Elephant body plugin. Part zero now registers 18 records in 20 available slots. A shape-only reset used to leave the count at 11. Only the single-part Luigi c120 layout is supported. Training verified all 18 records and distinct collision handles after the initial swap and a count of 18 on re-entry. The diagnostic build tracked four moving trunk bounds for 30 jab frames. This test did not individually strike each capsule.

Use the Super Mario slot and down taunt to switch. Mario uses colors 40 through 47. Elephant uses Luigi 120. Keep the two asset packs enabled. Do not load the old Revamped, possession, forms, body, or attacks plugins alongside this one. Some effect registrations are retained for loader compatibility.

The staging and verification scripts and the Pre-Unified backup are under Animation Projects/Elephant Mario/Transformation Audit. The backup includes the old mods and manifests. It predates the installation and should not be applied over later mod changes.
## Cappy Throw

Regular Super Mario alone uses the archived ground and air throws for neutral special. The two d00special[n/airn] motion files live in c40 and are shared with c41 through c47 via the existing config. The script names remain game_specialn and game_specialairn. The eight-color effect pack in Adjustments - Super Mario is required.

The source clips release at frame 60. A 2.5x windup reaches it at about 24 gameplay frames. On an outward hit, Cappy attaches to the opposing fighter and starts the 60-frame capture animation. The effect and returning 3% hit remain on a miss. Shielding recalls the hat. Held B adds up to five ticks of hover.

## Possession

The unified plugin owns all capture states and input routing. Do not load the standalone possession plugin. Each of the eight motion lists gains cappy_capture using the shared c40 clip. Keep the stock neutral special names for the throw.

The captured fighter uses Mario's inputs for up to 600 active frames. Taunt during an actionable state to leave early. The down-taunt binding is consumed before requesting a form change. A human target's first mash caps the session at 300 frames and further mash credit scales with damage. Normal CPU movement is ignored. The archived edge ejection and linked KO behavior remain. Startup is interrupted if the target takes damage.

Before-Possession stores the previous installed binaries and motion lists under Transformation Audit. CappyThrowSource is the matching Rust snapshot. For a full rollback to the pre-Cappy build use super-mario-baseline-v1 with its matching source archive. Rebuild the desktop plugin cache when swapping versions.

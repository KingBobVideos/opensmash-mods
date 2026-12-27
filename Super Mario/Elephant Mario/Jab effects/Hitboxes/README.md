# Elephant Mario attack scripts

This is a Skyline plugin for Smashline, restricted to Luigi costume 120. It belongs alongside the existing Elephant Mario body plugin. Preserve the existing plugin.nro. The separate elephant_attacks.nro contains the gameplay scripts. Use User jabs/Exports for attacks 11 and 12 and Swing jabs/Exports for attack 13. No separate script is registered for the three low variants. The combined c02attacklw3 motion plays the three hits.

Timing is baked into the 60 fps actions. All four swipes play at 1.00x. The table uses zero-based motion frames. Keep dash transform nodes sorted by name when exporting. OpenSmash Training HBTrainJ measured 30.5 units in both directions with motion energy enabled. Add one for Blender scene frames. All distances are in game units. X is zero on the top joint. Y is height and Z is forward. Future trunk or torso key changes leave these volumes alone. Root travel still moves every volume with the fighter.

| Move | Active frames | Base % | Launch | Behavior |
| --- | --- | --- | --- | --- |
| Jab 1 | 5–8 | 2.2 | 78° | Follow-up enabled on motion frame 15 |
| Jab 2 | 6–10 | 1.7 | 78° | Follow-up enabled on motion frame 16 |
| Jab 3 | 7–11 | 4 | 68° | Upward finisher |
| Down tilt | 5–9, 17–21, 32–38 | 2.2, 1.7, 4 | 85°, 85°, 74° | Three low swipes from one input |
| Dash | 7–14, 15–18 | 15, 11 | 45° | Single hit, weaker late. Clears on 19 before the run-out |
| Neutral air | 4–7, 8–23 | 12, 7 | 60°, 80° | Single hit with shrinking radius. Landing flag from 3 through 34, cancel enabled on 40 |
| Air Spin up smash | 9–11, 12–22 | 16 | 86° | Charge on 6, launch on 9. One hit shifts from body to head. |
| High Jump up air | 9–19 | 13 | 85° | One upward impulse (+1.35) on 8. Landing enabled 3–37. |
| Hip Drop | 16–31 | 12 | 270° | Downward strike. Landing flag from 3 through 32 |
| Hip Drop landing | 1–3 | 3 | 72° | Low splash to both sides |

The two early swipes add reaction frames to help the next hit connect. These are initial tuning values. The belly lunge has no armor. Hip Drop sets main speed to (0, +0.65) on frame 3 and (0, -3.8) on frame 16. Gravity and air control remain enabled. Each speed command restores the prior speed-check flag immediately. The landing splash requires touchdown during frames 3 through 32. OpenSmash Training HBTrainH recorded both jump heights and a subsequent dash and jump.

## Review and tests

Hitbox review.mp4 shows the commands projected over Blender renders at normal and one-fifth speed. The marks above the animation show the active frames. Contact frames.jpg collects all 12 phases. These are offline projections. They do not simulate collision, shields, knockback or hitstop.

Run build.ps1 using the Lab's Rust toolchain and verify.ps1 to replay the callbacks against the offline test harness. The script source in src/lib.rs is authoritative. The test records commands in trace.txt and exports hitboxes.json. preview.py regenerates the overlay using the local render cache. The original release was e8ab96ca. The local revision replaces both gameplay and per-move visual effect scripts. Rebuild the OpenSmash plugin cache after changing elephant_attacks.nro. Confirm the loaded DLL is current by checking for [jab fx] during the combo. The Lab uses Adjustments - Elephant Mario Attacks/plugin.nro. Disable that companion when disabling the Lab moveset.

Before release, use Training to check both facings, jab linking and all three low contacts at 0% and higher damage, dash run-out against a fresh target, early versus late neutral air, Hip Drop's meteor and landing, and ordinary Luigi as a control. Check aerial landing lag and the 97-frame neutral-air recovery separately.

## Reference data

- [Mario jab sequence](https://www.ssbwiki.com/Mario_(SSBU)/Neutral_attack) for the damage progression. The angles and timing are tuned for this rig.
- [King K. Rool dash attack](https://www.ssbwiki.com/King_K._Rool_(SSBU)/Dash_attack) for the two phases. The late window is shortened here.
- [King Dedede neutral air](https://www.ssbwiki.com/King_Dedede_(SSBU)/Neutral_aerial) for the clean and late hit data.
- [Smash Script ACMD helpers](https://github.com/blu-dev/smash-script/blob/development/src/macros.rs) for the command interface.

## Form routing

The Super Mario possession project uses high-priority, separate game and effect scripts in src/side.rs. The Elephant form can be switched in after agent creation. Register on the c120 and default Luigi routes, check the live color for every callback, and delegate other colors to Smashline's original function when present. An absent original script does nothing. The three jab scripts request sys_attack_arc_d and sys_attack_speedline on frames 6, 8 and 8 respectively. Other c120 effect callbacks stay empty. Shared collision feedback, audio and expression scripts are unchanged.

The host test models live color dispatch on both registration routes with c120 and four controls. It checks delegation to a stub. Verify actual stock Luigi separately. OpenSmash Training logs and input sequences live under diagnostics/spot-dodge/HBTrainE through HBTrainG.




## Pull Handle down smash

The Elephant c120 animation uses a 66-frame release with the hold at frame 13. Keep the existing frame 57 interrupt gate. The ring, cord and socket are on the fighter. The two Burst visibility tracks stay off in the game export.

Frame 18 generates two independent projectiles through the native Luigi fireball article slot. Only a synchronous spawn from pull_smash supplies a block ticket. Ordinary fireballs delegate to their original status callbacks. The c120 article model includes the block and hides it for ordinary shots. See src/blocks.rs and src/block_path.rs.

A short downward ray at each center (16.5 units either side) chooses the path. Over ground, each side plays its own sampled animation with an indirect 17% hit at 52 degrees on frames 20�26. Over open space the block starts full size, falls immediately and hits at 270 degrees from frame 20 until contact or expiry. Both hitboxes can reflect. A reflected block moves back toward the source side, rising if it was falling. The handle has no attack.

The installation overlay is under Down Smash - Pull Handle/Game/Install. Game/Articles holds the prior plugin, animation, config and fireball files. Regenerate the model and sampled paths with artF.py from the down smash directory in Blender before recompiling if the source prop changes. Review the config against subsequent mod changes before rerunning the export.

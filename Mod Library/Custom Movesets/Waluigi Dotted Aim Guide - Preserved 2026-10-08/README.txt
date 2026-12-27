Reusable dotted aim guide, preserved 2026-10-08.
Source: src/aim_guide.rs. 12 white dots; horizon 14 frames; starts at current ball position (no swing-delay compensation). Integrates launch_velocity with gravity0.08 and terminal fall speed4.5. Stops at first floor/wall; redistributes all dots across shortened trajectory, without bounce prediction.
Custom effect: waluigi_aim_dot. Flat 64-sided circle mesh, camera-facing skeleton, double-sided unlit material, white texture. Scale0.0715 to0.0572; alpha0.75 to0.20. Per-player effect handles update in place and clear on swing/dodge/catch/interruption.
Assets remain installed but unused by the arrow guide. To reuse later, port this aim_guide.rs into current source and rebuild; do not restore the whole old plugin over future gameplay changes. Reference config lists assets under new-dir-files fighter/dolly/cmn.
Archived plugin SHA256 A5963A62BA1418622C55D784E7282DACCBC3F3470BD01D014C7F155864EA477C.

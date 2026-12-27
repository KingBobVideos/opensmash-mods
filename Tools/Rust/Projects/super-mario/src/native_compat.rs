//! Coexistence with CSK's costume-path/loader and ARCropolis's card hooks.
//!
//! EIA CALLS these entries; it does not install hooks on them. Existing Skyline
//! absolute jumps must remain in place for added costumes and lazy portraits.
//! All EIA hook sites and other native helpers still require exact bytes.
const PORTRAIT_PATH: usize = 0x0323_8a70;
const ORIGINAL_PREFIX: &[u32] = &[0xd106c3ff, 0xa91667fc, 0xa9175ff8, 0xa91857f6];
const DRAW_CARD: usize = 0x019f_d290;
const DRAW_PREFIX: &[u32] = &[0xa9ba6ffc, 0xa90167fa, 0xa9025ff8, 0xa90357f6];
const LOAD_BY_HASH: usize = 0x0323_c4e0;
const LOAD_PREFIX: &[u32] = &[0xd10243ff, 0xf9001bfb, 0xa90467fa, 0xa9055ff8];
const MAP_CONTROLS: usize = 0x0175_0dd0;
const MAP_PREFIX: &[u32] = &[0xd10203ff, 0xf90023f7, 0xa90557f6, 0xa9064ff4];

// The 16-byte absolute jump replaces only the entry prefix. Independently
// verify the untouched 13.0.5 body, not just the recognizable jump opcode.
pub const SIGNATURES: &[(usize, &[u32])] = &[
    (0x0323_8a80, &[
        0xa9194ff4, 0xa91a7bfd, 0x910683fd, 0xaa0003f4,
        0xd2f82018, 0xf2409e9f, 0x92481e8a, 0x1a9f07e8,
        0xeb18015f, 0xaa1f03e0, 0x1a9f17e9, 0x7100b85f,
    ]),
    (0x019f_d2a0, &[
        0xa9044ff4, 0xa9057bfd, 0x910143fd, 0xd10783ff,
        0xf9411408, 0xd2f8201c, 0x92481d0a, 0x92409d09,
        0x92409c36, 0xeb1c015f, 0x2a0403f4, 0xaa0003f3,
    ]),
    (0x0323_c4f0, &[
        0xa90657f6, 0xa9074ff4, 0xa9087bfd, 0x910203fd,
        0xaa0003fa, 0xf8440f49, 0x2a0303f6, 0xaa0203f5,
        0xaa0103f4, 0xaa0003f3, 0xb4000229, 0xf9400288,
    ]),
    // WuBor/HDR may own this entry. EIA wraps its native callers instead.
    (0x0175_0de0, &[
        0xa9077bfd, 0x9101c3fd, 0x3100043f, 0x540077e0,
        0x93407c37, 0xf10022ff, 0x54009f62, 0xaa0203f3,
        0xf900005f, 0xb4007723, 0xf9400874, 0xb9409e82,
    ]),
    // 3.0: third-member preloader, native count loop, exact request transfer,
    // and native third input-resource allocation/selection/destruction.
    (0x017e64d0, &[0xa9ba6ffc, 0xa90167fa, 0xa9025ff8, 0xa90357f6, 0xa9044ff4, 0xa9057bfd]),
    (0x017e64a4, &[0xb9405e61, 0xaa1303e0, 0xa9567bfd, 0xa9554ff4, 0xf94093fc, 0xa95457f6, 0xa9535ff8, 0x9105c3ff, 0x14000003]),
    (0x00658b28, &[0xb9401668, 0x7100051f, 0x5400022b, 0xaa1f03f4, 0x91006275, 0xb8747aa1, 0xb940e262, 0x2a1f03e0, 0x97f5554e, 0xf960ae68, 0xf960aa69, 0x91000694, 0xf8297900, 0xf960aa68, 0x91000508, 0xf920aa68, 0xb9801668, 0xeb08029f, 0x54fffe6b]),
    (0x006585b0, &[0x394002a8, 0x528b2209, 0x38296a68, 0x394006a8, 0xaa1303e0, 0x390002a8, 0x97ffdd6a, 0x32001fe8]),
    (0x006555ac, &[0xb9400af4, 0x3100069f, 0x54000460, 0x321c03e0]),
    (0x0065563c, &[0xf920ce75, 0xf920c27f, 0xf920be7f]),
    (0x0064fbf4, &[0xb9400929, 0x6b08013f, 0x540000c1, 0x321f03e8, 0x8b080e68, 0xf960c514, 0xf920be74, 0x14000002]),
    (0x0065172c, &[0xb9400a88, 0x3100051f, 0x540000e0, 0xf960ce60, 0xb40000a0, 0xf9400008, 0xf9400508, 0xd63f0100, 0xf920ce7f, 0xf920c27f]),
    // Temporary exit-trace-r1 native retirement boundaries (read-only probes).
    (0x006524e0, &[0xd10143ff, 0xa9015ff8, 0xa90257f6, 0xa9034ff4, 0xa9047bfd, 0x910103fd, 0x528b2408, 0x8b080016, 0x394002c8, 0x71001d1f, 0x540068a0, 0xf96d3414, 0xaa0003f3, 0xb4000554, 0xb9402288, 0x34000168]),
    (0x00652684, &[0xf96d1e74, 0xb4000694, 0xf960aa68, 0xb5000088]),
    (0x006528f0, &[0xf96d2274, 0xb40006f4, 0xf960aa68, 0xf100051f]),
    (0x00652b6c, &[0xf96d2674, 0x528b23f7, 0xb40006f4, 0xf960aa68]),
    (0x00652d24, &[0xf96d3a74, 0x8b170277, 0xb4000554, 0xb9402288]),
    (0x00652e9c, &[0xf960aa74, 0xb4000194, 0xaa1f03e8, 0x320003f5]),
    (0x00653130, &[0xaa1303e0, 0x97fff94b, 0xf960de75, 0xf900367f]),
    (0x006531c0, &[0xb980e268, 0x7100211f, 0x54000362, 0xb0026689]),
    (0x00653214, &[0x32000be8, 0x390002c8, 0xa9447bfd, 0xa9434ff4, 0xa94257f6, 0xa9415ff8, 0x910143ff, 0xd65f03c0]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    Pristine,
    ExistingHelperHook { target: u64 },
    Mismatch { offset: usize, expected: u32, actual: u32 },
}

pub fn check(offset: usize, expected: &[u32], text_base: u64, read: impl Fn(usize) -> u32) -> Check {
    let mismatch = expected.iter().copied().enumerate().find_map(|(i, want)| {
        let at=offset+i*4;
        let actual=read(at);
        (actual!=want).then_some(Check::Mismatch { offset:at,expected:want,actual })
    });
    let Some(mismatch)=mismatch else { return Check::Pristine; };
    // Smashline 2 replaces only the owner-table LOAD with game_animcmd_owner.
    // EIA does not hook or call this site. Preserve its branch, verify both
    // table-address instructions and the untouched native continuation. The
    // table digest is independently checked before installation in main().
    if offset == 0x033a_d51c && expected == &[0xb0008d88,0x911f9108,0xb8767908]
        && read(offset)==expected[0] && read(offset+4)==expected[1] {
        let branch=read(offset+8);
        if branch >> 26 == 0b000101 {
            let continuation: &[u32] = &[0x7101d51f,0x54fffce8,0x2a0803e8,0xf0008be9];
            if continuation.iter().enumerate().all(|(i,w)|read(offset+12+i*4)==*w) {
                let delta=(((branch & 0x03ff_ffff) as i32)<<6>>6) as i64 * 4;
                let target=(text_base+offset as u64+8).wrapping_add(delta as u64);
                if target>=0x10000 && target<1u64<<48 && target&3==0 {
                    return Check::ExistingHelperHook {target};
                }
            }
        }
    }
    let approved = match offset {
        PORTRAIT_PATH => ORIGINAL_PREFIX,
        DRAW_CARD => DRAW_PREFIX,
        // CSK load_ui_file_hook records the manager/priority/flags and
        // forwards the complete original call. Do not bypass its entry.
        LOAD_BY_HASH => LOAD_PREFIX,
        MAP_CONTROLS => MAP_PREFIX,
        _ => return mismatch,
    };
    if expected!=approved { return mismatch; }

    // A64HookFunction's aligned far jump: ldr x17, #8; br x17; .quad target.
    // Do not follow or rewrite its target or try to bypass the other plugin.
    if read(offset)!=0x58000051 || read(offset+4)!=0xd61f0220 { return mismatch; }
    let target=read(offset+8) as u64 | ((read(offset+12) as u64)<<32);
    if target<0x10000 || target>=1u64<<48 || target & 3 != 0 ||
        (text_base+offset as u64..text_base+offset as u64+16).contains(&target) {
        return mismatch;
    }
    // An approved entry must have an anchor: never silently accept a new
    // whitelist entry whose native body was accidentally omitted.
    let Some(&(at, body)) = SIGNATURES.iter().find(|(at,_)| *at==offset+16) else {
        return mismatch;
    };
    for (i, &want) in body.iter().enumerate() {
        let actual=read(at+i*4);
        if actual!=want { return Check::Mismatch {offset:at+i*4,expected:want,actual}; }
    }
    Check::ExistingHelperHook {target}
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn mapper_detour_is_allowed_only_with_every_native_body_word_intact() {
        let body = SIGNATURES.iter().find(|(at,_)| *at == MAP_CONTROLS+16).unwrap().1;
        let mut data: Vec<u32> = MAP_PREFIX.iter().chain(body).copied().collect();
        let inspect = |data: &[u32]| check(MAP_CONTROLS, MAP_PREFIX, 0x7100000000,
            |at| data[(at-MAP_CONTROLS)/4]);
        assert_eq!(inspect(&data), Check::Pristine);
        data[..4].copy_from_slice(&[0x58000051,0xd61f0220,0x98765400,0x71]);
        assert_eq!(inspect(&data), Check::ExistingHelperHook { target: 0x7198765400 });
        for i in 4..data.len() {
            data[i] ^= 1;
            assert!(matches!(inspect(&data), Check::Mismatch { offset, .. }
                if offset == MAP_CONTROLS+i*4));
            data[i] ^= 1;
        }
        for at in [0x0175_4650, 0x0175_5160] {
            assert!(matches!(check(at, MAP_PREFIX, 0x7100000000,
                |offset| data[(offset-at)/4]), Check::Mismatch {..}));
        }
    }
    fn image() -> Vec<u32> {
        ORIGINAL_PREFIX.iter().chain(SIGNATURES[0].1).copied().collect()
    }
    fn inspect(image:&[u32]) -> Check {
        check(PORTRAIT_PATH,ORIGINAL_PREFIX,0x7100000000,|at| image[(at-PORTRAIT_PATH)/4])
    }
    fn hooked() -> Vec<u32> {
        let mut data=image();
        data[..4].copy_from_slice(&[0x58000051,0xd61f0220,0x98765400,0x71]);
        data
    }
    #[test] fn pristine_and_known_detour_both_keep_the_original_guard() {
        assert_eq!(inspect(&image()),Check::Pristine);
        assert_eq!(inspect(&hooked()),Check::ExistingHelperHook {target:0x7198765400});
    }
    #[test] fn damaged_native_body_is_rejected_even_with_a_valid_jump() {
        let mut data=hooked(); data[8]^=1;
        assert!(matches!(inspect(&data),Check::Mismatch {offset:0x0323_8a90,..}));
    }
    #[test] fn arbitrary_patches_are_not_treated_as_hooks() {
        for (index,value) in [(0,0x14000000),(1,0xd61f0200),(2,0),(2,3),(3,0x10000)] {
            let mut data=hooked(); data[index]=value;
            if index==2 && value==0 { data[3]=0; }
            assert!(matches!(inspect(&data),Check::Mismatch {..}));
        }
    }
    #[test] fn another_entry_or_an_eia_hook_site_remains_strict() {
        let data=hooked();
        assert!(matches!(check(0x1a12f60,ORIGINAL_PREFIX,0x7100000000,
            |at|data[(at-0x1a12f60)/4]),Check::Mismatch {..}));
    }
    #[test] fn self_targeting_hook_is_rejected() {
        let mut data=hooked(); data[2]=PORTRAIT_PATH as u32; data[3]=0x71;
        assert!(matches!(inspect(&data),Check::Mismatch {..}));
    }
    #[test] fn arcropolis_card_hook_is_allowed_but_its_native_body_is_checked() {
        let mut data:Vec<u32>=DRAW_PREFIX.iter().chain(SIGNATURES[1].1).copied().collect();
        data[..4].copy_from_slice(&[0x58000051,0xd61f0220,0x98765400,0x71]);
        assert_eq!(check(DRAW_CARD,DRAW_PREFIX,0x7100000000,|at|data[(at-DRAW_CARD)/4]),
            Check::ExistingHelperHook {target:0x7198765400});
        data[7]^=1;
        assert!(matches!(check(DRAW_CARD,DRAW_PREFIX,0x7100000000,|at|data[(at-DRAW_CARD)/4]),Check::Mismatch {..}));
    }
    fn loader_image() -> Vec<u32> {
        LOAD_PREFIX.iter().chain(SIGNATURES[2].1).copied().collect()
    }
    fn inspect_loader(data: &[u32]) -> Check {
        check(LOAD_BY_HASH, LOAD_PREFIX, 0x7100000000, |at| data[(at-LOAD_BY_HASH)/4])
    }
    #[test] fn csk_loader_hook_and_pristine_loader_are_accepted() {
        let mut data = loader_image();
        assert_eq!(inspect_loader(&data), Check::Pristine);
        data[..4].copy_from_slice(&[0x58000051, 0xd61f0220, 0x98765400, 0x71]);
        assert_eq!(inspect_loader(&data), Check::ExistingHelperHook {target: 0x7198765400});
    }
    #[test] fn csk_loader_requires_every_native_body_anchor() {
        for index in 4..16 {
            let mut data = loader_image();
            data[..4].copy_from_slice(&[0x58000051, 0xd61f0220, 0x98765400, 0x71]);
            data[index] ^= 1;
            assert!(matches!(inspect_loader(&data), Check::Mismatch {offset, ..}
                if offset == LOAD_BY_HASH + index*4));
        }
    }
    #[test] fn csk_loader_rejects_malformed_or_self_targeting_detours() {
        for prefix in [
            [0x58000051, 0xd61f0200, 0x98765400, 0x71],
            [0x58000051, 0xd61f0220, 0, 0],
            [0x58000051, 0xd61f0220, 0x98765401, 0x71],
            [0x58000051, 0xd61f0220, LOAD_BY_HASH as u32 + 8, 0x71],
        ] {
            let mut data = loader_image();
            data[..4].copy_from_slice(&prefix);
            assert!(matches!(inspect_loader(&data), Check::Mismatch {..}));
        }
    }
    #[test] fn approved_helper_offsets_do_not_accept_an_unrecognized_signature() {
        let mut data = loader_image();
        data[..4].copy_from_slice(&[0x58000051, 0xd61f0220, 0x98765400, 0x71]);
        assert!(matches!(check(LOAD_BY_HASH, ORIGINAL_PREFIX, 0x7100000000,
            |at| data[(at-LOAD_BY_HASH)/4]), Check::Mismatch {..}));
    }
}

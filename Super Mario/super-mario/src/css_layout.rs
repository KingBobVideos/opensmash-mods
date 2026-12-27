//! Add the third portrait to the CSS resource selected by ARCropolis.
//! No stock layout, texture, shader, or pointer is embedded or retained.
//! Unsupported inputs are returned untouched by the caller. All edits are
//! transactional: the original buffer is copied over only after full success.
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

pub const PATH: &str = "ui/layout/menu/chara_select_base/chara_select_base/layout.arc";
pub const MAX_SIZE: usize = 32 * 1024 * 1024;
const PANEL: &str = "chara_select_base_lct_panel";
const LAYOUT: &str = "blyt/chara_select_base_lct_panel.bflyt";
const MAP: [(&str, &str); 3] = [
    ("dash_bg_color", "eia3_bg_color"),
    ("set_rep_dash_chara", "set_rep_eia3_chara"),
    ("dash_bg_line", "eia3_bg_line"),
];
type Result<T> = std::result::Result<T, &'static str>;
fn need(ok: bool, why: &'static str) -> Result<()> { if ok { Ok(()) } else { Err(why) } }
fn bytes(d: &[u8], p: usize, n: usize) -> Result<&[u8]> {
    d.get(p..p.checked_add(n).ok_or("overflow")?).ok_or("truncated resource")
}
fn u16at(d: &[u8], p: usize) -> Result<usize> { Ok(u16::from_le_bytes(bytes(d,p,2)?.try_into().unwrap()) as usize) }
fn u32at(d: &[u8], p: usize) -> Result<usize> { Ok(u32::from_le_bytes(bytes(d,p,4)?.try_into().unwrap()) as usize) }
fn f32at(d: &[u8], p: usize) -> Result<f32> { Ok(f32::from_le_bytes(bytes(d,p,4)?.try_into().unwrap())) }
fn put16(d: &mut [u8], p: usize, v: usize) -> Result<()> {
    need(v <= u16::MAX as usize, "too many records")?;
    d.get_mut(p..p+2).ok_or("short write")?.copy_from_slice(&(v as u16).to_le_bytes()); Ok(())
}
fn put32(d: &mut [u8], p: usize, v: usize) -> Result<()> {
    need(v <= u32::MAX as usize, "oversized resource")?;
    d.get_mut(p..p+4).ok_or("short write")?.copy_from_slice(&(v as u32).to_le_bytes()); Ok(())
}
fn putfloat(d: &mut [u8], p: usize, v: f32) -> Result<()> {
    d.get_mut(p..p+4).ok_or("short write")?.copy_from_slice(&v.to_le_bytes()); Ok(())
}
fn fixed(d: &mut [u8], p: usize, n: usize, value: &str) -> Result<()> {
    need(value.len() < n, "long name")?;
    let field=d.get_mut(p..p+n).ok_or("short name field")?;
    field.fill(0); field[..value.len()].copy_from_slice(value.as_bytes()); Ok(())
}
fn name(d: &[u8], p: usize, n: usize) -> Result<&str> {
    // Fixed-size native name fields may use every byte without a terminator.
    let s=bytes(d,p,n)?; let end=s.iter().position(|x| *x==0).unwrap_or(s.len());
    std::str::from_utf8(&s[..end]).map_err(|_|"non UTF-8 name")
}
fn align(n: usize, a: usize) -> usize { (n+a-1) & !(a-1) }
fn resize(d: &mut Vec<u8>, len: usize) -> Result<()> {
    need(len<=MAX_SIZE,"resource exceeds 32 MiB limit")?; d.resize(len,0); Ok(())
}
fn hash_name(name: &str, multiplier: u32) -> u32 {
    name.bytes().fold(0u32,|h,b|h.wrapping_mul(multiplier).wrapping_add(b as u32))
}
struct Archive<'a> { entries: BTreeMap<String,Cow<'a,[u8]>>, multiplier: u32 }
fn read_archive(d: &[u8]) -> Result<Archive<'_>> {
    need(d.len()<=MAX_SIZE && bytes(d,0,4)?==b"SARC" && u16at(d,4)?==20
        && u16at(d,6)?==0xfeff && u32at(d,8)?==d.len(),"unsupported SARC header")?;
    let base=u32at(d,12)?;
    need(bytes(d,20,4)?==b"SFAT" && u16at(d,24)?==12,"unsupported SFAT")?;
    let count=u16at(d,26)?; need(count<=4096,"too many SARC members")?;
    let multiplier=u32at(d,28)? as u32;
    let sfnt=32+count*16;
    need(bytes(d,sfnt,4)?==b"SFNT" && u16at(d,sfnt+4)?==8,"unsupported SFNT")?;
    let strings=sfnt+8; need(strings<=base && base<=d.len(),"bad SARC data offset")?;
    let mut entries=BTreeMap::new();
    for i in 0..count {
        let p=32+i*16; let attr=u32at(d,p+4)?;
        need(attr>>24==1,"unnamed SARC member")?;
        let at=strings+(attr&0xff_ffff)*4;
        need(at<base,"bad SARC filename offset")?;
        let n=name(d,at,base-at)?;
        need(hash_name(n,multiplier)==u32at(d,p)? as u32,"bad SARC filename hash")?;
        let start=u32at(d,p+8)?; let end=u32at(d,p+12)?;
        need(start<=end && base+end<=d.len(),"bad SARC member bounds")?;
        need(entries.insert(n.to_owned(),Cow::Borrowed(bytes(d,base+start,end-start)?)).is_none(),"duplicate SARC member")?;
    }
    Ok(Archive {entries,multiplier})
}
fn pack_archive(a: &Archive<'_>) -> Result<Vec<u8>> {
    let mut ordered:Vec<_>=a.entries.iter().collect();
    ordered.sort_by_key(|(n,_)|(hash_name(n,a.multiplier),*n));
    let count=ordered.len(); need(count<=4096,"too many SARC members")?;
    let sfnt=32+count*16;
    let mut out=vec![0u8;sfnt+8]; let mut names=Vec::new();
    for (n,_) in &ordered {
        let at=align(out.len(),4); resize(&mut out,at)?;
        names.push((out.len()-sfnt-8)/4); out.extend_from_slice(n.as_bytes()); out.push(0);
    }
    let base=align(out.len(),4096); resize(&mut out,base)?;
    out[..4].copy_from_slice(b"SARC"); put16(&mut out,4,20)?; put16(&mut out,6,0xfeff)?;
    put32(&mut out,12,base)?; put16(&mut out,16,0x100)?;
    out[20..24].copy_from_slice(b"SFAT"); put16(&mut out,24,12)?;
    put16(&mut out,26,count)?; put32(&mut out,28,a.multiplier as usize)?;
    out[sfnt..sfnt+4].copy_from_slice(b"SFNT"); put16(&mut out,sfnt+4,8)?;
    for (i,(n,d)) in ordered.iter().enumerate() {
        let alignment=if d.starts_with(b"BNTX") || d.starts_with(b"BNSH") {
            let exponent=*d.get(14).ok_or("short GPU resource")?;
            need(exponent<=12,"GPU alignment exceeds supported archive alignment")?;
            1usize<<exponent
        } else {4};
        let start=align(out.len(),alignment); resize(&mut out,start)?;
        need(start+d.len()<=MAX_SIZE,"patched CSS too large")?;
        out.extend_from_slice(d);
        let p=32+i*16; let end=out.len();
        put32(&mut out,p,hash_name(n,a.multiplier) as usize)?;
        put32(&mut out,p+4,0x01000000|names[i])?;
        put32(&mut out,p+8,start-base)?; put32(&mut out,p+12,end-base)?;
    }
    let len=out.len(); put32(&mut out,8,len)?;
    // Validate the packed member table before committing any caller bytes.
    let check=read_archive(&out)?;
    need(check.entries==a.entries,"SARC round trip failed")?;
    Ok(out)
}
fn blocks(d: &[u8], magic: &[u8]) -> Result<Vec<Vec<u8>>> {
    need(bytes(d,0,4)?==magic && u16at(d,4)?==0xfeff && u32at(d,12)?==d.len(),"unsupported layout/animation header")?;
    let count=u16at(d,16)?; need(count<=8192,"too many sections")?;
    let mut p=u16at(d,6)?; need(p>=20,"short section header")?;
    let mut parts=Vec::new();
    for _ in 0..count {
        let len=u32at(d,p+4)?; need(len>=8,"short section")?;
        parts.push(bytes(d,p,len)?.to_vec()); p+=len;
    }
    need(p==d.len(),"trailing section data")?; Ok(parts)
}
fn sized(mut d: Vec<u8>) -> Result<Vec<u8>> { let n=d.len(); put32(&mut d,4,n)?; Ok(d) }
fn rebuild(d: &[u8], parts: &[Vec<u8>]) -> Result<Vec<u8>> {
    let mut out=bytes(d,0,u16at(d,6)?)?.to_vec();
    for part in parts { need(out.len()+part.len()<=MAX_SIZE,"large sections")?; out.extend_from_slice(part); }
    let n=out.len(); put32(&mut out,12,n)?; put16(&mut out,16,parts.len())?; Ok(out)
}
fn section(tag: &[u8;4], payload: &[u8]) -> Result<Vec<u8>> {
    let mut out=tag.to_vec(); out.extend_from_slice(&[0;4]); out.extend_from_slice(payload); sized(out)
}
fn is_pane(d: &[u8]) -> bool {
    matches!(d.get(..4),Some(b"pan1"|b"pic1"|b"txt1"|b"prt1"|b"wnd1"|b"bnd1"))
}
fn content(d: &[u8]) -> Result<(usize,Vec<Vec<u8>>)> {
    let count=u16at(d,14)?; let table=u32at(d,16)?;
    need(count<=8192 && table>=20 && table+count*4<=d.len(),"bad animation content table")?;
    let mut items=Vec::new();
    for i in 0..count {
        let start=u32at(d,table+4*i)?;
        let end=if i+1<count {u32at(d,table+4*(i+1))?} else {d.len()};
        need(start>=table+4*count && start<=end,"bad animation content bounds")?;
        let item=bytes(d,start,end-start)?; need(item.len()>=32,"short animation content")?;
        items.push(item.to_vec());
    }
    Ok((table,items))
}
fn pai_with(d: &[u8], items: &[Vec<u8>]) -> Result<Vec<u8>> {
    let (table,_)=content(d)?; let mut out=d[..table].to_vec();
    put16(&mut out,14,items.len())?;
    let mut cursor=table+4*items.len();
    for item in items {out.extend_from_slice(&(cursor as u32).to_le_bytes()); cursor+=item.len();}
    for item in items {out.extend_from_slice(item);}
    sized(out)
}
fn alpha_item(mut item: Vec<u8>, value: f32) -> Result<Vec<u8>> {
    // Only clone the single native pane-alpha track, never arbitrary materials.
    need(item.get(28)==Some(&1) && item.get(29)==Some(&0),"unsupported echo alpha animation")?;
    let t=u32at(&item,32)?;
    need(bytes(&item,t,4)?==b"FLVC" && item.get(t+4)==Some(&1),"missing echo alpha track")?;
    let q=t+u32at(&item,t+8)?;
    need(item.get(q+1)==Some(&16) && item.get(q+2)==Some(&2),"unsupported echo alpha curve")?;
    let count=u16at(&item,q+4)?; need(count>0 && count<=256,"bad alpha keys")?;
    let key=q+u32at(&item,q+8)?;
    bytes(&item,key,count*12)?;
    for k in 0..count { putfloat(&mut item,key+k*12+4,value)?; putfloat(&mut item,key+k*12+8,0.0)?; }
    fixed(&mut item,0,28,"eia3_pos")?; Ok(item)
}

/// Returns a complete patched resource, or an error requiring byte-identical
/// passthrough. Never selects a stock file over an installed custom layout.
pub fn patch(input: &[u8]) -> Result<Vec<u8>> {
    let mut archive=read_archive(input)?;
    let orig=archive.entries.get(LAYOUT).ok_or("CSS panel missing")?.to_vec();
    let mut bs=blocks(&orig,b"FLYT")?;
    let mut panes=BTreeMap::new(); let mut parents=BTreeMap::new();
    let mut stack:Vec<String>=Vec::new(); let mut last=String::new();
    for (i,d) in bs.iter().enumerate() {
        if is_pane(d) {
            let n=name(d,12,24)?.to_owned();
            need(panes.insert(n.clone(),i).is_none(),"duplicate pane name")?;
            parents.insert(n.clone(),stack.last().cloned()); last=n;
        } else if d.starts_with(b"pas1") {need(!last.is_empty(),"unparented pane")?;stack.push(last.clone());}
        else if d.starts_with(b"pae1") {need(stack.pop().is_some(),"bad pane hierarchy")?;}
    }
    need(stack.is_empty(),"unclosed pane hierarchy")?;
    // A previous EIA revision (or another callback) already added the frame.
    if panes.contains_key("set_rep_eia3_chara") {
        need(panes.contains_key("eia3_pos") && ["eia3_on","eia3_off"].iter().all(|t|
            archive.entries.contains_key(&format!("anim/{}_{}.bflan",PANEL,t))),"incomplete existing EIA frame")?;
        return Ok(input.to_vec());
    }
    let dash=*panes.get("dash_pos").ok_or("custom CSS has no echo container")?;
    need(bs[dash].starts_with(b"pan1"),"custom echo container is not a pane")?;
    need(!panes.contains_key("eia3_pos"),"reserved container name collision")?;
    for (old,new) in MAP {
        let i=*panes.get(old).ok_or("custom CSS has no standard echo frame")?;
        need(bs[i].starts_with(b"pic1") && parents[old].as_deref()==Some("dash_pos"),"custom echo hierarchy unsupported")?;
        need(!panes.contains_key(new),"reserved pane name collision")?;
    }
    let picture=&bs[panes["set_rep_dash_chara"]];
    let w=f32at(picture,76)?; let h=f32at(picture,80)?;
    need(w.is_finite() && h.is_finite() && w>0. && h>0. && w<8192. && h<8192.,"invalid echo dimensions")?;
    // Derive spacing from this CSS's own frame, with the native diagonal stagger.
    let offset=(-w*(32.0/156.0),-h*(124.0/120.0));
    let mut tags=Vec::new(); let mut usd_index=None;
    for (i,d) in bs.iter().enumerate() {
        if !d.starts_with(b"usd1") || !d.windows(8).any(|w|w==b"ui2dsys\0") {continue;}
        need(usd_index.is_none() && u16at(d,8)?==1 && d.get(22)==Some(&3) && u32at(d,28)?==8,"unsupported ui2dsys table")?;
        let count=u32at(d,36)?; need(count>0 && count<=4096,"bad tag count")?;
        for j in 0..count {let at=32+u32at(d,40+j*4)?;tags.push(name(d,at,d.len().checked_sub(at).ok_or("tag offset")?)?.to_owned());}
        usd_index=Some(i);
    }
    let ui=usd_index.ok_or("missing native animation registry")?;
    need(tags.iter().any(|n|n=="dash_on") && !tags.iter().any(|n|n.starts_with("eia3_")),"conflicting animation tags")?;
    let tag_count=tags.len();
    let d=&bs[ui]; let name_at=12+u32at(d,12)?;
    need(name(d,name_at,8)?=="ui2dsys","bad user data name")?;
    let last_at=32+u32at(d,40+4*(tag_count-1))?;
    let last_end=last_at+tags.last().ok_or("missing last tag")?.len()+1;
    let tail=bytes(d,last_end,name_at.checked_sub(last_end).ok_or("bad tag tail")?)?;
    let mut ud=d[..32].to_vec(); ud.extend_from_slice(&d[32..36]);
    tags.extend(["eia3_on".to_owned(),"eia3_off".to_owned()]);
    ud.extend_from_slice(&(tags.len() as u32).to_le_bytes());
    let mut cursor=8+4*tags.len();
    for tag in &tags {ud.extend_from_slice(&(cursor as u32).to_le_bytes());cursor+=tag.len()+1;}
    for tag in &tags {ud.extend_from_slice(tag.as_bytes());ud.push(0);}
    ud.extend_from_slice(tail); let at=align(ud.len(),4);resize(&mut ud,at)?;
    let at=ud.len()-12;put32(&mut ud,12,at)?;ud.extend_from_slice(b"ui2dsys\0");bs[ui]=sized(ud)?;

    let mi=bs.iter().position(|d|d.starts_with(b"mat1")).ok_or("missing materials")?;
    let d=&bs[mi];let count=u16at(d,8)?; need(count>0 && count<4093,"bad material count")?;
    let mut materials=Vec::new();
    for i in 0..count {
        let p=u32at(d,12+4*i)?;let end=if i+1<count {u32at(d,16+4*i)?} else {d.len()};
        need(p>=12+count*4 && p<=end,"bad material table")?;
        materials.push(bytes(d,p,end-p)?.to_vec());
    }
    let mut material_map=BTreeMap::new();let mut new_indices=BTreeMap::new();
    for (old,new) in MAP {
        let index=u16at(&bs[panes[old]],100)?;
        let mut m=materials.get(index).ok_or("bad picture material")?.clone();
        let old_material=name(&m,0,28)?.to_owned();
        // Shared material names would make native animation targets ambiguous.
        need(!material_map.contains_key(&old_material),"shared echo materials unsupported")?;
        need(!materials.iter().any(|d|name(d,0,28).ok()==Some(new)),"material name collision")?;
        material_map.insert(old_material,new);fixed(&mut m,0,28,new)?;
        new_indices.insert(new,materials.len());materials.push(m);
    }
    let mut mat=d[..12].to_vec();put16(&mut mat,8,materials.len())?;let mut cursor=12+4*materials.len();
    for m in &materials {mat.extend_from_slice(&(cursor as u32).to_le_bytes());cursor+=m.len();}
    for m in materials {mat.extend_from_slice(&m);}bs[mi]=sized(mat)?;
    // Extend only groups already targeting one of the original echo panes.
    for d in &mut bs {
        if !d.starts_with(b"grp1") {continue;}
        need(name(d,8,34)?!="eia3_onoff","reserved group name collision")?;
        let count=u16at(d,42)?;need(d.len()==44+24*count,"unsupported group record")?;
        let mut additions=Vec::new();
        for j in 0..count {let n=name(d,44+24*j,24)?;for (old,new) in MAP {if n==old {additions.push(new);}}}
        for n in &additions {let at=d.len();d.extend_from_slice(&[0;24]);fixed(d,at,24,n)?;}
        put16(d,42,count+additions.len())?;let len=d.len();put32(d,4,len)?;
    }
    let mut depth=0i32; let mut end=None;
    for (i,d) in bs.iter().enumerate().skip(dash+1) {
        if d.starts_with(b"pas1") {depth+=1;} else if d.starts_with(b"pae1") {depth-=1;if depth==0 {end=Some(i);break;}}
    }
    let end=end.ok_or("echo container has no child scope")?;
    let mut container=bs[dash].clone();fixed(&mut container,12,24,"eia3_pos")?;
    *container.get_mut(10).ok_or("short container")?=0;
    putfloat(&mut container,44,offset.0)?;putfloat(&mut container,48,offset.1)?;putfloat(&mut container,52,0.)?;
    for p in [56,60,64] {putfloat(&mut container,p,0.)?;}
    for p in [68,72] {putfloat(&mut container,p,1.)?;}
    let mut extra=vec![container,section(b"pas1",&[])?];
    for (old,new) in MAP {
        let mut pic=bs[panes[old]].clone();fixed(&mut pic,12,24,new)?;put16(&mut pic,100,new_indices[new])?;extra.push(pic);
    }
    extra.push(section(b"pae1",&[])?);bs.splice(end..end,extra);
    let mut group=vec![0;60];fixed(&mut group,0,34,"eia3_onoff")?;put16(&mut group,34,1)?;fixed(&mut group,36,24,"eia3_pos")?;
    let gi=bs.iter().rposition(|d|d.starts_with(b"gre1")).ok_or("no group scope")?;
    bs.insert(gi,section(b"grp1",&group)?);
    archive.entries.insert(LAYOUT.to_owned(),Cow::Owned(rebuild(&orig,&bs)?));

    // Keep both of the game's animation registries in sync, without assuming
    // the stock number or order of tags in a custom CSS.
    let info=archive.entries.get("info/layout.info").ok_or("missing layout manifest")?;
    let mut info_out=Vec::new();let mut p=0;let mut matched=false;
    while p<info.len() {
        let end=info[p..].windows(2).position(|w|w==[0,0]).map(|i|p+i).unwrap_or(info.len());
        let group=&info[p..end];
        if group.starts_with(format!("{}\0",PANEL).as_bytes()) {
            need(!matched,"duplicate panel manifest")?;
            let old:Vec<_>=group.split(|b|*b==0).skip(1).collect();
            need(old.len()==tag_count && old.iter().zip(&tags).all(|(a,b)|*a==b.as_bytes()),"animation registries disagree")?;
            matched=true;info_out.extend_from_slice(group);info_out.extend_from_slice(b"\0eia3_on\0eia3_off");
        } else {info_out.extend_from_slice(group);}
        if end<info.len() {info_out.extend_from_slice(&[0,0]);p=end+2;} else {p=end;}
    }
    need(matched,"panel manifest absent")?;
    archive.entries.insert("info/layout.info".to_owned(),Cow::Owned(info_out));
    let animation_names:Vec<String>=archive.entries.keys().filter(|n|n.starts_with(&format!("anim/{}_",PANEL)) && n.ends_with(".bflan")).cloned().collect();
    for n in animation_names {
        let d=&archive.entries[&n];let mut bs=blocks(d,b"FLAN")?;let mut changed=false;
        for block in &mut bs {
            if !block.starts_with(b"pai1") {continue;}
            let (_,mut items)=content(block)?;let mut extra=Vec::new();
            for item in &items {
                let old=name(item,0,28)?;
                let target=item[29];
                let mapped=if target==1 {material_map.get(old).copied()} else if target==0 {MAP.iter().find(|(a,_)|*a==old).map(|(_,b)|*b)} else {None};
                if let Some(new)=mapped {let mut c=item.clone();fixed(&mut c,0,28,new)?;extra.push(c);}
            }
            if !extra.is_empty() {items.extend(extra);*block=pai_with(block,&items)?;changed=true;}
        }
        if changed {let new=rebuild(d,&bs)?;archive.entries.insert(n,Cow::Owned(new));}
    }
    let template=archive.entries.get(&format!("anim/{}_dash_on.bflan",PANEL)).ok_or("missing echo animation")?.to_vec();
    for (j,(tag,value)) in [("eia3_on",255.),("eia3_off",0.)].iter().enumerate() {
        let mut bs=blocks(&template,b"FLAN")?;let mut found=0;
        for d in &mut bs {
            if d.starts_with(b"pat1") {
                need(u16at(d,10)?==1,"unsupported echo animation group")?;
                let mut out=bytes(d,0,32)?.to_vec();put16(&mut out,8,tag_count+j)?;
                put32(&mut out,12,32)?;out.extend_from_slice(tag.as_bytes());out.push(0);
                let at=align(out.len(),4);resize(&mut out,at)?;put32(&mut out,16,at)?;
                out.extend_from_slice(&[0;36]);fixed(&mut out,at,36,"eia3_onoff")?;*d=sized(out)?;found+=1;
            } else if d.starts_with(b"pai1") {
                let (_,items)=content(d)?;
                let item=items.into_iter().find(|i|name(i,0,28).ok()==Some("dash_pos")).ok_or("echo alpha missing")?;
                *d=pai_with(d,&[alpha_item(item,*value)?])?;found+=1;
            }
        }
        need(found==2,"unsupported alpha animation sections")?;
        archive.entries.insert(format!("anim/{}_{}.bflan",PANEL,tag),Cow::Owned(rebuild(&template,&bs)?));
    }
    let unique:BTreeSet<_>=tags.iter().collect();need(unique.len()==tags.len(),"duplicate animation names")?;
    for tag in &tags {need(archive.entries.contains_key(&format!("anim/{}_{}.bflan",PANEL,tag)),"registered animation file missing")?;}
    pack_archive(&archive)
}

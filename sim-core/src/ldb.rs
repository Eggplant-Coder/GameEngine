//! Checked little-endian LDB1 reader for the audited reference tables.
// LDB1 is a frozen parser fixture. The game loads the current versioned pack.
const FIXTURE_RATE: u32 = 60;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
pub const ASHE_SAMPLE: &[u8] = include_bytes!("../../content/ashe.ldb");
pub const ASHE_SOURCE: [u8; 32] = [
    188, 232, 20, 2, 9, 4, 188, 102, 91, 233, 245, 169, 57, 243, 124, 6, 97, 60, 118, 69, 191, 9,
    47, 0, 173, 91, 238, 103, 202, 147, 31, 124,
];
#[derive(Debug, Clone, Copy)]
pub struct SpellRank {
    pub mana: u32,
    pub cooldown: u32,
    pub count: u32,
    pub angle_mdeg: u32,
    pub damage: u32,
    pub bonus_ad_bp: u32,
}
#[derive(Debug, Clone)]
pub struct Spell {
    pub id: u32,
    pub windup: u32,
    pub range: u32,
    pub width: u32,
    pub speed: u32,
    pub spacing_mdeg: u32,
    ranks: Vec<SpellRank>,
}
impl Spell {
    pub fn rank(&self, n: u8) -> Option<&SpellRank> {
        self.ranks.get(n.checked_sub(1)? as usize)
    }
}
#[derive(Debug)]
pub struct Ldb {
    pub heroes: BTreeMap<u32, [u32; 14]>,
    spells: BTreeMap<(u32, u32), Spell>,
}
fn word(buf: &[u8], i: usize) -> Result<u32, &'static str> {
    let offset = i.checked_mul(4).ok_or("offset overflow")?;
    let bytes = buf
        .get(offset..)
        .and_then(|v| v.get(..4))
        .ok_or("short word")?;
    Ok(u32::from_le_bytes(bytes.try_into().unwrap()))
}
fn fields<const N: usize>(row: &[u8]) -> Result<[u32; N], &'static str> {
    let mut result = [0; N];
    for (i, n) in result.iter_mut().enumerate() {
        *n = word(row, i)?;
        if *n > i32::MAX as u32 {
            return Err("negative number");
        }
    }
    if row[N * 4..].iter().any(|v| *v != 0) {
        return Err("reserved fields");
    }
    Ok(result)
}
impl Ldb {
    pub fn spell(&self, hero: u32, slot: u32) -> Option<&Spell> {
        self.spells.get(&(hero, slot))
    }
    pub fn open(bytes: &[u8], source: [u8; 32]) -> Result<Self, &'static str> {
        if !(256..=64 * 1024 * 1024).contains(&bytes.len()) || &bytes[..4] != b"LDB1" {
            return Err("magic/size");
        }
        for (i, n) in [1, 0x01020304, bytes.len() as u32, FIXTURE_RATE, 128, 3, 32]
            .into_iter()
            .enumerate()
        {
            if word(bytes, i + 1)? != n {
                return Err("version/layout");
            }
        }
        if bytes[32..64] != source || bytes[64..96] != Sha256::digest(&bytes[128..])[..] {
            return Err("hashes");
        }
        if bytes[96..128]
            .iter()
            .chain(&bytes[224..256])
            .any(|v| *v != 0)
        {
            return Err("reserved header");
        }
        let mut tables = [&[][..]; 3];
        let mut off = 256usize;
        for (i, stride) in [64usize, 48, 32].into_iter().enumerate() {
            let d = &bytes[128 + i * 32..128 + (i + 1) * 32];
            let [id, begin, n, step, total] = fields::<5>(d)?;
            let len = (n as usize).checked_mul(stride).ok_or("row overflow")?;
            if id != i as u32 + 1
                || begin as usize != off
                || n == 0
                || step as usize != stride
                || len != total as usize
            {
                return Err("directory");
            }
            let end = off.checked_add(len).ok_or("end overflow")?;
            tables[i] = bytes.get(off..end).ok_or("table length")?;
            off = (end + 63) & !63;
            if off > bytes.len() || bytes[end..off].iter().any(|v| *v != 0) {
                return Err("padding");
            }
        }
        if off != bytes.len() {
            return Err("trailing bytes");
        }
        let mut heroes = BTreeMap::new();
        let mut prev = 0;
        for row in tables[0].as_chunks::<64>().0 {
            let h = fields::<14>(row)?;
            if h[0] <= prev || h[1] == 0 || h[7] == 0 || h[13] > 10000 {
                return Err("champion");
            }
            prev = h[0];
            heroes.insert(h[0], h);
        }
        let mut spells = BTreeMap::new();
        let mut spell_ids = BTreeSet::new();
        let mut offset = 0;
        let mut rs = tables[2].as_chunks::<32>().0.iter();
        for row in tables[1].as_chunks::<48>().0 {
            let [
                id,
                owner,
                slot,
                windup,
                range,
                width,
                speed,
                spacing_mdeg,
                first,
                count,
            ] = fields::<10>(row)?;
            if id == 0
                || !spell_ids.insert(id)
                || !heroes.contains_key(&owner)
                || slot > 4
                || first != offset
                || !(1..=18).contains(&count)
            {
                return Err("spell references");
            }
            let mut ranks = Vec::with_capacity(count as usize);
            for _ in 0..count {
                let [mana, cooldown, count, angle_mdeg, damage, bonus_ad_bp] =
                    fields::<6>(rs.next().ok_or("rank range")?)?;
                if count > 1024 || angle_mdeg > 360_000 {
                    return Err("rank data");
                }
                ranks.push(SpellRank {
                    mana,
                    cooldown,
                    count,
                    angle_mdeg,
                    damage,
                    bonus_ad_bp,
                });
            }
            if spells
                .insert(
                    (owner, slot),
                    Spell {
                        id,
                        windup,
                        range,
                        width,
                        speed,
                        spacing_mdeg,
                        ranks,
                    },
                )
                .is_some()
            {
                return Err("duplicate slot");
            }
            offset += count;
        }
        if rs.next().is_some() {
            return Err("unused rows");
        }
        Ok(Self { heroes, spells })
    }
}

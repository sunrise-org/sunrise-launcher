//! A world's seed. Newer versions of the game keep it in `data/minecraft/world_gen_settings.dat`
//! (`data.seed`) and no longer in level.dat; from 1.16 until then it was level.dat's
//! `Data.WorldGenSettings.seed`, and before that `Data.RandomSeed`.
use super::*;

/// Where newer versions of the game keep the seed, in the world's folder.
pub const GEN_SETTINGS: &str = "data/minecraft/world_gen_settings.dat";

/// The seed of the world in `world` (its folder), if its files have one.
pub fn seed(world: &Path) -> Option<i64> {
    let long = |tag: Option<&Tag>| match tag {
        Some(Tag::Long(seed)) => Some(*seed),
        _ => None,
    };
    let saved = || {
        let root = level_dat(&world.join(GEN_SETTINGS))?;
        long(root.get("data").and_then(|d| d.get("seed")))
    };
    let level = || {
        let root = level_dat(&world.join("level.dat"))?;
        let data = root.get("Data")?;
        long(data.get("WorldGenSettings").and_then(|w| w.get("seed")))
            .or_else(|| long(data.get("RandomSeed")))
    };
    saved().or_else(level)
}

#[cfg(test)]
mod tests;

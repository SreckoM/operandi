//! ACS3's sample poses and actions shipped with Operandi (lane 3d; Jason
//! 12-13: bundle them). Auto Character System 3 by Lukasz Pazera, MIT
//! (LICENSES/MIT-AutoCharacterSystem.txt); the files sit unchanged in
//! `assets/acs3`. [`install`] copies them into the Rig Presets folder so
//! the file panel lists them next to the user's own presets.
use std::path::Path;

/// The folder under Rig Presets the samples go in.
pub const FOLDER: &str = "ACS3 Samples";

/// Each sample: its path under [`FOLDER`] and its bytes.
pub const FILES: &[(&str, &[u8])] = &[
    (
        "Actions/Car/SampleRide.lxp",
        include_bytes!("../../../../assets/acs3/Actions/Car/SampleRide.lxp"),
    ),
    (
        "Poses/Biped/Idle.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Biped/Idle.lxp"),
    ),
    (
        "Poses/Biped/Retargeting_Default.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Biped/Retargeting_Default.lxp"),
    ),
    (
        "Poses/Bolo/Advanced/Default.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Bolo/Advanced/Default.lxp"),
    ),
    (
        "Poses/Bolo/Advanced/Let Them Come.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Bolo/Advanced/Let Them Come.lxp"),
    ),
    (
        "Poses/Bolo/Advanced/Ready to Fight.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Bolo/Advanced/Ready to Fight.lxp"),
    ),
    (
        "Poses/Bolo/Advanced/Stretch_Demo.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Bolo/Advanced/Stretch_Demo.lxp"),
    ),
    (
        "Poses/Bolo/Default.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Bolo/Default.lxp"),
    ),
    (
        "Poses/Bolo/Hands/Curly.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Bolo/Hands/Curly.lxp"),
    ),
    (
        "Poses/Bolo/Hands/Fist.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Bolo/Hands/Fist.lxp"),
    ),
    (
        "Poses/Bolo/Hands/Pointing.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Bolo/Hands/Pointing.lxp"),
    ),
    (
        "Poses/Bolo/Hands/Relaxed.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Bolo/Hands/Relaxed.lxp"),
    ),
    (
        "Poses/Bolo/Hands/Straight.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Bolo/Hands/Straight.lxp"),
    ),
    (
        "Poses/Bolo/Hands/Stretched.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Bolo/Hands/Stretched.lxp"),
    ),
    (
        "Poses/Bolo/Stance.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Bolo/Stance.lxp"),
    ),
    (
        "Poses/Bolo/Stand.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Bolo/Stand.lxp"),
    ),
    (
        "Poses/Bolo/Stand_And_Point.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Bolo/Stand_And_Point.lxp"),
    ),
    (
        "Poses/Bolo/Walk_0.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Bolo/Walk_0.lxp"),
    ),
    (
        "Poses/Bolo/Walk_12.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Bolo/Walk_12.lxp"),
    ),
    (
        "Poses/Bolo/Walk_5.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Bolo/Walk_5.lxp"),
    ),
    (
        "Poses/Dog/Default.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Dog/Default.lxp"),
    ),
    (
        "Poses/Dog/Happy_Listen.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Dog/Happy_Listen.lxp"),
    ),
    (
        "Poses/Dog/Look_At.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Dog/Look_At.lxp"),
    ),
    (
        "Poses/Dog/Scared.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Dog/Scared.lxp"),
    ),
    (
        "Poses/Dog/Sniff.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Dog/Sniff.lxp"),
    ),
    (
        "Poses/Dog/Sniff_Forward.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Dog/Sniff_Forward.lxp"),
    ),
    (
        "Poses/Rex/Default.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Rex/Default.lxp"),
    ),
    (
        "Poses/Rex/Look_At.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Rex/Look_At.lxp"),
    ),
    (
        "Poses/Rex/Walk.lxp",
        include_bytes!("../../../../assets/acs3/Poses/Rex/Walk.lxp"),
    ),
];

/// Writes the samples the Rig Presets folder `root` lacks (a file the
/// user changed or deleted is left alone once its folder exists). Returns
/// how many it wrote.
pub fn install(root: &Path) -> std::io::Result<usize> {
    let base = root.join(FOLDER);
    if base.exists() {
        return Ok(0);
    }
    let mut wrote = 0;
    for (rel, bytes) in FILES {
        let path = base.join(rel);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, bytes)?;
        wrote += 1;
    }
    Ok(wrote)
}

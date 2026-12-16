//! UIC-160, UIC-162, UIC-225. The file side effect is a new revision.
//! Editor::lwo_link separately records the link or receive as one step.
use super::*;
use crate::interchange::lw_link::command::{ACTIONS, CHANNELS};

pub(super) const ENTRY:Entry=script("operandi.lwoLink",Files,"Link selected meshes to an LWO3 file or transfer selected channels. Use sceneCopy to save selected transforms to a new LWSC 8 sibling, rigCopy for bone and morph edits or sampledRig to import a shot and recorded skeleton. Use sourceMaterialX to export an archived material or bake to write the selected mesh's current material channel to a new PNG. Pair a local observation, check its checkpoint, then apply or resolve selected channels. View channel revisions and assign or share ownership on a selected link. For one original shot item, use shotCheck with shot before shotApply or shotResolve with send and receive. Choose transforms, rig or animation. Assign shot ownership separately with channels.")
.operandi().args(&[
    opt("action",ArgType::Choice(ACTIONS),N,Some("status")),
    opt("file",ArgType::Path,N,None),
    opt("shot",ArgType::Path,N,None),
    opt("channels",ArgType::Text,N,Some("geometry")),
    opt("replace",BOOL,N,Some("false")),
    opt("material",TEXT,N,None),
    opt("uvMap",TEXT,N,None),
    opt("channel",ArgType::Choice(CHANNELS),N,None),
    opt("width",INT,N,None),
    opt("height",INT,N,None),
    opt("padding",INT,N,Some("0")),
    opt("imageRoot",ArgType::Path,N,None),
    opt("background",BOOL,N,Some("false")),
    opt("udim",INT,N,Some("0")),
    opt("send",ArgType::Text,N,None),
    opt("receive",ArgType::Text,N,None),
]).example("operandi.lwoLink action:status").side_effect();

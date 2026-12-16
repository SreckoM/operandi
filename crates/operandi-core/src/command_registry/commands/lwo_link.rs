//! UIC-160, UIC-162, UIC-225. The file side effect is a new revision.
//! Editor::lwo_link separately records the link or receive as one step.
use super::*;

pub(super) const ENTRY:Entry=script("operandi.lwoLink",Files,"Link selected meshes to an LWO3 file or transfer selected channels. Sends publish new copies. Use status to check both sides.")
.operandi().args(&[
    opt("action",ArgType::Choice(&["status","create","import","reconnect","checkpoint","send","receive","detach"]),N,Some("status")),
    opt("file",ArgType::Path,N,None),
    opt("shot",ArgType::Path,N,None),
    opt("channels",ArgType::Text,N,Some("geometry")),
    opt("replace",BOOL,N,Some("false")),
]).example("operandi.lwoLink action:status").side_effect();

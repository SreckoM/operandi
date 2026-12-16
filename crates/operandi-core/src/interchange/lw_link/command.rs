//! UIC-160, UIC-162, UIC-225. Kit and typed arguments share one binding.
//! A material action only produces a file. It cannot update a link.
use crate::command_args;
use crate::interchange::lw_material::{self, Bake, Channel, Stage};
use crate::{Editor, Result, Scene};
use std::path::Path;

pub(crate) const ACTIONS: &[&str] = &[
    "status",
    "create",
    "import",
    "reconnect",
    "checkpoint",
    "send",
    "receive",
    "detach",
    "sceneCopy",
    "rigCopy",
    "sampledRig",
    "sourceMaterialX",
    "bake",
    "pair",
    "check",
    "apply",
    "resolve",
    "rollback",
    "stop",
    "owners",
    "ownOperandi",
    "ownLayout",
    "shareOwnership",
    "shotCheck",
    "shotApply",
    "shotResolve",
    "shotOwnOperandi",
    "shotOwnLayout",
    "shotShare",
];
pub(crate) const CHANNELS: &[&str] =
    &["baseColor", "roughness", "metallic", "opacity", "normalMap"];
const FIELDS: &[&str] = &[
    "action",
    "file",
    "shot",
    "channels",
    "replace",
    "material",
    "uvMap",
    "channel",
    "width",
    "height",
    "padding",
    "imageRoot",
    "background",
    "udim",
    "send",
    "receive",
];

/// Immutable, self-contained work for the host's cancellable progress
/// window. The live editor and its selection never cross threads.
pub struct PendingBake {
    scene: Scene,
    values: Vec<Option<String>>,
}

impl PendingBake {
    pub fn run(self, progress: &mut dyn FnMut(Stage) -> bool) -> Result<String> {
        Invocation {
            action: "bake",
            values: self.values.iter().map(Option::as_deref).collect(),
        }
        .material(&self.scene, progress)
    }
}

pub struct Invocation<'a> {
    action: &'static str,
    values: Vec<Option<&'a str>>,
}

pub enum ShotAction<'a> {
    Check,
    Transfer {
        send: &'a str,
        receive: &'a str,
        resolve: bool,
    },
    Assign {
        channels: &'a str,
        owner: Option<super::sync::Side>,
    },
}

impl<'a> Invocation<'a> {
    pub fn bind(args: &'a [String]) -> Result<Self> {
        let values = command_args::bind("operandi.lwoLink", args, FIELDS)?;
        let action =
            ACTIONS[command_args::choice("action", values[0].unwrap_or("status"), ACTIONS)?];
        if action != "bake" && values[12].is_some() {
            return Err("Only a material bake can run in the background".into());
        }
        let invocation = Self { values, action };
        if invocation.manages_owners() {
            invocation.owner_channels()?;
        }
        if !invocation.is_observation()
            && !invocation.is_shot()
            && invocation.values[14..].iter().any(Option::is_some)
        {
            return Err(
                "Send and Receive fields require a paired observation or shot review".into(),
            );
        }
        Ok(invocation)
    }

    pub fn action(&self) -> &'static str {
        self.action
    }

    pub fn is_shot(&self) -> bool {
        self.action.starts_with("shot")
    }

    pub fn shot(&self) -> Result<(&Path, ShotAction<'_>)> {
        use super::sync::Side;
        let a = &self.values;
        if a[1].is_some() || a[4..14].iter().any(Option::is_some) {
            return Err("Review accepts a saved shot and channel choices only".into());
        }
        let (channels, send, receive) = (
            a[3].unwrap_or_default(),
            a[14].unwrap_or_default(),
            a[15].unwrap_or_default(),
        );
        let action = match self.action {
            // Host panels submit every field even on Check. The host clears
            // previous choices before displaying a new comparison.
            "shotCheck" => ShotAction::Check,
            "shotApply" | "shotResolve" if channels.trim().is_empty() => ShotAction::Transfer {
                send,
                receive,
                resolve: self.action == "shotResolve",
            },
            "shotOwnOperandi" | "shotOwnLayout" | "shotShare"
                if send.trim().is_empty() && receive.trim().is_empty() =>
            {
                ShotAction::Assign {
                    channels,
                    owner: match self.action {
                        "shotOwnOperandi" => Some(Side::Operandi),
                        "shotOwnLayout" => Some(Side::Layout),
                        _ => None,
                    },
                }
            }
            _ => return Err("Choose either a shot transfer or an ownership change".into()),
        };
        Ok((Path::new(self.required(2)?), action))
    }

    pub fn manages_owners(&self) -> bool {
        matches!(
            self.action,
            "owners" | "ownOperandi" | "ownLayout" | "shareOwnership"
        )
    }

    pub fn owner_channels(&self) -> Result<&str> {
        if !self.manages_owners()
            || self
                .values
                .iter()
                .enumerate()
                .any(|(i, value)| !matches!(i, 0 | 3) && value.is_some())
        {
            return Err("Use only the selected link and its channel names to manage owners".into());
        }
        Ok(self.values[3].unwrap_or_default())
    }

    pub fn is_observation(&self) -> bool {
        matches!(
            self.action,
            "pair" | "check" | "apply" | "resolve" | "rollback" | "stop"
        )
    }

    /// Only the host owns the paired session for the active document.
    pub fn observation(&self) -> Result<(&Path, &str, &str)> {
        let a = &self.values;
        if !self.is_observation()
            || command_args::boolean("replace", a[4].unwrap_or("false"))?
            || a[2].is_some()
            || a[3].is_some()
            || a[5..14].iter().any(Option::is_some)
        {
            return Err("Use the paired observation and its Send and Receive fields".into());
        }
        Ok((
            Path::new(a[1].unwrap_or_default()),
            a[14].unwrap_or_default(),
            a[15].unwrap_or_default(),
        ))
    }

    fn required(&self, i: usize) -> Result<&str> {
        self.values[i]
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("{} is required", FIELDS[i]))
    }

    /// Only an explicit background request queues work. Scripts can
    /// continue to rely on the output being ready when execute returns.
    pub fn background(&self, editor: &Editor) -> Result<Option<PendingBake>> {
        if !command_args::boolean("background", self.values[12].unwrap_or("false"))? {
            return Ok(None);
        }
        self.ready(editor)?;
        Ok(Some(PendingBake {
            scene: editor.scene.clone(),
            values: self.values.iter().map(|v| v.map(str::to_owned)).collect(),
        }))
    }

    fn ready(&self, editor: &Editor) -> Result<()> {
        if !editor.backup_ready() || editor.session.has_active_task() {
            return Err("Finish the active tool or selection before exporting a material".into());
        }
        let a = &self.values;
        if command_args::boolean("replace", a[4].unwrap_or("false"))?
            || a[2].is_some()
            || a[3].is_some()
        {
            return Err(
                "Material exports cannot update a shot, transfer channels or replace files".into(),
            );
        }
        Ok(())
    }

    pub fn execute(
        &self,
        editor: &mut Editor,
        progress: &mut dyn FnMut(Stage) -> bool,
    ) -> Result<String> {
        let a = &self.values;
        if self.is_shot() {
            return Err("Review the selected original in the active document".into());
        }
        if self.manages_owners() {
            return Err("Use channel owners in the active document".into());
        }
        if self.is_observation() {
            return Err("Use the paired observation in the active document".into());
        }
        if !matches!(self.action, "sourceMaterialX" | "bake") {
            if a[5..].iter().any(Option::is_some) {
                return Err("Material arguments need action:bake or action:sourceMaterialX".into());
            }
            return editor.lwo_link(
                self.action,
                Path::new(a[1].unwrap_or_default()),
                a[2].filter(|p| !p.is_empty()).map(Path::new),
                a[3].unwrap_or("geometry"),
                command_args::boolean("replace", a[4].unwrap_or("false"))?,
            );
        }
        self.ready(editor)?;
        self.material(&editor.scene, progress)
    }

    fn material(&self, scene: &Scene, progress: &mut dyn FnMut(Stage) -> bool) -> Result<String> {
        let a = &self.values;
        let output = Path::new(self.required(1)?);
        let material = self.required(5)?;
        let (mut status, notes) = if self.action == "sourceMaterialX" {
            if a[6..].iter().any(Option::is_some) {
                return Err("Source MaterialX takes only material and file".into());
            }
            let notes = lw_material::write_source(scene, material, output)?;
            (
                format!("Converted archived {material} to {}", output.display()),
                notes,
            )
        } else {
            let selected = scene.selected_items();
            let [item] = selected.as_slice() else {
                return Err("Select one mesh to bake".into());
            };
            let channel = [
                Channel::BaseColor,
                Channel::Roughness,
                Channel::Metallic,
                Channel::Opacity,
                Channel::NormalMap,
            ][command_args::choice("channel", self.required(7)?, CHANNELS)?];
            let number = |i: usize| {
                self.required(i)?
                    .parse::<u32>()
                    .map_err(|_| format!("{} needs a non-negative whole number", FIELDS[i]))
            };
            let job = Bake {
                item: *item,
                material,
                uv_map: self.required(6)?,
                channel,
                size: [number(8)?, number(9)?],
                padding: if a[10].is_some() { number(10)? } else { 0 },
                image_root: a[11].filter(|s| !s.is_empty()).map(Path::new),
                output,
            };
            // Zero retains strict single-tile validation for earlier scripts.
            let udim = if a[13].is_some() { number(13)? } else { 0 };
            let report = if udim == 0 {
                lw_material::bake(scene, &job, progress)?
            } else {
                lw_material::bake_tile(scene, &job, udim, progress)?
            };
            let tile = if udim == 0 {
                String::new()
            } else {
                format!(" on tile {udim}")
            };
            (
                format!(
                    "Baked {material} {channel:?}{tile} from the current material to {} ({} covered, {} clipped, {} pictures)",
                    output.display(),
                    report.covered,
                    report.clipped,
                    report.images
                ),
                report.notes,
            )
        };
        for note in notes {
            status.push('\n');
            status.push_str(&note);
        }
        Ok(status)
    }
}

#[test]
fn object_ownership_rejects_both_direction_fields_before_routing() {
    for extra in ["send:geometry", "receive:uv"] {
        let args = ["action:ownLayout", "channels:geometry", extra].map(str::to_string);
        let error = Invocation::bind(&args).err().unwrap();
        assert!(error.contains("only the selected link"), "{error}");
    }
}

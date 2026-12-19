//! GPU instancing for Instancer copies (issue #790).
//!
//! An Instancer's shaded copies of one prototype mesh are drawn from one
//! build of the prototype's geometry, in the prototype's own space, with
//! one draw call per pass: the copies' placements go to the card as a
//! per-instance vertex list (`Instances`), and the `_inst` entry points
//! (made from the plain ones by [`with_instanced_entries`]) put each
//! corner through its copy's matrix before the item placement.
//!
//! Before, every copy was an item of its own: built, uploaded and looked
//! after one by one (20,000 copies of a 144-quad dome took 4.5 s to show
//! and 50 ms a frame to orbit). See viewport/instance_batches.rs for which
//! copies are drawn this way.
use egui_wgpu::wgpu;
use std::sync::Arc;

/// Bytes a copy takes in the instance list: its matrix (four columns)
/// and its normal matrix (three columns, the inverse transpose).
pub const INSTANCE_STRIDE: u64 = 7 * 16;

/// The instance list's attributes. Locations 8 to 14 are free in every
/// world-shader vertex layout (fill 0-7, edges 0-6, slim 0-2).
pub const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![
    8 => Float32x4, 9 => Float32x4, 10 => Float32x4, 11 => Float32x4,
    12 => Float32x4, 13 => Float32x4, 14 => Float32x4
];

/// The instance list's layout: stepped once per copy.
pub const INSTANCE_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: INSTANCE_STRIDE,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &INSTANCE_ATTRIBUTES,
};

/// The shader's copy matrix and its normal matrix: the identity unless an
/// `_inst` entry point set them from the instance list.
pub const INSTANCE_WGSL: &str = r#"
const INST_ONE = mat4x4<f32>(vec4<f32>(1.0, 0.0, 0.0, 0.0), vec4<f32>(0.0, 1.0, 0.0, 0.0), vec4<f32>(0.0, 0.0, 1.0, 0.0), vec4<f32>(0.0, 0.0, 0.0, 1.0));
var<private> inst_m: mat4x4<f32> = INST_ONE;
var<private> inst_n: mat4x4<f32> = INST_ONE;
var<private> is_copy: bool = false;
fn take_instance(m0: vec4<f32>, m1: vec4<f32>, m2: vec4<f32>, m3: vec4<f32>, n0: vec4<f32>, n1: vec4<f32>, n2: vec4<f32>) {
  is_copy = true;
  inst_m = mat4x4<f32>(m0, m1, m2, m3);
  inst_n = mat4x4<f32>(n0, n1, n2, vec4<f32>(0.0, 0.0, 0.0, 1.0));
}
"#;

/// The parameters an `_inst` entry point takes after the plain ones.
const INSTANCE_PARAMS: &str = "@location(8) inst_m0: vec4<f32>, @location(9) inst_m1: vec4<f32>, \
     @location(10) inst_m2: vec4<f32>, @location(11) inst_m3: vec4<f32>, \
     @location(12) inst_n0: vec4<f32>, @location(13) inst_n1: vec4<f32>, \
     @location(14) inst_n2: vec4<f32>";
const INSTANCE_TAKE: &str =
    "take_instance(inst_m0, inst_m1, inst_m2, inst_m3, inst_n0, inst_n1, inst_n2);";

/// `source` with, for each vertex entry point in `entries`, a copy named
/// `<entry>_inst` that first reads its copy's matrices from the instance
/// list. An entry missing from `source` is left out.
pub fn with_instanced_entries(source: &str, entries: &[&str]) -> String {
    let mut out = source.to_string();
    for entry in entries {
        if let Some(copy) = instanced_entry(source, entry) {
            out.push('\n');
            out.push_str(&copy);
        }
    }
    out
}

/// The `_inst` copy of vertex entry point `entry` in `source`.
fn instanced_entry(source: &str, entry: &str) -> Option<String> {
    let head = format!("@vertex fn {entry}(");
    let start = source.find(&head)?;
    let params_open = start + head.len() - 1;
    let params_close = matching(source, params_open, '(', ')')?;
    let body_open = params_close + source[params_close..].find('{')?;
    let body_close = matching(source, body_open, '{', '}')?;
    let params = source[params_open + 1..params_close].trim();
    // Plain fills use the instance index as a material override. Copies
    // read that override from the batch placement instead.
    let (params, material_slot) = params
        .strip_prefix("@builtin(instance_index) diffuse: u32, ")
        .map_or((params, ""), |params| {
            (params, "\n  let diffuse = place.diffuse_slot;")
        });
    let ret = &source[params_close + 1..body_open];
    let body = &source[body_open + 1..=body_close];
    let params = if params.is_empty() {
        INSTANCE_PARAMS.to_string()
    } else {
        format!("{params}, {INSTANCE_PARAMS}")
    };
    Some(format!(
        "@vertex fn {entry}_inst({params}){ret}{{\n  {INSTANCE_TAKE}{material_slot}{body}"
    ))
}

/// The index of the bracket closing the one at `open`.
fn matching(source: &str, open: usize, up: char, down: char) -> Option<usize> {
    let mut depth = 0usize;
    for (i, c) in source[open..].char_indices() {
        if c == up {
            depth += 1;
        } else if c == down {
            depth -= 1;
            if depth == 0 {
                return Some(open + i);
            }
        }
    }
    None
}

/// One copy's record in the instance list (`INSTANCE_STRIDE` bytes).
pub fn instance_record(m: glam::Mat4, out: &mut Vec<u8>) {
    let n = glam::Mat3::from_mat4(m).inverse().transpose();
    let n = if n.is_finite() {
        n
    } else {
        glam::Mat3::from_mat4(m)
    };
    for v in m.to_cols_array() {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for col in [n.x_axis, n.y_axis, n.z_axis] {
        for v in [col.x, col.y, col.z, 0.] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
}

/// An Instancer batch's copies for the card: its id (the batch item's),
/// a key that changes with the matrices, the matrices, and the copies'
/// world bounds.
#[derive(Clone)]
pub struct InstanceList {
    pub id: u64,
    pub key: u64,
    pub matrices: Arc<Vec<glam::Mat4>>,
    pub bounds: Option<([f32; 3], [f32; 3])>,
}

/// A batch's instance list on the card.
pub struct Instances {
    pub key: u64,
    pub buffers: Vec<InstanceBuffer>,
    pub bounds: Option<([f32; 3], [f32; 3])>,
}

pub struct InstanceBuffer {
    pub buffer: wgpu::Buffer,
    pub count: u32,
}

fn records_per_buffer(max_bytes: u64) -> usize {
    (max_bytes / INSTANCE_STRIDE) as usize
}

impl Instances {
    /// `list` on the card: `old` again when it holds the same key.
    pub fn sync(device: &wgpu::Device, list: &InstanceList, old: Option<Self>) -> (Self, u64) {
        if let Some(old) = old
            && old.key == list.key
        {
            return (old, 0);
        }
        use wgpu::util::DeviceExt;
        let maximum = records_per_buffer(device.limits().max_buffer_size);
        let buffers = list
            .matrices
            .chunks(maximum)
            .map(|matrices| {
                let mut bytes = Vec::with_capacity(matrices.len() * INSTANCE_STRIDE as usize);
                for &matrix in matrices {
                    instance_record(matrix, &mut bytes);
                }
                let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Operandi Instancer copies"),
                    contents: &bytes,
                    usage: wgpu::BufferUsages::VERTEX,
                });
                InstanceBuffer {
                    buffer,
                    count: matrices.len() as u32,
                }
            })
            .collect();
        (
            Self {
                key: list.key,
                buffers,
                bounds: list.bounds,
            },
            list.matrices.len() as u64 * INSTANCE_STRIDE,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_buffers_fit_the_device_limit() {
        let max = 256 * 1024 * 1024;
        let per_buffer = records_per_buffer(max);
        assert!(per_buffer as u64 * INSTANCE_STRIDE <= max);
        assert!((per_buffer as u64 + 1) * INSTANCE_STRIDE > max);
        assert!(operandi_core::replicator::MAX_COPIES > per_buffer);
    }

    #[test]
    fn instanced_entries_take_the_instance_first() {
        let source = "@vertex fn vs_a(@location(0) p: vec3<f32>) -> Out { var o: Out; if (true) { o.x = 1.0; } return o; }\n@vertex fn vs_b() -> Out { return f(); }";
        let out = with_instanced_entries(source, &["vs_a", "vs_b", "vs_missing"]);
        assert!(out.starts_with(source));
        assert!(
            out.contains("@vertex fn vs_a_inst(@location(0) p: vec3<f32>, @location(8) inst_m0")
        );
        assert!(out.contains("-> Out {\n  take_instance("));
        assert!(out.contains("{ o.x = 1.0; } return o; }"), "{out}");
        assert!(out.contains("@vertex fn vs_b_inst(@location(8) inst_m0"));
        assert!(!out.contains("vs_missing_inst"));
    }

    #[test]
    fn a_record_holds_the_matrix_and_its_normal_matrix() {
        let m = glam::Mat4::from_scale_rotation_translation(
            glam::Vec3::new(2., 1., 1.),
            glam::Quat::from_rotation_y(0.5),
            glam::Vec3::new(1., 2., 3.),
        );
        let mut bytes = Vec::new();
        instance_record(m, &mut bytes);
        assert_eq!(bytes.len() as u64, INSTANCE_STRIDE);
        let f = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!(f(12), 1.);
        let n = glam::Mat3::from_mat4(m).inverse().transpose();
        assert!((f(16) - n.x_axis.x).abs() < 1e-6);
        assert_eq!(f(19), 0.);
    }
}

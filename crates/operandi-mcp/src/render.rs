//! `render` in the headless sidecar: a final render of the session's scene
//! to a PNG file, without a window (agents checking their own work).
//!
//! It follows the app's final render (render_ui.rs `prepare_render`): the
//! evaluated scene's meshes, the scene's lights and world, the Render
//! item's settings and Render Outputs, and the first Final Color output's
//! processing plus Bloom and Glare on the saved picture. The renderer is
//! the scene's, or the call's `renderer`: Cycles (needs a build with
//! Cycles) or a kit renderer such as Storm from the bundled Hydra kit,
//! whose helper renders without a window too and needs no Cycles. It
//! differs from the app in that it blocks until the picture is done,
//! writes only that picture (PNG, 8-bit sRGB), reads only the bundled
//! kits, and without a render camera frames every mesh from Operandi's
//! default perspective angle instead of using a viewport.
use crate::bridge::Bridge;
use operandi_core::Result;
use operandi_core::scene::Scene;
use operandi_cycles::View;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// The arguments `render` takes, shared with the app's tool definition.
const KEYS: [&str; 10] = [
    "path",
    "renderer",
    "width",
    "height",
    "samples",
    "camera",
    "wait",
    "timeout",
    "include_image",
    "max_size",
];

/// Picture size without a camera or a given size.
const DEFAULT_SIZE: [u32; 2] = [960, 540];

/// Longest side of the returned picture unless `max_size` says otherwise
/// (the app's DEFAULT_IMAGE_SIZE).
const DEFAULT_IMAGE_SIZE: u32 = 1024;

/// What a headless `render` call asked for.
#[derive(Debug, PartialEq)]
pub struct Request {
    pub path: PathBuf,
    pub size: Option<[u32; 2]>,
    pub samples: Option<u32>,
    pub camera: Option<u64>,
    /// Renderer id (`cycles`, `hydra.storm`), else the scene's.
    pub renderer: Option<String>,
    /// Longest side of the picture to return, or `None` for no picture.
    pub image: Option<u32>,
}

/// Reads and checks `render`'s arguments, with the same rules and messages
/// as the app's `render`.
pub fn request(args: &Map<String, Value>) -> Result<Request> {
    crate::commands::check_keys("render", args, &KEYS)?;
    let whole = |key: &str, max: u64| -> Result<Option<u32>> {
        match args.get(key).filter(|v| !v.is_null()) {
            None => Ok(None),
            Some(v) => v
                .as_u64()
                .filter(|n| (1..=max).contains(n))
                .map(|n| Some(n as u32))
                .ok_or_else(|| format!("{key} is a whole number from 1 to {max}")),
        }
    };
    let size = match (whole("width", 16384)?, whole("height", 16384)?) {
        (Some(w), Some(h)) => Some([w, h]),
        (None, None) => None,
        _ => return Err("Give both width and height, or neither".into()),
    };
    let path = match args.get("path").filter(|v| !v.is_null()) {
        Some(v) => PathBuf::from(v.as_str().ok_or("path is a file path")?),
        None => default_path(),
    };
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        return Err("The headless render writes .png files (the app also writes .jpg)".into());
    }
    let camera = match args.get("camera").filter(|v| !v.is_null()) {
        Some(v) => Some(v.as_u64().ok_or("camera is an item id")?),
        None => None,
    };
    let renderer = match args.get("renderer").filter(|v| !v.is_null()) {
        Some(v) => Some(v.as_str().ok_or("renderer is a renderer id")?.to_owned()),
        None => None,
    };
    // The headless render always runs to the end before answering.
    if args.get("wait").and_then(Value::as_bool) == Some(false) {
        return Err("The headless render always waits for the picture; leave out wait".into());
    }
    if let Some(v) = args.get("timeout").filter(|v| !v.is_null()) {
        v.as_f64()
            .filter(|t| (0.0..=3600.0).contains(t))
            .ok_or("timeout is 0 to 3600 seconds")?;
    }
    let include = match args.get("include_image") {
        None | Some(Value::Null) => true,
        Some(v) => v.as_bool().ok_or("include_image is true or false")?,
    };
    let max_size = match args.get("max_size") {
        None | Some(Value::Null) => DEFAULT_IMAGE_SIZE,
        Some(v) => v
            .as_u64()
            .filter(|n| (16..=8192).contains(n))
            .ok_or("max_size is 16 to 8192 pixels")? as u32,
    };
    Ok(Request {
        path,
        size,
        samples: whole("samples", 1 << 20)?,
        camera,
        renderer,
        image: include.then_some(max_size),
    })
}

/// A new file in the system's temporary folder: `operandi-render-<process>-<n>.png`.
fn default_path() -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("operandi-render-{}-{n}.png", std::process::id()))
}

/// The camera to render through: the given one (it must be a camera) or the
/// scene's render camera.
fn camera_of(scene: &Scene, camera: Option<u64>) -> Result<Option<u64>> {
    match camera {
        Some(id) if scene.items.iter().any(|i| i.id == id && i.camera.is_some()) => Ok(Some(id)),
        Some(id) => Err(format!("ItemData {id} is not a camera")),
        None => Ok(scene.render_camera()),
    }
}

/// Without a camera: Operandi's default perspective angle (camera.rs),
/// aimed at the middle of `meshes` and backed off until they fit.
pub fn framing_view(meshes: &[operandi_cycles::RenderMesh]) -> View {
    use glam::DVec3;
    let (mut lo, mut hi) = (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN));
    for p in meshes.iter().flat_map(|m| m.world_positions()) {
        let p = DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
        lo = lo.min(p);
        hi = hi.max(p);
    }
    let (target, radius) = if lo.x <= hi.x {
        ((lo + hi) * 0.5, ((hi - lo).length() * 0.5).max(1e-3))
    } else {
        (DVec3::ZERO, 1.0)
    };
    let (yaw, pitch): (f64, f64) = (0.65, 0.48);
    let toward = DVec3::new(
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        yaw.cos() * pitch.cos(),
    );
    let forward = -toward;
    let right = forward.cross(DVec3::Y).normalize();
    let up = right.cross(forward);
    let half_height_tan: f64 = 1.0 / 1.8;
    let distance = radius / half_height_tan.atan().sin() * 1.1;
    View::perspective(
        target + toward * distance,
        right,
        up,
        forward,
        half_height_tan,
    )
}

/// Picture size and view for `request` on `scene`.
fn frame(
    scene: &Scene,
    meshes: &[operandi_cycles::RenderMesh],
    request: &Request,
) -> Result<(u32, u32, View, Option<u64>)> {
    let Some(id) = camera_of(scene, request.camera)? else {
        let [w, h] = request.size.unwrap_or(DEFAULT_SIZE);
        return Ok((w, h, framing_view(meshes), None));
    };
    let [w, h] = request
        .size
        .unwrap_or_else(|| operandi_cycles::snapshot::render_size(scene, id));
    let view = operandi_cycles::camera_view(scene, id, f64::from(w) / f64::from(h.max(1)))
        .ok_or("The camera can't render (check its settings)")?;
    Ok((w, h, view, Some(id)))
}

/// The bundled kits' renderers (Storm), read once per process: the
/// `OPERANDI_BUNDLED_KITS` folder or the kits beside the program, as the
/// app finds them. The user's own Kits folder belongs to the app.
fn load_kit_renderers() -> &'static [String] {
    static PROBLEMS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    PROBLEMS.get_or_init(|| {
        use operandi_core::kit_folder::{KitState, discover};
        let bundled = std::env::var_os("OPERANDI_BUNDLED_KITS")
            .map(PathBuf::from)
            .or_else(bundled_kits_beside_the_program);
        let Some(bundled) = bundled else {
            return vec!["no bundled kits found (set OPERANDI_BUNDLED_KITS)".into()];
        };
        let mut found = discover(&bundled);
        for kit in &mut found {
            kit.bundled = true;
        }
        operandi_cycles::kit_renderer::install();
        let cache = std::env::temp_dir().join("operandi-mcp Kit Caches");
        let report = operandi_core::kit_render::load(&found, &KitState::default(), &cache);
        operandi_core::kit_render::set_kit_renderers(report.renderers);
        report.problems
    })
}

/// `kits` beside the program, `../Resources/kits` (macOS app) or
/// `../lib/operandi/kits` (Linux AppImage), as the app looks for them.
fn bundled_kits_beside_the_program() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let parent = dir.parent()?;
    [
        dir.join("kits"),
        parent.join("Resources").join("kits"),
        parent.join("lib").join("operandi").join("kits"),
    ]
    .into_iter()
    .find(|candidate| candidate.is_dir())
}

/// Said when nothing lights the scene: a headless scene_new has no light
/// or environment, and a render of it is black (renders use only the
/// scene's own lights, render fix F3).
pub const UNLIT_NOTE: &str = "The scene has no lights and no environment, so the picture is black (unless something glows); add a light (command_run item.create type:light.directional) or an environment (environment_set)";

/// Whether `settings` render with no light and no environment.
fn unlit(settings: &operandi_cycles::Settings) -> bool {
    settings.lights.as_ref().is_none_or(Vec::is_empty)
        && settings.world.is_empty()
        && settings.dome == [0.0; 3]
}

/// Everything one render reads, worked out before it runs.
struct Job<'a> {
    scene: &'a Scene,
    meshes: Vec<operandi_cycles::RenderMesh>,
    settings: operandi_cycles::Settings,
    outputs: Vec<operandi_core::render_outputs::RenderOutput>,
    context: operandi_cycles::OutputContext,
    notes: Vec<String>,
    /// `None` renders with Cycles.
    kit: Option<(operandi_core::kit_render::KitRenderer, Vec<String>)>,
}

/// The renderer `id` ready to run here: `None` for Cycles, else the kit
/// renderer.
fn renderer_of(id: &str) -> Result<Option<operandi_core::kit_render::KitRenderer>> {
    if operandi_core::render_settings::is_built_in_renderer(id) {
        if !operandi_cycles::available() {
            return Err(
                "Cycles isn't in this operandi-mcp: run scripts/build-cycles.sh, then cargo build \
                 -p operandi-mcp --features cycles, or pass renderer: \"hydra.storm\""
                    .into(),
            );
        }
        return Ok(None);
    }
    let problems = load_kit_renderers();
    if operandi_core::kit_render::renderer(id).is_none() {
        let known: Vec<String> = std::iter::once("cycles".to_owned())
            .chain(
                operandi_core::kit_render::kit_renderers()
                    .into_iter()
                    .map(|r| r.id),
            )
            .collect();
        let mut why = format!("No renderer {id} here; renderers: {}", known.join(", "));
        if !problems.is_empty() {
            why.push_str(&format!(" ({})", problems.join("; ")));
        }
        return Err(why);
    }
    operandi_core::kit_render::check(id)?;
    Ok(operandi_core::kit_render::renderer(id))
}

/// Sets up a render of `b`'s scene as `request` asks.
fn job<'a>(b: &'a Bridge, request: &Request) -> Result<(Job<'a>, Option<u64>)> {
    let scene = &b.editor.scene;
    let id = request
        .renderer
        .as_deref()
        .unwrap_or(&scene.render.renderer);
    let kit = renderer_of(id)?;
    let evaluated = b.editor.evaluated(operandi_core::evaluate::Purpose::Final);
    let mut meshes = operandi_cycles::scene_meshes(&evaluated)?;
    let mut outputs = scene.shading_tree().render_outputs();
    if outputs.is_empty() {
        return Err("Nothing to render: no Render Output is enabled".into());
    }
    // A kit renderer gets the outputs it can make (the app's rule).
    let plan = kit
        .as_ref()
        .map(|r| operandi_cycles::kit_outputs::plan(&outputs, &r.outputs, &r.label));
    if let Some(plan) = &plan {
        outputs = plan.outputs.clone();
    }
    let (w, h, view, camera) = frame(scene, &meshes, request)?;
    let mut settings = operandi_cycles::final_settings(scene, w, h, view, &outputs);
    if let Some(samples) = request.samples {
        settings.samples = samples;
    }
    let context = operandi_cycles::OutputContext::of(scene, &settings);
    let mut notes =
        operandi_cycles::prepare_outputs(&mut settings, &mut meshes, &outputs, &context);
    if unlit(&settings) {
        notes.push(UNLIT_NOTE.into());
    }
    if let Some(plan) = &plan {
        settings.light_groups.clear();
        notes.extend(plan.notes.iter().cloned());
    }
    let kit = kit.zip(plan.map(|p| p.names));
    let job = Job {
        scene,
        meshes,
        settings,
        outputs,
        context,
        notes,
        kit,
    };
    Ok((job, camera))
}

/// Runs `job`'s renderer (and the shadowless helper render an output may
/// need) and returns the finished picture's pixels, processed as its
/// first Final Color output says.
fn run(job: &mut Job) -> Result<operandi_cycles::Image> {
    let control = operandi_cycles::RenderControl::default();
    let mut image = match &job.kit {
        Some((kit, names)) => {
            let prepared =
                operandi_cycles::snapshot::prepare(job.scene, &job.meshes, &job.settings, names);
            let image = operandi_cycles::kit_renderer::render(
                kit,
                prepared,
                &job.meshes,
                &job.settings,
                None,
                &control,
            )?;
            job.notes.extend(control.notes());
            image
        }
        None => {
            let mut image = operandi_cycles::render(&job.meshes, &job.settings)?;
            if let Some(helper) = operandi_cycles::unshadowed_settings(&job.settings, &job.outputs)
            {
                let done = operandi_cycles::render(&job.meshes, &helper)?;
                operandi_cycles::attach_unshadowed(&mut image, done);
            }
            image
        }
    };
    let mut pictures = operandi_cycles::output_pictures_in(&job.outputs, &image, &job.context);
    if let Some(k) = job
        .outputs
        .iter()
        .position(|o| o.effect == operandi_core::shader_tree::OutputEffect::FinalColor)
    {
        image.rgba = pictures.remove(k).1;
    }
    if !pictures.is_empty() {
        job.notes.push(format!(
            "{} other output(s) not saved (the headless render saves the picture only)",
            pictures.len()
        ));
    }
    let post = &job.scene.render.post;
    if post.is_active() {
        operandi_core::post_effects::apply(post, &mut image.rgba, image.width, image.height);
    }
    Ok(image)
}

/// `render`: renders the scene and saves the picture. Returns the answer
/// and, when asked for, the picture as PNG bytes scaled to `max_size`.
pub fn render(b: &Bridge, args: &Map<String, Value>) -> Result<(Value, Option<Vec<u8>>)> {
    let request = request(args)?;
    let (mut job, camera) = job(b, &request)?;
    let start = std::time::Instant::now();
    let image = run(&mut job)?;
    let seconds = start.elapsed().as_secs_f64();
    let srgb = operandi_cycles::srgb8(&image.rgba);
    save_png(&request.path, image.width, image.height, &srgb)?;
    let renderer = job.kit.as_ref().map_or("cycles", |(k, _)| k.id.as_str());
    let answer = json!({
        "path": request.path.to_string_lossy(),
        "renderer": renderer,
        "width": image.width,
        "height": image.height,
        "samples": image.samples,
        "seconds": (seconds * 100.0).round() / 100.0,
        "device": image.device,
        "denoised": image.denoised,
        "camera": camera,
        "notes": job.notes,
    });
    let picture = match request.image {
        Some(max) => Some(shrunk_png(&srgb, image.width, image.height, max)?),
        None => None,
    };
    Ok((answer, picture))
}

/// 8-bit RGBA `rgba` as PNG bytes.
fn png_bytes(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(rgba).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

/// Saves 8-bit RGBA `rgba` as a PNG file, making its folder.
fn save_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let bytes = png_bytes(width, height, rgba)?;
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// The picture as PNG bytes, scaled down (box filter) so its longest side
/// is at most `max_size`; never scaled up.
pub fn shrunk_png(rgba: &[u8], width: u32, height: u32, max_size: u32) -> Result<Vec<u8>> {
    let longest = width.max(height);
    if longest <= max_size {
        return png_bytes(width, height, rgba);
    }
    let scale = f64::from(max_size) / f64::from(longest);
    let w = ((f64::from(width) * scale).round() as u32).max(1);
    let h = ((f64::from(height) * scale).round() as u32).max(1);
    let mut out = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        let y0 = (y as u64 * height as u64 / h as u64) as u32;
        let y1 = (((y + 1) as u64 * height as u64).div_ceil(h as u64) as u32).max(y0 + 1);
        for x in 0..w {
            let x0 = (x as u64 * width as u64 / w as u64) as u32;
            let x1 = (((x + 1) as u64 * width as u64).div_ceil(w as u64) as u32).max(x0 + 1);
            let mut sum = [0u32; 4];
            for sy in y0..y1.min(height) {
                for sx in x0..x1.min(width) {
                    let i = (sy as usize * width as usize + sx as usize) * 4;
                    for c in 0..4 {
                        sum[c] += u32::from(rgba[i + c]);
                    }
                }
            }
            let n = (y1.min(height) - y0) * (x1.min(width) - x0);
            out.extend(sum.iter().map(|s| ((s + n / 2) / n) as u8));
        }
    }
    png_bytes(w, h, &out)
}

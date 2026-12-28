//! Deferred triangle raster for the 3D tab with studio lighting for egui.
//!
//! `board3d.rs` calls [`render`] when the picture changes. Mesh input comes from
//! `pcbcraft_io::board_mesh`. This file never edits the mesh.
//!
//! # Rules
//! - Depth pass then shade, average, exposure, ACES filmic, sRGB. Order-independent.
//! - Lights follow the camera. Mask openings show plating. Silk skips open pads.
//!
//! # Dependencies
//! - crates/io/src/board_mesh.rs (`BoardMesh`, `PartKind`)
//! - crates/ui-egui/src/board3d.rs (`Basis`, `flip`)
//!
//! # Do not
//! - Use the GPU; it runs in headless tests and the browser build.
//! - Spawn threads on wasm; native builds may shade rows and depth bands in parallel.
use super::scene::{Drawable, Scene, box_corners, box_indices, prepare};
use super::{Basis, FOV_TAN, NEAR, V, cross, dot, flip, sub, unit};
use pcbcraft_io::{BoardMesh, MeshPart, PartKind, apply_matrix};

/// What to draw and how, besides the camera.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Look {
    /// Copper looks like gold plating when true, tin when false.
    pub gold: bool,
    pub selected: Option<pcbcraft_doc::Id>,
    /// Samples per axis; 1 while the camera moves, 2 when it rests.
    pub ss: usize,
    /// Solder mask colour, sRGB 0..255.
    pub mask: [u8; 3],
    /// Silkscreen ink colour, sRGB 0..255.
    pub silk: [u8; 3],
}

/// Default solder mask: a deep green.
pub(super) const MASK_SRGB: [u8; 3] = [23, 86, 52];
/// Default silkscreen ink: off-white.
pub(super) const SILK_SRGB: [u8; 3] = [223, 227, 224];

type F3 = [f32; 3];

const BG: F3 = [0.0030, 0.0037, 0.0048]; // #0a0c0f in linear light
const FR4_SRGB: [u8; 3] = [186, 158, 102];
const PACKAGE_SRGB: [u8; 3] = [24, 25, 28];
const GOLD_SRGB: [u8; 3] = [217, 164, 65];
const TIN_SRGB: [u8; 3] = [201, 205, 211];
/// Assembly marks: dark magenta, far from gold and tin in lightness and from the mask in hue.
const MARK_SRGB: [u8; 3] = [146, 16, 112];
const PICKED_SRGB: [u8; 3] = [255, 170, 30];
const EXPOSURE: f32 = 1.15;

fn lin(c: u8) -> f32 {
    let c = f32::from(c) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
fn lin3(c: [u8; 3]) -> F3 {
    [lin(c[0]), lin(c[1]), lin(c[2])]
}
fn lin3f(c: [f32; 3]) -> F3 {
    lin3([
        (c[0] * 255.0).clamp(0.0, 255.0) as u8,
        (c[1] * 255.0).clamp(0.0, 255.0) as u8,
        (c[2] * 255.0).clamp(0.0, 255.0) as u8,
    ])
}
fn mul3(a: F3, b: F3) -> F3 {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}
fn scale3(a: F3, k: f32) -> F3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn add3(a: F3, b: F3) -> F3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mix3(a: F3, b: F3, t: f32) -> F3 {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}
fn d3(a: F3, b: F3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn v3(a: V) -> F3 {
    [a[0] as f32, a[1] as f32, a[2] as f32]
}
fn norm3(a: F3) -> F3 {
    let n = d3(a, a).sqrt().max(1e-12);
    [a[0] / n, a[1] / n, a[2] / n]
}

/// ACES filmic curve (Narkowicz fit) on one channel, then the sRGB transfer.
fn display_exact(x: f32) -> f32 {
    let x = x * EXPOSURE;
    let t = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
    let t = t.clamp(0.0, 1.0);
    if t <= 0.003_130_8 {
        t * 12.92
    } else {
        1.055 * t.powf(1.0 / 2.4) - 0.055
    }
}

const LUT_TOP: f32 = 8.0;
const LUT_SIZE: usize = 4096;

/// [`display_exact`] through a table: a power per channel per pixel is the
/// slowest thing a still frame does otherwise.
fn display(x: f32) -> f32 {
    static LUT: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    let lut = LUT.get_or_init(|| {
        (0..=LUT_SIZE)
            .map(|i| display_exact(i as f32 / LUT_SIZE as f32 * LUT_TOP))
            .collect()
    });
    let at = (x.max(0.0) / LUT_TOP * LUT_SIZE as f32).min(LUT_SIZE as f32 - 1.0);
    let i = at as usize;
    let f = at - i as f32;
    lut[i] + (lut[i + 1] - lut[i]) * f
}

/// The rig, in the view world: three directional lights and a bounce.
struct Rig {
    key: F3,
    fill: F3,
    rim: F3,
    bounce: F3,
    up: F3,
    eye: F3,
}
const KEY_COLOUR: F3 = [1.0, 0.86, 0.70];
const FILL_COLOUR: F3 = [0.82, 0.93, 0.80];
const RIM_COLOUR: F3 = [0.66, 0.78, 1.0];
const BOUNCE_COLOUR: F3 = [0.55, 0.50, 0.20];
const KEY_POWER: f32 = 0.95;
const FILL_POWER: f32 = 0.32;
const RIM_POWER: f32 = 0.55;
const BOUNCE_POWER: f32 = 0.10;

impl Rig {
    /// Light arriving on a surface with unit normal `n`, per channel.
    fn irradiance(&self, n: F3) -> F3 {
        let up = 0.5 + 0.5 * d3(n, self.up);
        // A dim studio: cool sky above, a warm dark floor below.
        let mut e = mix3([0.025, 0.022, 0.020], [0.085, 0.100, 0.125], up);
        e = add3(e, scale3(KEY_COLOUR, KEY_POWER * d3(n, self.key).max(0.0)));
        e = add3(
            e,
            scale3(FILL_COLOUR, FILL_POWER * d3(n, self.fill).max(0.0)),
        );
        e = add3(e, scale3(RIM_COLOUR, RIM_POWER * d3(n, self.rim).max(0.0)));
        add3(
            e,
            scale3(BOUNCE_COLOUR, BOUNCE_POWER * d3(n, self.bounce).max(0.0)),
        )
    }
    /// What a mirror-like surface sees along `r`: a small studio room made of
    /// the same lights, blurred by `k` (a high `k` is a sharp mirror).
    fn environment(&self, r: F3, k: f32) -> F3 {
        let sky = 0.5 + 0.5 * d3(r, self.up);
        let mut e = mix3([0.020, 0.018, 0.016], [0.10, 0.12, 0.15], sky);
        // The big soft box in front of the board, where the viewer stands.
        let front = (d3(r, self.eye) - 1.0) * 2.2;
        e = add3(e, scale3([0.36, 0.38, 0.40], front.exp()));
        let lobe = |dir: F3, colour: F3, power: f32, k: f32| {
            scale3(colour, power * ((d3(r, dir) - 1.0) * k).exp())
        };
        e = add3(e, lobe(self.key, KEY_COLOUR, 2.4, k));
        e = add3(e, lobe(self.fill, FILL_COLOUR, 0.8, k));
        add3(e, lobe(self.rim, RIM_COLOUR, 2.0, k))
    }
}

fn comb(a: V, x: f64, b: V, y: f64, c: V, z: f64) -> V {
    [
        a[0] * x + b[0] * y + c[0] * z,
        a[1] * x + b[1] * y + c[1] * z,
        a[2] * x + b[2] * y + c[2] * z,
    ]
}

/// What a triangle is made of and how light reaches it, computed once.
#[derive(Clone, Copy)]
struct Tri {
    n: F3,
    /// Diffuse colour times the light arriving on the face.
    diffuse: F3,
    /// Reflectance at normal incidence; zero for none.
    f0: F3,
    rough: f32,
    /// True when the sample needs a view vector for its reflection.
    shiny: bool,
    /// The same triangle seen under mask: diffuse colour when covered.
    covered: F3,
    /// Faces up on the board surface, so a contact shadow may fall on it.
    ground: bool,
}

const F_COPPER: u8 = 1;
const F_COVERED: u8 = 2;

/// Surface description before lighting.
struct Surface {
    albedo: F3,
    metal: f32,
    rough: f32,
}

fn surface(
    part: &pcbcraft_io::MeshPart,
    n: F3,
    up_facing: bool,
    look: &Look,
    mats: &Mats,
) -> Surface {
    let plastic = |c: F3, rough: f32| Surface {
        albedo: c,
        metal: 0.0,
        rough,
    };
    match part.kind {
        PartKind::Board => {
            if up_facing {
                plastic(mats.mask, 0.7)
            } else {
                plastic(mats.fr4, 0.96)
            }
        }
        PartKind::CopperTop | PartKind::CopperBottom => Surface {
            albedo: mats.copper,
            metal: if look.gold { 0.92 } else { 0.95 },
            rough: if look.gold { 0.27 } else { 0.40 },
        },
        PartKind::MarkTop | PartKind::MarkBottom => plastic(lin3(MARK_SRGB), 0.7),
        PartKind::MaskTop | PartKind::MaskBottom => plastic(mats.mask, 0.62),
        PartKind::SilkTop | PartKind::SilkBottom => plastic(mats.silk, 0.63),
        PartKind::Lead => Surface {
            albedo: part
                .color
                .or_else(|| part.prototype.as_ref().and_then(|p| p.color))
                .map_or(mats.tin, lin3f),
            metal: 1.0,
            rough: 0.44,
        },
        PartKind::Body => {
            let family = part.family.as_deref().unwrap_or("");
            let colour = part
                .color
                .or_else(|| part.prototype.as_ref().and_then(|p| p.color))
                .map(lin3f);
            match family {
                "radial" if n[2] > 0.9 || n[2] < -0.9 => Surface {
                    albedo: colour.unwrap_or(mats.tin),
                    metal: 0.9,
                    rough: 0.38,
                },
                "radial" => Surface {
                    albedo: colour.unwrap_or(lin3([20, 24, 32])),
                    metal: 0.3,
                    rough: 0.35,
                },
                "chip" => plastic(colour.unwrap_or(lin3([52, 46, 40])), 0.5),
                "axial" => plastic(colour.unwrap_or(lin3([190, 150, 96])), 0.6),
                "mark" => plastic(colour.unwrap_or(lin3([170, 172, 175])), 0.6),
                _ => plastic(colour.unwrap_or(mats.package), 0.42),
            }
        }
    }
}

struct Mats {
    mask: F3,
    mask_over: F3,
    fr4: F3,
    silk: F3,
    package: F3,
    copper: F3,
    tin: F3,
    picked: F3,
}

/// Light one visible triangle: its material, the light on its face, and the
/// colour it shows under mask. Called once per triangle that wins a sample.
fn make_tri(mesh: &BoardMesh, part: usize, nf: F3, look: &Look, mats: &Mats, rig: &Rig) -> Tri {
    let part = &mesh.parts[part];
    let is_mask = matches!(part.kind, PartKind::MaskTop | PartKind::MaskBottom);
    let picked = part.component.is_some() && part.component == look.selected;
    let solid_outward = !matches!(part.kind, PartKind::Body | PartKind::Lead);
    let mut s = surface(part, nf, nf[2].abs() >= 0.7, look, mats);
    if picked {
        s.albedo = mats.picked;
        s.metal = 0.0;
    }
    let f0 = mix3([0.04f32; 3], s.albedo, s.metal);
    let irr = rig.irradiance(nf);
    let diffuse = scale3(mul3(s.albedo, irr), 1.0 - s.metal);
    let covered = if is_mask {
        mul3(mats.mask_over, irr)
    } else {
        diffuse
    };
    Tri {
        n: nf,
        diffuse,
        f0,
        rough: s.rough,
        shiny: s.metal > 0.2 || s.rough < 0.5,
        covered,
        ground: solid_outward && nf[2] > 0.5,
    }
}

/// Explicit worker cap from `band_threads`, when set.
fn raster_thread_cap(band_threads: Option<usize>) -> Option<usize> {
    band_threads.map(|n| n.max(1))
}

/// Worker count for native depth bands and row shading.
fn raster_threads(band_threads: Option<usize>) -> usize {
    raster_thread_cap(band_threads).unwrap_or_else(|| {
        #[cfg(target_arch = "wasm32")]
        {
            1
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            rayon::current_num_threads().max(1)
        }
    })
}

/// Horizontal band height and band count for the native parallel depth pass.
fn depth_band_schedule(sh: usize, sw: usize, band_threads: Option<usize>) -> (usize, usize) {
    let threads = raster_threads(band_threads);
    if threads <= 1 || sh == 0 || sw == 0 {
        return (sh.max(1), 1);
    }
    #[cfg(target_arch = "wasm32")]
    {
        (sh, 1)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let band_h = sh.div_ceil(threads);
        let band_px = band_h * sw;
        if band_px == 0 {
            return (sh, 1);
        }
        let bands = (sh * sw).div_ceil(band_px);
        (band_h, bands)
    }
}

/// Optional hooks so unit tests can observe one render without touching other calls.
#[derive(Clone, Default)]
struct RenderProbeSlot {
    #[cfg(test)]
    probe: Option<std::sync::Arc<std::sync::Mutex<ParallelRenderProbe>>>,
    #[cfg(test)]
    witness: Option<std::sync::Arc<ConcurrencyWitness>>,
}

/// Test-only gate that records when two depth bands or shaded rows overlap in time.
#[cfg(test)]
struct PartnerGate {
    in_flight: std::sync::Mutex<usize>,
    cvar: std::sync::Condvar,
    overlap: std::sync::atomic::AtomicBool,
    gave_up: std::sync::atomic::AtomicBool,
}

#[cfg(test)]
impl PartnerGate {
    fn new() -> Self {
        use std::sync::atomic::AtomicBool;
        Self {
            in_flight: std::sync::Mutex::new(0),
            cvar: std::sync::Condvar::new(),
            overlap: AtomicBool::new(false),
            gave_up: AtomicBool::new(false),
        }
    }

    fn begin(&self) {
        use std::sync::atomic::Ordering;
        use std::time::Duration;
        if self.overlap.load(Ordering::SeqCst) || self.gave_up.load(Ordering::SeqCst) {
            return;
        }
        let Ok(mut guard) = self.in_flight.lock() else {
            return;
        };
        *guard += 1;
        if *guard >= 2 {
            self.overlap.store(true, Ordering::SeqCst);
            self.cvar.notify_all();
            return;
        }
        while !self.overlap.load(Ordering::SeqCst) {
            let wait = self
                .cvar
                .wait_timeout(guard, Duration::from_secs(2))
                .unwrap_or_else(|p| p);
            guard = wait.0;
            if *guard >= 2 {
                self.overlap.store(true, Ordering::SeqCst);
                self.cvar.notify_all();
                break;
            }
            if wait.1.timed_out() {
                self.gave_up.store(true, Ordering::SeqCst);
                break;
            }
        }
    }

    fn end(&self) {
        let Ok(mut guard) = self.in_flight.lock() else {
            return;
        };
        *guard = guard.saturating_sub(1);
        self.cvar.notify_all();
    }

    fn saw_overlap(&self) -> bool {
        self.overlap.load(std::sync::atomic::Ordering::SeqCst)
    }
}

#[cfg(test)]
struct ConcurrencyWitness {
    depth: PartnerGate,
    shade: PartnerGate,
}

#[cfg(test)]
impl ConcurrencyWitness {
    fn new() -> Self {
        Self {
            depth: PartnerGate::new(),
            shade: PartnerGate::new(),
        }
    }

    fn depth_band_begin(&self) {
        self.depth.begin();
    }

    fn depth_band_end(&self) {
        self.depth.end();
    }

    fn shade_row_begin(&self) {
        self.shade.begin();
    }

    fn shade_row_end(&self) {
        self.shade.end();
    }

    fn saw_depth_overlap(&self) -> bool {
        self.depth.saw_overlap()
    }

    fn saw_shade_overlap(&self) -> bool {
        self.shade.saw_overlap()
    }
}

#[cfg(test)]
#[derive(Default)]
pub(crate) struct ParallelRenderProbe {
    pub(crate) thread_cap: usize,
    pub(crate) depth_bands: usize,
    pub(crate) depth_pool_sizes: Vec<usize>,
    pub(crate) shade_rows: usize,
    pub(crate) shade_pool_sizes: Vec<usize>,
    pub(crate) capped_pool_stages: usize,
    pub(crate) capped_pool_sizes: Vec<usize>,
}

#[cfg(test)]
impl ParallelRenderProbe {
    pub(crate) fn workers_match_cap(sizes: &[usize], cap: usize) -> bool {
        !sizes.is_empty() && sizes.iter().all(|&n| n == cap)
    }
}

impl RenderProbeSlot {
    fn none() -> Self {
        Self::default()
    }

    #[cfg(test)]
    fn for_cap(cap: usize) -> Self {
        Self {
            probe: Some(std::sync::Arc::new(std::sync::Mutex::new(
                ParallelRenderProbe {
                    thread_cap: cap,
                    ..ParallelRenderProbe::default()
                },
            ))),
            witness: Some(std::sync::Arc::new(ConcurrencyWitness::new())),
        }
    }

    #[cfg(test)]
    fn with_witness() -> Self {
        Self {
            probe: Some(std::sync::Arc::new(std::sync::Mutex::new(
                ParallelRenderProbe::default(),
            ))),
            witness: Some(std::sync::Arc::new(ConcurrencyWitness::new())),
        }
    }

    #[cfg(test)]
    fn concurrency_witness(&self) -> Option<&ConcurrencyWitness> {
        self.witness.as_deref()
    }

    #[cfg(test)]
    fn snapshot(&self) -> Result<ParallelRenderProbe, String> {
        let Some(arc) = &self.probe else {
            return Err("parallel render probe was not wired for this render".into());
        };
        arc.lock()
            .map(|g| ParallelRenderProbe {
                thread_cap: g.thread_cap,
                depth_bands: g.depth_bands,
                depth_pool_sizes: g.depth_pool_sizes.clone(),
                shade_rows: g.shade_rows,
                shade_pool_sizes: g.shade_pool_sizes.clone(),
                capped_pool_stages: g.capped_pool_stages,
                capped_pool_sizes: g.capped_pool_sizes.clone(),
            })
            .map_err(|_| "parallel render probe lock poisoned".into())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn depth_band_begin(&self) {
        #[cfg(test)]
        if let Some(w) = self.witness.as_deref() {
            w.depth_band_begin();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn depth_band_end(&self) {
        #[cfg(test)]
        if let Some(w) = self.witness.as_deref() {
            w.depth_band_end();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn shade_row_begin(&self) {
        #[cfg(test)]
        if let Some(w) = self.witness.as_deref() {
            w.shade_row_begin();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn shade_row_end(&self) {
        #[cfg(test)]
        if let Some(w) = self.witness.as_deref() {
            w.shade_row_end();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn record_depth_band(&self) {
        #[cfg(test)]
        if let Some(p) = &self.probe
            && let Ok(mut g) = p.lock()
        {
            g.depth_bands += 1;
            g.depth_pool_sizes.push(rayon::current_num_threads());
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn record_shade_row(&self) {
        #[cfg(test)]
        if let Some(p) = &self.probe
            && let Ok(mut g) = p.lock()
        {
            g.shade_rows += 1;
            g.shade_pool_sizes.push(rayon::current_num_threads());
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn record_capped_pool_active(&self) {
        #[cfg(test)]
        if let Some(p) = &self.probe
            && let Ok(mut g) = p.lock()
        {
            g.capped_pool_stages += 1;
            g.capped_pool_sizes.push(rayon::current_num_threads());
        }
    }
}

/// Run `work` in parallel: the global rayon pool by default, or a cached pool when capped.
#[cfg(not(target_arch = "wasm32"))]
fn run_raster_parallel<R: Send>(
    band_threads: Option<usize>,
    probe: &RenderProbeSlot,
    work: impl FnOnce() -> R + Send,
) -> R {
    let threads = raster_threads(band_threads);
    if threads <= 1 {
        return work();
    }
    let Some(cap) = raster_thread_cap(band_threads) else {
        return work();
    };
    use std::sync::{Arc, Mutex, OnceLock};
    static CAP_POOL: OnceLock<Mutex<(usize, Option<Arc<rayon::ThreadPool>>)>> = OnceLock::new();
    let pool = {
        let Ok(mut slot) = CAP_POOL.get_or_init(|| Mutex::new((0, None))).lock() else {
            return work();
        };
        if slot.0 != cap {
            slot.0 = cap;
            slot.1 = rayon::ThreadPoolBuilder::new()
                .num_threads(cap)
                .build()
                .ok()
                .map(Arc::new);
        }
        slot.1.clone()
    };
    if let Some(pool) = pool {
        pool.install(|| {
            probe.record_capped_pool_active();
            work()
        })
    } else {
        work()
    }
}

/// Fill lit triangles for every id that appears in the depth buffer.
#[expect(
    clippy::too_many_arguments,
    reason = "lit cache walk shares mesh, ids, materials, and output buffers"
)]
fn warm_lit_cache(
    mesh: &BoardMesh,
    ids: &[u32],
    table: &[(u32, F3)],
    look: &Look,
    mats: &Mats,
    rig: &Rig,
    slot: &mut [u32],
    lit: &mut Vec<Tri>,
) {
    for &id in ids {
        let id = id as usize;
        if id == 0 || slot[id - 1] != 0 {
            continue;
        }
        let (pi, nf) = table[id - 1];
        lit.push(make_tri(mesh, pi as usize, nf, look, mats, rig));
        slot[id - 1] = lit.len() as u32;
    }
}

struct ShadeBand<'a> {
    w: usize,
    y: usize,
    ss: usize,
    sw: usize,
    sh: usize,
    fw: f32,
    fh: f32,
    inv: f32,
    tan: f32,
    right: F3,
    up: F3,
    fwd: F3,
    ids: &'a [u32],
    flags: &'a [u8],
    shadow: &'a [u8],
    rig: &'a Rig,
    slot: &'a [u32],
    lit: &'a [Tri],
}

impl ShadeBand<'_> {
    fn row(&self) -> Vec<egui::Color32> {
        let mut out = Vec::with_capacity(self.w);
        let mut flat: Option<(u32, u8, egui::Color32)> = None;
        let y = self.y;
        for x in 0..self.w {
            let mut sum = [0.0f32; 3];
            // Inside a face every sample of the pixel is the same triangle: shade once.
            let first = (y * self.ss) * self.sw + x * self.ss;
            let uniform = self.ss > 1
                && (0..self.ss).all(|dy| {
                    (0..self.ss).all(|dx| {
                        let at = (y * self.ss + dy) * self.sw + x * self.ss + dx;
                        self.ids[at] == self.ids[first] && self.flags[at] == self.flags[first]
                    })
                });
            // A flat, shadow-free run of one triangle repeats its last pixel.
            let id0 = self.ids[first];
            if (uniform || self.ss == 1)
                && id0 != 0
                && let Some((pid, pfl, px)) = flat
                && pid == id0
                && pfl == self.flags[first]
                && self.shadow[y * self.w + x] == 0
            {
                out.push(px);
                continue;
            }
            let (rows, cols, weight) = if uniform {
                (1, 1, (self.ss * self.ss) as f32)
            } else {
                (self.ss, self.ss, 1.0)
            };
            for dy in 0..rows {
                let sy = y * self.ss + dy;
                let ndc_y = -((sy as f32 + 0.5) / self.sh as f32 * 2.0 - 1.0) * self.tan;
                for dx in 0..cols {
                    let sx = x * self.ss + dx;
                    let at = sy * self.sw + sx;
                    let id = self.ids[at] as usize;
                    let c = if id == 0 {
                        backdrop(x as f32 / self.fw, y as f32 / self.fh)
                    } else {
                        let t = &self.lit[self.slot[id - 1] as usize - 1];
                        let mut c = if self.flags[at] & F_COVERED != 0 {
                            t.covered
                        } else {
                            t.diffuse
                        };
                        if t.ground {
                            c = scale3(c, 1.0 - f32::from(self.shadow[y * self.w + x]) / 255.0);
                        }
                        if t.shiny {
                            let ndc_x = ((sx as f32 + 0.5) / self.sw as f32 * 2.0 - 1.0)
                                * self.tan
                                * (self.sw as f32 / self.sh as f32);
                            let ray = norm3([
                                self.fwd[0] + self.right[0] * ndc_x + self.up[0] * ndc_y,
                                self.fwd[1] + self.right[1] * ndc_x + self.up[1] * ndc_y,
                                self.fwd[2] + self.right[2] * ndc_x + self.up[2] * ndc_y,
                            ]);
                            let v = [-ray[0], -ray[1], -ray[2]];
                            let nv = d3(t.n, v).max(0.0);
                            let r = [
                                2.0 * nv * t.n[0] - v[0],
                                2.0 * nv * t.n[1] - v[1],
                                2.0 * nv * t.n[2] - v[2],
                            ];
                            let k = 6.0 + (1.0 - t.rough).powi(3) * 400.0;
                            let env = self.rig.environment(r, k);
                            let fres = (1.0 - nv).powi(5);
                            let gloss = (1.0 - t.rough).max(0.04);
                            let f = [
                                t.f0[0] + (gloss - t.f0[0]).max(0.0) * fres,
                                t.f0[1] + (gloss - t.f0[1]).max(0.0) * fres,
                                t.f0[2] + (gloss - t.f0[2]).max(0.0) * fres,
                            ];
                            c = add3(c, mul3(f, env));
                        }
                        c
                    };
                    sum = add3(sum, scale3(c, weight));
                }
            }
            // Ordered dither so the near-black backdrop does not band.
            let dither = (((x * 7 + y * 13) % 16) as f32 / 16.0 - 0.5) / 255.0;
            let px = [
                display(sum[0] * self.inv) + dither,
                display(sum[1] * self.inv) + dither,
                display(sum[2] * self.inv) + dither,
            ];
            let colour = egui::Color32::from_rgb(
                (px[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                (px[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                (px[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
            );
            flat = None;
            if (uniform || self.ss == 1) && id0 != 0 && self.shadow[y * self.w + x] == 0 {
                let at = self.slot[id0 as usize - 1] as usize;
                if at > 0 && !self.lit[at - 1].shiny {
                    flat = Some((id0, self.flags[first], colour));
                }
            }
            out.push(colour);
        }
        out
    }
}

#[derive(Clone, Copy)]
struct DepthTri {
    id: u32,
    is_mask: bool,
    is_copper: bool,
    is_silk: bool,
    a: (f64, f64, f64),
    b: (f64, f64, f64),
    c: (f64, f64, f64),
    dx: f64,
    dy: f64,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
}

#[expect(
    clippy::too_many_arguments,
    reason = "depth planning shares scene, camera, supersample size, and id table"
)]
fn collect_depth_tris(
    scene: &Scene<'_>,
    mesh: &BoardMesh,
    basis: &Basis,
    sw: usize,
    sh: usize,
    focal: f64,
    cx: f64,
    cy: f64,
    ss: usize,
    table: &mut Vec<(u32, F3)>,
) -> Vec<DepthTri> {
    let mut planned = Vec::new();
    let part_size = std::mem::size_of::<MeshPart>().max(1);
    let parts_at = mesh.parts.as_ptr() as usize;
    for draw in &scene.drawables {
        // Instanced bodies and level-of-detail boxes become world-space triangles here.
        let owned_positions: Vec<[f64; 3]>;
        let owned_indices: Vec<u32>;
        let (part, positions, indices): (&MeshPart, &[[f64; 3]], &[u32]) = match *draw {
            Drawable::Tris { part, slice } => (part, slice.positions, slice.indices),
            Drawable::Instanced { part, index_len } => {
                let (Some(proto), Some(m)) = (&part.prototype, &part.instance) else {
                    continue;
                };
                owned_positions = proto
                    .positions
                    .iter()
                    .map(|p| apply_matrix(m, *p))
                    .collect();
                (part, &owned_positions[..], &proto.indices[..index_len])
            }
            Drawable::Box { part, min, max } => {
                owned_positions = box_corners(min, max).to_vec();
                owned_indices = box_indices()
                    .iter()
                    .flat_map(|f| f.iter().map(|&i| i as u32))
                    .collect();
                (part, &owned_positions[..], &owned_indices[..])
            }
        };
        let pi = (part as *const MeshPart as usize - parts_at) / part_size;
        let is_mask = matches!(part.kind, PartKind::MaskTop | PartKind::MaskBottom);
        let is_copper = matches!(
            part.kind,
            PartKind::CopperTop | PartKind::CopperBottom | PartKind::MarkTop | PartKind::MarkBottom
        );
        let is_silk = matches!(part.kind, PartKind::SilkTop | PartKind::SilkBottom);
        let solid_outward = !matches!(part.kind, PartKind::Body | PartKind::Lead);
        let cam: Vec<Option<(f64, f64, f64, V)>> = positions
            .iter()
            .map(|p| {
                let world = flip(*p);
                let rel = sub(world, basis.eye);
                let z = dot(rel, basis.fwd);
                (z > NEAR).then_some({
                    let x = dot(rel, basis.right);
                    let y = dot(rel, basis.up);
                    (cx + x / z * focal, cy - y / z * focal, 1.0 / z, world)
                })
            })
            .collect();
        for tri in indices.as_chunks::<3>().0.iter() {
            let (Some(Some(a)), Some(Some(b)), Some(Some(c))) = (
                cam.get(tri[0] as usize),
                cam.get(tri[1] as usize),
                cam.get(tri[2] as usize),
            ) else {
                continue;
            };
            let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
            if area.abs() < 1e-12 {
                continue;
            }
            let x0 = a.0.min(b.0).min(c.0).floor().max(0.0) as usize;
            let x1 = (a.0.max(b.0).max(c.0).ceil().max(0.0) as usize).min(sw.saturating_sub(1));
            let y0 = a.1.min(b.1).min(c.1).floor().max(0.0) as usize;
            let y1 = (a.1.max(b.1).max(c.1).ceil().max(0.0) as usize).min(sh.saturating_sub(1));
            if x0 > x1 || y0 > y1 {
                continue;
            }
            // While the camera moves, specks under a pixel are not worth the time.
            if ss == 1 && x1 - x0 <= 1 && y1 - y0 <= 1 {
                continue;
            }
            let mut n = unit(cross(sub(b.3, a.3), sub(c.3, a.3)));
            let facing = dot(n, sub(basis.eye, a.3));
            if solid_outward {
                // Closed solids wound outward before the mirror: the far side is never seen.
                if facing >= 0.0 {
                    continue;
                }
                n = [-n[0], -n[1], -n[2]];
            } else if facing < 0.0 {
                n = [-n[0], -n[1], -n[2]];
            }
            let nf = v3(n);
            let id = table.len() as u32 + 1;
            table.push((pi as u32, nf));
            // Depth is linear in screen space once taken as 1/z: a plane.
            let dx = ((b.2 - a.2) * (c.1 - a.1) - (c.2 - a.2) * (b.1 - a.1)) / area;
            let dy = ((c.2 - a.2) * (b.0 - a.0) - (b.2 - a.2) * (c.0 - a.0)) / area;
            planned.push(DepthTri {
                id,
                is_mask,
                is_copper,
                is_silk,
                a: (a.0, a.1, a.2),
                b: (b.0, b.1, b.2),
                c: (c.0, c.1, c.2),
                dx,
                dy,
                x0,
                x1,
                y0,
                y1,
            });
        }
    }
    planned
}

fn raster_depth_tris(
    tris: &[DepthTri],
    sw: usize,
    depth: &mut [f32],
    ids: &mut [u32],
    flags: &mut [u8],
    band_y0: usize,
    band_y1: usize,
) {
    for tri in tris {
        let py0 = tri.y0.max(band_y0);
        let py1 = tri.y1.min(band_y1.saturating_sub(1));
        if py0 > py1 {
            continue;
        }
        let edges = [
            ((tri.a.0, tri.a.1), (tri.b.0, tri.b.1)),
            ((tri.b.0, tri.b.1), (tri.c.0, tri.c.1)),
            ((tri.c.0, tri.c.1), (tri.a.0, tri.a.1)),
        ];
        for py in py0..=py1 {
            let fy = py as f64 + 0.5;
            let (mut xl, mut xr) = (f64::INFINITY, f64::NEG_INFINITY);
            for (p, q) in edges {
                if (p.1 <= fy) != (q.1 <= fy) {
                    let x = p.0 + (fy - p.1) / (q.1 - p.1) * (q.0 - p.0);
                    xl = xl.min(x);
                    xr = xr.max(x);
                }
            }
            if xl > xr {
                continue;
            }
            let first = ((xl - 0.5).ceil().max(tri.x0 as f64)) as usize;
            let last = ((xr - 0.5).floor().min(tri.x1 as f64)) as usize;
            if (xr - 0.5).floor() < first as f64 {
                continue;
            }
            let row = (py - band_y0) * sw;
            for px in first..=last {
                let iz = (tri.a.2 + tri.dx * (px as f64 + 0.5 - tri.a.0) + tri.dy * (fy - tri.a.1))
                    as f32;
                let at = row + px;
                if iz > depth[at] {
                    let old = flags[at];
                    // Ink never lies over an exposed pad: the mask opening clips it.
                    if tri.is_silk && old & F_COPPER != 0 {
                        continue;
                    }
                    // Copper no deeper than the mask is thick shows through it.
                    let covers = tri.is_mask
                        && old & F_COPPER != 0
                        && depth[at] > 0.0
                        && (1.0 / depth[at] as f64 - 1.0 / iz as f64) < 0.08;
                    depth[at] = iz;
                    ids[at] = tri.id;
                    flags[at] = if tri.is_copper {
                        F_COPPER
                    } else if covers {
                        F_COVERED
                    } else {
                        0
                    };
                }
            }
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "depth pass shares scene, camera, supersample buffers, and id table"
)]
fn raster_depth(
    scene: &Scene<'_>,
    mesh: &BoardMesh,
    basis: &Basis,
    sw: usize,
    sh: usize,
    focal: f64,
    cx: f64,
    cy: f64,
    ss: usize,
    band_threads: Option<usize>,
    #[cfg_attr(
        target_arch = "wasm32",
        expect(
            unused_variables,
            reason = "parallel render probe is wired only on native builds"
        )
    )]
    probe: &RenderProbeSlot,
    depth: &mut [f32],
    ids: &mut [u32],
    flags: &mut [u8],
    table: &mut Vec<(u32, F3)>,
) {
    let planned = collect_depth_tris(scene, mesh, basis, sw, sh, focal, cx, cy, ss, table);
    let bands = depth_band_schedule(sh, sw, band_threads).1;
    if bands <= 1 {
        raster_depth_tris(&planned, sw, depth, ids, flags, 0, sh);
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    raster_depth_parallel_bands(&planned, sh, sw, band_threads, probe, depth, ids, flags);
}

#[cfg(not(target_arch = "wasm32"))]
#[expect(
    clippy::too_many_arguments,
    reason = "depth bands share the same framebuffer slices as the serial path"
)]
fn raster_depth_parallel_bands(
    planned: &[DepthTri],
    sh: usize,
    sw: usize,
    band_threads: Option<usize>,
    probe: &RenderProbeSlot,
    depth: &mut [f32],
    ids: &mut [u32],
    flags: &mut [u8],
) {
    use rayon::prelude::*;
    let (band_h, _) = depth_band_schedule(sh, sw, band_threads);
    let band_px = band_h * sw;
    if band_px == 0 {
        raster_depth_tris(planned, sw, depth, ids, flags, 0, sh);
        return;
    }
    let hook = probe.clone();
    run_raster_parallel(band_threads, &hook, || {
        depth
            .par_chunks_mut(band_px)
            .zip(ids.par_chunks_mut(band_px))
            .zip(flags.par_chunks_mut(band_px))
            .enumerate()
            .for_each(|(bi, ((depth_band, ids_band), flags_band))| {
                let y0 = bi * band_h;
                if y0 >= sh {
                    return;
                }
                let y1 = (y0 + band_h).min(sh);
                let len = (y1 - y0) * sw;
                hook.depth_band_begin();
                hook.record_depth_band();
                raster_depth_tris(
                    planned,
                    sw,
                    &mut depth_band[..len],
                    &mut ids_band[..len],
                    &mut flags_band[..len],
                    y0,
                    y1,
                );
                hook.depth_band_end();
            });
    });
}

/// Draw the mesh at `w` by `h` pixels.
///
/// Why: a painter-ordered triangle soup cannot hold coplanar layers apart; a
/// depth buffer can, and it costs little on a board.
///
/// # Rules
/// - Triangles with a corner behind the near plane are dropped, not clipped.
/// - Both faces draw, lit from the side that faces the camera.
/// - Parts draw in mesh order: copper, then mask, then silk, then bodies; the
///   mask and silk rules above lean on that order.
///
/// # Do not
/// - Call it every frame; `board3d.rs` caches the image.
pub(super) fn render(
    mesh: &BoardMesh,
    basis: &Basis,
    w: usize,
    h: usize,
    look: &Look,
    band_threads: Option<usize>,
) -> egui::ColorImage {
    render_with_probe(
        mesh,
        basis,
        w,
        h,
        look,
        band_threads,
        RenderProbeSlot::none(),
    )
}

fn render_with_probe(
    mesh: &BoardMesh,
    basis: &Basis,
    w: usize,
    h: usize,
    look: &Look,
    band_threads: Option<usize>,
    probe: RenderProbeSlot,
) -> egui::ColorImage {
    render_picture(mesh, basis, w, h, look, band_threads, probe)
}

/// Headless render with parallelism hooks, for board3d unit tests.
#[cfg(test)]
pub(crate) fn render_probed(
    mesh: &BoardMesh,
    basis: &Basis,
    w: usize,
    h: usize,
    look: &Look,
    band_threads: Option<usize>,
    probe: ParallelRenderProbeSlot,
) -> egui::ColorImage {
    render_picture(mesh, basis, w, h, look, band_threads, probe.0)
}

/// Like [`render`] but optionally records parallelism hooks for unit tests.
#[cfg(test)]
pub(crate) fn render_maybe_probed(
    mesh: &BoardMesh,
    basis: &Basis,
    w: usize,
    h: usize,
    look: &Look,
    band_threads: Option<usize>,
    probe: Option<ParallelRenderProbeSlot>,
) -> egui::ColorImage {
    match probe {
        #[cfg(not(target_arch = "wasm32"))]
        Some(slot) => render_probed(mesh, basis, w, h, look, band_threads, slot),
        _ => render(mesh, basis, w, h, look, band_threads),
    }
}

/// Row count of depth bands for a supersampled framebuffer and thread cap.
#[cfg(test)]
pub(crate) fn depth_band_count(sh: usize, sw: usize, band_threads: Option<usize>) -> usize {
    depth_band_schedule(sh, sw, band_threads).1
}

/// Parallel render hooks wired for one still frame.
#[cfg(test)]
#[derive(Clone)]
pub(crate) struct ParallelRenderProbeSlot(RenderProbeSlot);

#[cfg(test)]
impl ParallelRenderProbeSlot {
    pub(crate) fn for_cap(cap: usize) -> Self {
        Self(RenderProbeSlot::for_cap(cap))
    }

    pub(crate) fn with_witness() -> Self {
        Self(RenderProbeSlot::with_witness())
    }

    pub(crate) fn snapshot(&self) -> Result<ParallelRenderProbe, String> {
        self.0.snapshot()
    }

    pub(crate) fn saw_depth_overlap(&self) -> bool {
        self.0
            .concurrency_witness()
            .is_some_and(|w| w.saw_depth_overlap())
    }

    pub(crate) fn saw_shade_overlap(&self) -> bool {
        self.0
            .concurrency_witness()
            .is_some_and(|w| w.saw_shade_overlap())
    }
}

#[cfg(test)]
thread_local! {
    static TEST_LAST_BAND_THREADS: std::cell::Cell<Option<Option<usize>>> =
        const { std::cell::Cell::new(None) };
}

/// Band-thread cap last passed into [`render_picture`]; unit tests only.
#[cfg(test)]
pub(crate) fn test_last_band_threads() -> Option<Option<usize>> {
    TEST_LAST_BAND_THREADS.with(|c| c.get())
}

/// Draw the mesh like [`render`], optionally recording parallelism hooks for tests.
fn render_picture(
    mesh: &BoardMesh,
    basis: &Basis,
    w: usize,
    h: usize,
    look: &Look,
    band_threads: Option<usize>,
    probe: RenderProbeSlot,
) -> egui::ColorImage {
    #[cfg(test)]
    TEST_LAST_BAND_THREADS.with(|c| c.set(Some(band_threads)));
    let ss = look.ss.max(1);
    let (sw, sh) = (w * ss, h * ss);
    let focal = sh as f64 / 2.0 / FOV_TAN;
    let (cx, cy) = (sw as f64 / 2.0, sh as f64 / 2.0);
    let mut depth = vec![0.0f32; sw * sh];
    let mut ids = vec![0u32; sw * sh];
    let mut flags = vec![0u8; sw * sh];

    let toward_eye = [-basis.fwd[0], -basis.fwd[1], -basis.fwd[2]];
    // Seen from below the board, the face leans the other way: the rig turns over
    // with the camera so the underside is lit like the top, not from behind.
    let flipped = toward_eye[2] < 0.0;
    let basis_up = if flipped {
        [-basis.up[0], -basis.up[1], -basis.up[2]]
    } else {
        basis.up
    };
    // Upper right at about 46 degrees, a cool rim from behind, a soft fill from the left.
    let key = unit(comb(basis_up, 0.72, basis.right, 0.62, toward_eye, 0.55));
    let fill = unit(comb(basis_up, 0.30, basis.right, -0.85, toward_eye, 0.50));
    let rim = unit(comb(basis_up, 0.45, basis.right, -0.25, toward_eye, -0.85));
    let bounce = unit(comb(basis_up, -0.8, basis.right, 0.1, toward_eye, 0.45));
    let rig = Rig {
        key: v3(key),
        fill: v3(fill),
        rim: v3(rim),
        bounce: v3(bounce),
        up: v3(basis_up),
        eye: v3(toward_eye),
    };
    let mats = {
        let mask = lin3(look.mask);
        let copper = lin3(if look.gold { GOLD_SRGB } else { TIN_SRGB });
        Mats {
            mask,
            // Copper shows through the thin mask: lighter and warmer.
            mask_over: mix3(scale3(mask, 1.3), scale3(lin3(GOLD_SRGB), 0.35), 0.09),
            fr4: lin3(FR4_SRGB),
            silk: lin3(look.silk),
            package: lin3(PACKAGE_SRGB),
            copper,
            tin: lin3(TIN_SRGB),
            picked: lin3(PICKED_SRGB),
        }
    };

    let mut table: Vec<(u32, F3)> = Vec::new();
    let scene = prepare(mesh, basis, sw, sh, focal, cx, cy, ss);
    raster_depth(
        &scene,
        mesh,
        basis,
        sw,
        sh,
        focal,
        cx,
        cy,
        ss,
        band_threads,
        &probe,
        &mut depth,
        &mut ids,
        &mut flags,
        &mut table,
    );

    // Lit triangles are made on first use: most of the table is never visible.
    let mut slot = vec![0u32; table.len()];
    let mut lit: Vec<Tri> = Vec::new();
    warm_lit_cache(mesh, &ids, &table, look, &mats, &rig, &mut slot, &mut lit);
    let shadow = contact_shadow(mesh, basis, w, h);
    let tan = FOV_TAN as f32;
    let (right, up, fwd) = (v3(basis.right), v3(basis.up), v3(basis.fwd));
    let inv = 1.0 / (ss * ss) as f32;
    let (fw, fh) = (w as f32, h as f32);
    let threads = raster_threads(band_threads);
    // Shade: one pass over the samples, averaged into pixels in linear light.
    let rows: Vec<Vec<egui::Color32>> = if threads <= 1 {
        (0..h)
            .map(|y| {
                ShadeBand {
                    w,
                    y,
                    ss,
                    sw,
                    sh,
                    fw,
                    fh,
                    inv,
                    tan,
                    right,
                    up,
                    fwd,
                    ids: &ids,
                    flags: &flags,
                    shadow: &shadow,
                    rig: &rig,
                    slot: &slot,
                    lit: &lit,
                }
                .row()
            })
            .collect()
    } else {
        #[cfg(target_arch = "wasm32")]
        {
            (0..h)
                .map(|y| {
                    ShadeBand {
                        w,
                        y,
                        ss,
                        sw,
                        sh,
                        fw,
                        fh,
                        inv,
                        tan,
                        right,
                        up,
                        fwd,
                        ids: &ids,
                        flags: &flags,
                        shadow: &shadow,
                        rig: &rig,
                        slot: &slot,
                        lit: &lit,
                    }
                    .row()
                })
                .collect()
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            use rayon::prelude::*;
            run_raster_parallel(band_threads, &probe, || {
                (0..h)
                    .into_par_iter()
                    .map(|y| {
                        probe.shade_row_begin();
                        probe.record_shade_row();
                        let row = ShadeBand {
                            w,
                            y,
                            ss,
                            sw,
                            sh,
                            fw,
                            fh,
                            inv,
                            tan,
                            right,
                            up,
                            fwd,
                            ids: &ids,
                            flags: &flags,
                            shadow: &shadow,
                            rig: &rig,
                            slot: &slot,
                            lit: &lit,
                        }
                        .row();
                        probe.shade_row_end();
                        row
                    })
                    .collect()
            })
        }
    };
    let out: Vec<egui::Color32> = rows.into_iter().flatten().collect();
    egui::ColorImage::new([w, h], out)
}

/// Near-black studio backdrop with a soft pool of light under the board and a
/// vignette; `u` and `v` run 0..1 across the picture.
fn backdrop(u: f32, v: f32) -> F3 {
    let (dx, dy) = (u - 0.5, (v - 0.55) * 1.15);
    let r2 = dx * dx + dy * dy;
    let pool = (1.0 - r2 * 5.0).max(0.0);
    let vignette = (1.0 - r2 * 1.1).clamp(0.2, 1.0);
    add3(
        scale3(BG, vignette),
        scale3([0.0090, 0.0105, 0.0130], pool * pool),
    )
}

/// Soft contact shadow under part bodies: darkness 0..255 per output pixel.
///
/// Why: a flat-shaded board gives parts nothing to sit on. Each body's
/// footprint grows into four nested rings of rising darkness on the board
/// plane; the result is blurred, and only faces up on the board surface
/// take it, so it costs a few small polygons and two box blurs, never a
/// per-pixel search.
///
/// # Rules
/// - Rings are star polygons around the footprint centre, fanned into triangles.
/// - Only the bottom ring of each body counts; marks and leads add nothing.
fn contact_shadow(mesh: &BoardMesh, basis: &Basis, w: usize, h: usize) -> Vec<u8> {
    let mut map = vec![0u8; w * h];
    let focal = h as f64 / 2.0 / FOV_TAN;
    let (cx, cy) = (w as f64 / 2.0, h as f64 / 2.0);
    let project = |p: V| -> Option<(f64, f64)> {
        let world = flip(p);
        let rel = sub(world, basis.eye);
        let z = dot(rel, basis.fwd);
        (z > NEAR).then_some((
            cx + dot(rel, basis.right) / z * focal,
            cy - dot(rel, basis.up) / z * focal,
        ))
    };
    const RINGS: [(f64, u8); 4] = [(1.0, 46), (0.72, 78), (0.46, 108), (0.2, 140)];
    for part in &mesh.parts {
        if part.kind != PartKind::Body || part.family.as_deref() == Some("mark") {
            continue;
        }
        let Some((lo, hi)) = part.bounds() else {
            continue;
        };
        let height = hi[2] - lo[2];
        let reach = (0.35 + 0.55 * height).clamp(0.3, 2.4);
        let mut foot: Vec<(f64, f64)> = part
            .positions
            .iter()
            .filter(|p| p[2] <= lo[2] + 1e-6)
            .map(|p| (p[0], p[1]))
            .collect();
        if foot.len() < 3 {
            continue;
        }
        foot.dedup();
        let (mx, my) = (
            foot.iter().map(|p| p.0).sum::<f64>() / foot.len() as f64,
            foot.iter().map(|p| p.1).sum::<f64>() / foot.len() as f64,
        );
        foot.sort_by(|a, b| {
            (a.1 - my)
                .atan2(a.0 - mx)
                .total_cmp(&(b.1 - my).atan2(b.0 - mx))
        });
        for (grow, dark) in RINGS {
            let ring: Option<Vec<(f64, f64)>> = foot
                .iter()
                .map(|p| {
                    let (dx, dy) = (p.0 - mx, p.1 - my);
                    let len = (dx * dx + dy * dy).sqrt().max(1e-6);
                    let k = (len + reach * grow) / len;
                    project([mx + dx * k, my + dy * k, lo[2]])
                })
                .collect();
            let Some(ring) = ring else { continue };
            let centre = project([mx, my, lo[2]]);
            let Some(centre) = centre else { continue };
            for i in 0..ring.len() {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                fill_triangle(&mut map, w, h, centre, a, b, dark);
            }
        }
    }
    blur(&mut map, w, h);
    blur(&mut map, w, h);
    map
}

/// Write `value` into every pixel centre inside the triangle, keeping the larger.
fn fill_triangle(
    map: &mut [u8],
    w: usize,
    h: usize,
    a: (f64, f64),
    b: (f64, f64),
    c: (f64, f64),
    value: u8,
) {
    let y0 = a.1.min(b.1).min(c.1).floor().max(0.0) as usize;
    let y1 = (a.1.max(b.1).max(c.1).ceil().max(0.0) as usize).min(h.saturating_sub(1));
    for py in y0..=y1 {
        let fy = py as f64 + 0.5;
        let (mut xl, mut xr) = (f64::INFINITY, f64::NEG_INFINITY);
        for (p, q) in [(a, b), (b, c), (c, a)] {
            if (p.1 <= fy) != (q.1 <= fy) {
                let x = p.0 + (fy - p.1) / (q.1 - p.1) * (q.0 - p.0);
                xl = xl.min(x);
                xr = xr.max(x);
            }
        }
        if xl > xr {
            continue;
        }
        let first = (xl - 0.5).ceil().max(0.0) as usize;
        let last = ((xr - 0.5).floor().max(-1.0) + 1.0).min(w as f64) as usize;
        for px in first..last {
            let at = py * w + px;
            map[at] = map[at].max(value);
        }
    }
}

/// One 3 by 3 box blur in place, as a horizontal then a vertical pass.
fn blur(map: &mut [u8], w: usize, h: usize) {
    if w < 3 || h < 3 {
        return;
    }
    let mut mid = vec![0u16; w * h];
    for y in 0..h {
        for x in 1..w - 1 {
            let i = y * w + x;
            mid[i] = u16::from(map[i - 1]) + u16::from(map[i]) + u16::from(map[i + 1]);
        }
    }
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let i = y * w + x;
            map[i] = ((mid[i - w] + mid[i] + mid[i + w]) / 9) as u8;
        }
    }
}

#[cfg(test)]
mod mark_tests {
    use super::*;
    use crate::board3d::View3d;
    use pcbcraft_doc::Project;
    use pcbcraft_io::{MeshLayers, PartKind, board_mesh};

    /// How many board solids enter the depth plan under the same rules as [`collect_depth_tris`].
    #[expect(
        clippy::too_many_arguments,
        reason = "reference count mirrors collect_depth_tris camera and cull toggles"
    )]
    fn count_board_solids_planned(
        scene: &Scene<'_>,
        basis: &Basis,
        sw: usize,
        sh: usize,
        focal: f64,
        cx: f64,
        cy: f64,
        ss: usize,
        cull_backfaces: bool,
    ) -> usize {
        let mut n = 0usize;
        for draw in &scene.drawables {
            let Drawable::Tris { part, slice } = *draw else {
                continue;
            };
            if part.kind != PartKind::Board {
                continue;
            }
            let cam: Vec<Option<(f64, f64, f64, V)>> = slice
                .positions
                .iter()
                .map(|p| {
                    let world = flip(*p);
                    let rel = sub(world, basis.eye);
                    let z = dot(rel, basis.fwd);
                    (z > NEAR).then_some({
                        let x = dot(rel, basis.right);
                        let y = dot(rel, basis.up);
                        (cx + x / z * focal, cy - y / z * focal, 1.0 / z, world)
                    })
                })
                .collect();
            for tri in slice.indices.as_chunks::<3>().0.iter() {
                let (Some(Some(a)), Some(Some(b)), Some(Some(c))) = (
                    cam.get(tri[0] as usize),
                    cam.get(tri[1] as usize),
                    cam.get(tri[2] as usize),
                ) else {
                    continue;
                };
                let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
                if area.abs() < 1e-12 {
                    continue;
                }
                let x0 = a.0.min(b.0).min(c.0).floor().max(0.0) as usize;
                let x1 = (a.0.max(b.0).max(c.0).ceil().max(0.0) as usize).min(sw.saturating_sub(1));
                let y0 = a.1.min(b.1).min(c.1).floor().max(0.0) as usize;
                let y1 = (a.1.max(b.1).max(c.1).ceil().max(0.0) as usize).min(sh.saturating_sub(1));
                if x0 > x1 || y0 > y1 {
                    continue;
                }
                if ss == 1 && x1 - x0 <= 1 && y1 - y0 <= 1 {
                    continue;
                }
                let nvec = unit(cross(sub(b.3, a.3), sub(c.3, a.3)));
                let facing = dot(nvec, sub(basis.eye, a.3));
                if cull_backfaces && facing >= 0.0 {
                    continue;
                }
                n += 1;
            }
        }
        n
    }

    /// Board solids whose geometric normal points up (+Z), under the same screen rules as production.
    #[expect(
        clippy::too_many_arguments,
        reason = "reference count mirrors collect_depth_tris camera and cull toggles"
    )]
    fn count_board_upward_faces_planned(
        scene: &Scene<'_>,
        basis: &Basis,
        sw: usize,
        sh: usize,
        focal: f64,
        cx: f64,
        cy: f64,
        ss: usize,
        cull_backfaces: bool,
    ) -> usize {
        let up = [0.0, 0.0, 1.0];
        let mut n = 0usize;
        for draw in &scene.drawables {
            let Drawable::Tris { part, slice } = *draw else {
                continue;
            };
            if part.kind != PartKind::Board {
                continue;
            }
            let cam: Vec<Option<(f64, f64, f64, V)>> = slice
                .positions
                .iter()
                .map(|p| {
                    let world = flip(*p);
                    let rel = sub(world, basis.eye);
                    let z = dot(rel, basis.fwd);
                    (z > NEAR).then_some({
                        let x = dot(rel, basis.right);
                        let y = dot(rel, basis.up);
                        (cx + x / z * focal, cy - y / z * focal, 1.0 / z, world)
                    })
                })
                .collect();
            for tri in slice.indices.as_chunks::<3>().0.iter() {
                let (Some(Some(a)), Some(Some(b)), Some(Some(c))) = (
                    cam.get(tri[0] as usize),
                    cam.get(tri[1] as usize),
                    cam.get(tri[2] as usize),
                ) else {
                    continue;
                };
                let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
                if area.abs() < 1e-12 {
                    continue;
                }
                let nvec = unit(cross(sub(b.3, a.3), sub(c.3, a.3)));
                if dot(nvec, up) < 0.5 {
                    continue;
                }
                let x0 = a.0.min(b.0).min(c.0).floor().max(0.0) as usize;
                let x1 = (a.0.max(b.0).max(c.0).ceil().max(0.0) as usize).min(sw.saturating_sub(1));
                let y0 = a.1.min(b.1).min(c.1).floor().max(0.0) as usize;
                let y1 = (a.1.max(b.1).max(c.1).ceil().max(0.0) as usize).min(sh.saturating_sub(1));
                if x0 > x1 || y0 > y1 {
                    continue;
                }
                if ss == 1 && x1 - x0 <= 1 && y1 - y0 <= 1 {
                    continue;
                }
                let facing = dot(nvec, sub(basis.eye, a.3));
                if cull_backfaces && facing >= 0.0 {
                    continue;
                }
                n += 1;
            }
        }
        n
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn render_forwards_band_threads_to_depth_schedule() -> Result<(), String> {
        let mesh = board_mesh(&Project::default(), MeshLayers::default())?;
        let basis = View3d::default().basis();
        let look = Look {
            gold: false,
            selected: None,
            ss: 2,
            mask: MASK_SRGB,
            silk: SILK_SRGB,
        };
        let w = 200usize;
        let h = 150usize;
        let serial_probe = RenderProbeSlot::for_cap(1);
        let _ = render_with_probe(&mesh, &basis, w, h, &look, Some(1), serial_probe.clone());
        let serial_snap = serial_probe.snapshot()?;
        assert_eq!(
            serial_snap.depth_bands, 1,
            "the render entry must honour a single worker cap"
        );
        assert_eq!(
            serial_snap.capped_pool_stages, 0,
            "one worker must not install a capped rayon pool"
        );
        let parallel_probe = RenderProbeSlot::for_cap(4);
        let _ = render_with_probe(&mesh, &basis, w, h, &look, Some(4), parallel_probe.clone());
        let parallel_snap = parallel_probe.snapshot()?;
        assert!(
            parallel_snap.depth_bands > 1,
            "the render entry must shard depth when the worker cap is four"
        );
        let via_render = render(&mesh, &basis, w, h, &look, Some(1));
        assert_eq!(
            test_last_band_threads(),
            Some(Some(1)),
            "render must forward the worker cap into the depth schedule"
        );
        let via_probe =
            render_with_probe(&mesh, &basis, w, h, &look, Some(1), RenderProbeSlot::none());
        if via_render.pixels != via_probe.pixels {
            return Err("render must delegate to the same raster path as render_with_probe".into());
        }
        let _ = render(&mesh, &basis, w, h, &look, Some(4));
        assert_eq!(
            test_last_band_threads(),
            Some(Some(4)),
            "render must forward a multi-worker cap into the depth schedule"
        );
        Ok(())
    }

    #[test]
    fn capped_workers_split_depth_into_multiple_bands() {
        assert_eq!(depth_band_schedule(600, 800, Some(1)).1, 1);
        #[cfg(not(target_arch = "wasm32"))]
        {
            assert!(
                depth_band_schedule(600, 800, Some(4)).1 > 1,
                "a four worker cap must shard the depth buffer into parallel bands"
            );
            assert!(
                raster_threads(Some(4)) > 1,
                "row shading must see more than one worker when the bench cap is four"
            );
        }
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn capped_render_runs_parallel_depth_bands_and_shading() -> Result<(), String> {
        let cap = 4usize;
        let w = 200usize;
        let h = 150usize;
        let ss = 2usize;
        let (sh, sw) = (h * ss, w * ss);
        let expected_bands = depth_band_schedule(sh, sw, Some(cap)).1;
        let probe = RenderProbeSlot::for_cap(cap);
        let mesh = board_mesh(&Project::default(), MeshLayers::default())?;
        let basis = View3d::default().basis();
        let look = Look {
            gold: false,
            selected: None,
            ss,
            mask: MASK_SRGB,
            silk: SILK_SRGB,
        };
        let _ = render_picture(&mesh, &basis, w, h, &look, Some(cap), probe.clone());
        let snap = probe.snapshot()?;
        assert!(
            expected_bands > 1,
            "the four-thread cap must split this framebuffer into multiple depth bands"
        );
        assert_eq!(
            snap.depth_bands, expected_bands,
            "every depth band must run once under the capped pool"
        );
        assert!(
            ParallelRenderProbe::workers_match_cap(&snap.depth_pool_sizes, cap),
            "each depth band must see the capped rayon pool size"
        );
        assert_eq!(
            snap.shade_rows, h,
            "row shading must touch every output row under the cap"
        );
        assert!(
            ParallelRenderProbe::workers_match_cap(&snap.shade_pool_sizes, cap),
            "each shaded row must see the capped rayon pool size"
        );
        assert_eq!(
            snap.capped_pool_stages, 2,
            "depth and row shading must each install the capped pool when threaded"
        );
        assert!(
            ParallelRenderProbe::workers_match_cap(&snap.capped_pool_sizes, cap),
            "capped pool stages must run with the requested worker count"
        );
        let Some(witness) = probe.concurrency_witness() else {
            return Err("parallel render concurrency witness was not wired".into());
        };
        assert!(
            witness.saw_depth_overlap(),
            "depth bands must overlap while rasterising under the capped pool"
        );
        assert!(
            witness.saw_shade_overlap(),
            "shaded rows must overlap while rasterising under the capped pool"
        );
        Ok(())
    }

    #[test]
    fn backface_culling_skips_outward_faces_aimed_at_the_camera() -> Result<(), String> {
        let mesh = board_mesh(&Project::default(), MeshLayers::default())?;
        let view = View3d {
            pitch: -1.45,
            dist: 80.0,
            ..View3d::default()
        };
        let basis = view.basis();
        assert!(
            dot(basis.right, basis.right) > 0.25,
            "the camera basis stays usable below the clamped quarter turn"
        );
        let (sw, sh) = (128usize, 128usize);
        let ss = 1usize;
        let focal = sh as f64 / 2.0 / FOV_TAN;
        let (cx, cy) = (sw as f64 / 2.0, sh as f64 / 2.0);
        let scene = prepare(&mesh, &basis, sw, sh, focal, cx, cy, ss);
        let mut depth = vec![0.0f32; sw * sh];
        let mut ids = vec![0u32; sw * sh];
        let mut flags = vec![0u8; sw * sh];
        let mut table = Vec::new();
        raster_depth(
            &scene,
            &mesh,
            &basis,
            sw,
            sh,
            focal,
            cx,
            cy,
            ss,
            Some(1),
            &RenderProbeSlot::none(),
            &mut depth,
            &mut ids,
            &mut flags,
            &mut table,
        );
        let board_in_table = table
            .iter()
            .filter(|&&(pi, _)| mesh.parts[pi as usize].kind == PartKind::Board)
            .count();
        let culled_expected =
            count_board_solids_planned(&scene, &basis, sw, sh, focal, cx, cy, ss, true);
        let uncull_expected =
            count_board_solids_planned(&scene, &basis, sw, sh, focal, cx, cy, ss, false);
        assert_eq!(
            board_in_table, culled_expected,
            "the production depth pass must plan the same board triangles as outward solid culling"
        );
        assert!(
            uncull_expected > culled_expected,
            "viewing the slab from below must drop back faces that would still project"
        );
        assert!(
            board_in_table > 0,
            "the underside of the slab should still project board solids"
        );
        let upward_when_culled =
            count_board_upward_faces_planned(&scene, &basis, sw, sh, focal, cx, cy, ss, true);
        let upward_without_cull =
            count_board_upward_faces_planned(&scene, &basis, sw, sh, focal, cx, cy, ss, false);
        assert_eq!(
            upward_when_culled, 0,
            "outward culling must drop upward board faces when the camera looks from below"
        );
        assert!(
            upward_without_cull > 0,
            "the default slab still has upward faces that would plan without back face culling"
        );
        Ok(())
    }

    #[test]
    fn an_assembly_mark_stands_out_from_gold_and_tin_copper() {
        let colour = |c: [u8; 3]| egui::Color32::from_rgb(c[0], c[1], c[2]);
        for copper in [GOLD_SRGB, TIN_SRGB] {
            let ratio = crate::contrast::contrast_ratio(colour(MARK_SRGB), colour(copper));
            assert!(ratio >= 3.0, "contrast against {copper:?} is {ratio:.2}");
        }
    }
}

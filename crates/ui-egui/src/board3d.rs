//! The 3D View tab: the board mesh from `pcbcraft_io::board_mesh`, drawn by the
//! depth-buffered software renderer in `board3d/raster.rs` into one image that
//! egui paints. It needs no GPU renderer of its own, so it runs in headless
//! tests and in the browser build. Camera state lives here, never in the
//! project document.
//!
//! Local rules: board coordinates run y up and z is up, right-handed. The 3D
//! world uses them unchanged. Picking and `fit` stay in board coordinates.

use super::*;
use egui::{Pos2, Sense};
use pcbcraft_io::{BoardMesh, MeshLayers, ModelStatus, PartKind, board_mesh_with_dir};
use std::path::Path;

mod model_cache;
mod raster;
mod scene;
use model_cache::ModelCache;

type V = [f64; 3];

const FOV_TAN: f64 = 0.3057; // tan(17 degrees): a 34 degree vertical view
const NEAR: f64 = 0.01;
/// The default angle: isometric from the front-left, a little above the board.
const FIT_YAW: f64 = -3.0 * std::f64::consts::FRAC_PI_4;
const FIT_PITCH: f64 = 0.62;

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: V) -> V {
    let n = dot(a, a).sqrt();
    if n < 1e-12 {
        [0.0, 0.0, 1.0]
    } else {
        [a[0] / n, a[1] / n, a[2] / n]
    }
}

/// The camera orbits `target` at `dist`, looking at it from `yaw`/`pitch`.
#[derive(Clone, Debug)]
pub(crate) struct View3d {
    pub yaw: f64,
    pub pitch: f64,
    pub dist: f64,
    pub target: V,
    mesh: Option<(u64, BoardMesh)>,
    /// Model files read off the UI thread; see `board3d/model_cache.rs`.
    models: ModelCache,
    /// How many finished loads the current mesh already includes.
    model_gen: u64,
    /// Per part: did its model file load, or why did the box stay.
    notes: std::collections::BTreeMap<Id, ModelStatus>,
    error: Option<String>,
    /// Whether the list of parts without a model file is open.
    pub(crate) notes_open: bool,
    /// Whether part marking text is drawn on the top of bodies.
    pub(crate) show_marking: bool,
    /// Whether the current mesh was built with part marking.
    mesh_marking: bool,
    /// Set by the Enclosure toggle; the app runs `board.enclosure.set_view` with it.
    pub(crate) enclosure_visible_request: Option<bool>,
    /// Where the viewport was painted last frame, so tests and picking agree.
    pub rect: Rect,
    /// The last rendered picture and what it was made from.
    frame: Option<Held>,
    /// An angle a capture asked for; applied once the first fit has run.
    pub(crate) start_angle: Option<(f64, f64)>,
    /// Keep the camera when the mesh is rebuilt after an edit, instead of fitting it again.
    pub keep_camera: bool,
}

/// A rendered picture with its key; `TextureHandle` has no `Debug`.
#[derive(Clone)]
struct Held(FrameKey, egui::TextureHandle);
impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Held").field(&self.0).finish()
    }
}

/// Everything the picture depends on; equal keys mean the image can be reused.
#[derive(Clone, Debug, PartialEq)]
struct FrameKey {
    revision: u64,
    model_gen: u64,
    camera: [f64; 6],
    size: [usize; 2],
    ss: usize,
    selected: Option<Id>,
    gold: bool,
    mask: [u8; 3],
    silk: [u8; 3],
    marking: bool,
}
impl View3d {
    /// A view whose converted models are cached below the session's settings
    /// folder; with no folder the cache stays in memory.
    pub(crate) fn for_config(config: &pcbcraft_engine::user_config::UserConfig) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut view = Self::default();
            if let Some(folder) = config.folder() {
                view.models = ModelCache::with_disk_dir(Some(folder.join("models")));
            }
            view
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = config;
            Self::default()
        }
    }
}

impl Default for View3d {
    fn default() -> Self {
        Self {
            yaw: FIT_YAW,
            pitch: FIT_PITCH,
            dist: 100.0,
            target: [0.0; 3],
            mesh: None,
            models: ModelCache::memory_only(),
            model_gen: 0,
            notes: Default::default(),
            error: None,
            notes_open: false,
            show_marking: true,
            mesh_marking: true,
            enclosure_visible_request: None,
            rect: Rect::NOTHING,
            frame: None,
            start_angle: None,
            keep_camera: false,
        }
    }
}

pub(crate) struct Basis {
    eye: V,
    fwd: V,
    right: V,
    up: V,
}

/// Fixed camera for benchmarks and tests outside the tab.
pub struct BenchBasis(Basis);

impl BenchBasis {
    /// The fit view angles around `target` at `dist`.
    pub fn isometric(target: V, dist: f64) -> Self {
        let view = View3d {
            yaw: FIT_YAW,
            pitch: FIT_PITCH,
            dist,
            target,
            ..View3d::default()
        };
        Self(view.basis())
    }
    pub(crate) fn inner(&self) -> &Basis {
        &self.0
    }
}

/// Headless render entry for performance tests.
pub fn bench_render(mesh: &BoardMesh, basis: &BenchBasis, w: usize, h: usize) -> egui::ColorImage {
    raster::render(
        mesh,
        basis.inner(),
        w,
        h,
        &raster::Look {
            gold: false,
            selected: None,
            ss: 2,
            mask: raster::MASK_SRGB,
            silk: raster::SILK_SRGB,
        },
    )
}

impl View3d {
    fn basis(&self) -> Basis {
        let (cp, sp) = (self.pitch.cos(), self.pitch.sin());
        let dir = [cp * self.yaw.cos(), cp * self.yaw.sin(), sp];
        let at = self.target;
        let eye = [
            at[0] + dir[0] * self.dist,
            at[1] + dir[1] * self.dist,
            at[2] + dir[2] * self.dist,
        ];
        let fwd = unit([-dir[0], -dir[1], -dir[2]]);
        let right = unit(cross(fwd, [0.0, 0.0, 1.0]));
        let up = cross(right, fwd);
        Basis {
            eye,
            fwd,
            right,
            up,
        }
    }
    fn scale(rect: Rect) -> f64 {
        f64::from(rect.height()) / 2.0 / FOV_TAN
    }
    /// Screen position and view depth of a board-space point.
    #[cfg(test)]
    pub(crate) fn project_point(&self, rect: Rect, p: V) -> Option<(Pos2, f64)> {
        self.project_with(&self.basis(), rect, p)
    }
    #[cfg(test)]
    fn project_with(&self, b: &Basis, rect: Rect, p: V) -> Option<(Pos2, f64)> {
        let rel = sub(p, b.eye);
        let z = dot(rel, b.fwd);
        if z <= NEAR {
            return None;
        }
        let s = Self::scale(rect);
        let c = rect.center();
        Some((
            Pos2::new(
                c.x + (dot(rel, b.right) / z * s) as f32,
                c.y - (dot(rel, b.up) / z * s) as f32,
            ),
            z,
        ))
    }
    /// The ray under a screen position: origin and unit direction.
    pub(crate) fn ray(&self, rect: Rect, pos: Pos2) -> (V, V) {
        let b = self.basis();
        let s = Self::scale(rect);
        let c = rect.center();
        let x = f64::from(pos.x - c.x) / s;
        let y = -f64::from(pos.y - c.y) / s;
        let d = [
            b.fwd[0] + b.right[0] * x + b.up[0] * y,
            b.fwd[1] + b.right[1] * x + b.up[1] * y,
            b.fwd[2] + b.right[2] * x + b.up[2] * y,
        ];
        (b.eye, unit(d))
    }
    /// The nearest part with an owner under `pos`: its component and distance.
    pub(crate) fn pick(&self, rect: Rect, pos: Pos2) -> Option<(Id, f64)> {
        let (mesh, _) = self.mesh.as_ref().map(|(_, m)| (m, ()))?;
        let (o, d) = self.ray(rect, pos);
        let mut best: Option<(Id, f64)> = None;
        for part in &mesh.parts {
            let Some(id) = part.component else { continue };
            if let (Some(proto), Some(m)) = (&part.prototype, &part.instance) {
                for tri in proto.indices.as_chunks::<3>().0.iter() {
                    let (Some(a), Some(b), Some(c)) = (
                        proto.positions.get(tri[0] as usize),
                        proto.positions.get(tri[1] as usize),
                        proto.positions.get(tri[2] as usize),
                    ) else {
                        continue;
                    };
                    let a = pcbcraft_io::apply_matrix(m, *a);
                    let b = pcbcraft_io::apply_matrix(m, *b);
                    let c = pcbcraft_io::apply_matrix(m, *c);
                    if let Some(t) = ray_triangle(o, d, a, b, c)
                        && best.is_none_or(|(_, bt)| t < bt)
                    {
                        best = Some((id, t));
                    }
                }
                continue;
            }
            for tri in part.indices.as_chunks::<3>().0.iter() {
                let (Some(a), Some(b), Some(c)) = (
                    part.positions.get(tri[0] as usize),
                    part.positions.get(tri[1] as usize),
                    part.positions.get(tri[2] as usize),
                ) else {
                    continue;
                };
                if let Some(t) = ray_triangle(o, d, *a, *b, *c)
                    && best.is_none_or(|(_, bt)| t < bt)
                {
                    best = Some((id, t));
                }
            }
        }
        best
    }
    /// The picture the view would rest on at this size, for tests that read colours.
    #[cfg(test)]
    pub(crate) fn still_picture(&self, w: usize, h: usize) -> Option<egui::ColorImage> {
        let (_, mesh) = self.mesh.as_ref()?;
        let look = raster::Look {
            gold: true,
            selected: None,
            ss: 1,
            mask: raster::MASK_SRGB,
            silk: raster::SILK_SRGB,
        };
        Some(raster::render(mesh, &self.basis(), w, h, &look))
    }
    /// Why the mesh could not be built, if it could not.
    pub(crate) fn build_error(&self) -> Option<String> {
        self.error.clone()
    }
    /// Record a part whose model file was not found, as a load would.
    #[cfg(test)]
    pub(crate) fn note_failed(&mut self, id: Id, why: &str) {
        self.notes.insert(id, ModelStatus::Failed(why.into()));
    }
    /// How the model file of this part loaded, when it names one.
    pub(crate) fn model_status(&self, id: Id) -> Option<ModelStatus> {
        self.notes.get(&id).cloned()
    }
    /// Triangles in this part's body.
    #[cfg(test)]
    pub(crate) fn body_triangles(&self, id: Id) -> Option<usize> {
        let (_, mesh) = self.mesh.as_ref()?;
        mesh.parts
            .iter()
            .find(|p| p.kind == PartKind::Body && p.component == Some(id))
            .map(|p| {
                p.prototype
                    .as_ref()
                    .map(|proto| proto.indices.len() / 3)
                    .unwrap_or_else(|| p.triangle_count())
            })
    }
    /// The box around this part's body in board millimetres.
    pub(crate) fn body_bounds(&self, id: Id) -> Option<(V, V)> {
        let (_, mesh) = self.mesh.as_ref()?;
        mesh.parts
            .iter()
            .find(|p| p.kind == PartKind::Body && p.component == Some(id))
            .and_then(|p| p.bounds())
    }
    /// Triangles that print marking on this part's body.
    #[cfg(test)]
    pub(crate) fn marking_triangles(&self, id: Id) -> Option<usize> {
        let (_, mesh) = self.mesh.as_ref()?;
        mesh.parts
            .iter()
            .find(|p| p.kind == PartKind::Body && p.component == Some(id))
            .and_then(|p| p.prototype.as_ref())
            .map(|proto| {
                proto
                    .materials
                    .iter()
                    .filter(|m| **m == pcbcraft_io::MaterialClass::Marking)
                    .count()
            })
    }
    /// How many parts of the built mesh carry this family word.
    #[cfg(test)]
    pub(crate) fn part_count_in_family(&self, family: &str) -> usize {
        self.mesh.as_ref().map_or(0, |(_, m)| {
            m.parts
                .iter()
                .filter(|p| p.family.as_deref() == Some(family))
                .count()
        })
    }
    /// How many vertices the board slab holds; each cut hole adds a wall.
    #[cfg(test)]
    pub(crate) fn board_slab_vertex_count(&self) -> usize {
        self.mesh.as_ref().map_or(0, |(_, m)| {
            m.parts
                .iter()
                .filter(|p| p.kind == PartKind::Board)
                .map(|p| p.positions.len())
                .sum()
        })
    }
    /// The family word the parts list shows after the reference.
    #[cfg(test)]
    pub(crate) fn body_family(&self, id: Id) -> Option<String> {
        let (_, mesh) = self.mesh.as_ref()?;
        mesh.parts
            .iter()
            .find(|p| p.kind == PartKind::Body && p.component == Some(id))
            .map(|p| p.family.clone().unwrap_or_else(|| "box".into()))
    }
    pub(crate) fn fit(&mut self) {
        if let Some((lo, hi)) = self.mesh.as_ref().and_then(|(_, m)| m.bounds()) {
            self.target = [
                (lo[0] + hi[0]) / 2.0,
                (lo[1] + hi[1]) / 2.0,
                (lo[2] + hi[2]) / 2.0,
            ];
            let diag = dot(sub(hi, lo), sub(hi, lo)).sqrt().max(1.0);
            self.dist = diag * 1.45;
        }
        self.yaw = FIT_YAW;
        self.pitch = FIT_PITCH;
    }
    /// Rebuild the mesh when the design changed or a model file finished
    /// loading. Model files are only asked for here, never waited on.
    fn refresh(&mut self, env: &mut Env<'_>) {
        let project = env.project;
        let revision = env.revision;
        let generation = self.models.generation();
        let same_design = self.mesh.as_ref().is_some_and(|(r, _)| *r == revision);
        if same_design && self.model_gen == generation && self.mesh_marking == self.show_marking {
            return;
        }
        let had_mesh = self.mesh.is_some();
        let layers = MeshLayers {
            marking: self.show_marking,
            ..MeshLayers::default()
        };
        match board_mesh_with_dir(project, layers, env.design_dir) {
            Ok(mut mesh) => {
                self.mesh_marking = self.show_marking;
                if let Some(enc) = &project.board.enclosure
                    && let Err(why) =
                        pcbcraft_io::append_enclosure_parts(&mut mesh.parts, project, enc)
                    && let Some(message) = env.message.as_deref_mut()
                {
                    *message = t!("board.board3d.enclosure_failed", e = why);
                }
                self.error = None;
                self.model_gen = generation;
                let models = self.models.clone();
                self.notes = pcbcraft_io::with_models(&mut mesh, |p| {
                    models.lookup(&p.path, p.cad_part.as_deref())
                })
                .into_iter()
                .collect();
                if let Some(message) = env.message.as_deref_mut() {
                    for line in self.models.drain_failure_messages() {
                        *message = line;
                    }
                }
                self.mesh = Some((revision, mesh));
                if !same_design && !(self.keep_camera && had_mesh) {
                    self.fit();
                    if let Some((yaw, pitch)) = self.start_angle.take() {
                        self.yaw = yaw;
                        self.pitch = pitch;
                    }
                }
            }
            Err(e) => {
                self.mesh = None;
                self.error = Some(e);
            }
        }
    }
    /// Orbit by a pointer drag in screen points.
    pub(crate) fn orbit(&mut self, dx: f64, dy: f64) {
        self.yaw -= dx * 0.01;
        self.pitch = (self.pitch + dy * 0.01).clamp(-1.5, 1.5);
    }
    fn pan(&mut self, dx: f64, dy: f64, rect: Rect) {
        let b = self.basis();
        let k = self.dist * FOV_TAN * 2.0 / f64::from(rect.height()).max(1.0);
        let moved = [
            (-b.right[0] * dx + b.up[0] * dy) * k,
            (-b.right[1] * dx + b.up[1] * dy) * k,
            (-b.right[2] * dx + b.up[2] * dy) * k,
        ];
        for (t, m) in self.target.iter_mut().zip(moved) {
            *t += m;
        }
    }
    fn zoom(&mut self, scroll: f64) {
        self.dist = (self.dist * (-scroll * 0.002).exp()).clamp(1.0, 5000.0);
    }
}

/// Moller-Trumbore, both faces. Returns the distance along `d`.
fn ray_triangle(o: V, d: V, a: V, b: V, c: V) -> Option<f64> {
    let e1 = sub(b, a);
    let e2 = sub(c, a);
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let t0 = sub(o, a);
    let u = dot(t0, p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(t0, e1);
    let v = dot(d, q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = dot(e2, q) * inv;
    (t > NEAR).then_some(t)
}

/// What the tab needs from the app, so this module owns no app state.
pub(crate) struct Env<'a> {
    pub project: &'a Project,
    pub revision: u64,
    pub selected: Option<Id>,
    pub bg: Color32,
    pub muted: Color32,
    /// The folder of the open design file, used to resolve relative model paths.
    pub design_dir: Option<&'a Path>,
    /// Where the status line sentence goes when a model file fails to load.
    pub message: Option<&'a mut String>,
}

/// A colour the project names in its notes (`mask_colour`, `silk_colour`): a
/// common colour word or a hex code; anything else keeps the default.
fn project_colour(project: &Project, key: &str, default: [u8; 3]) -> [u8; 3] {
    let Some(text) = project.meta.get(key) else {
        return default;
    };
    let word = text.trim().to_ascii_lowercase();
    let hex = word.trim_start_matches('#');
    if hex.len() == 6
        && let Ok(v) = u32::from_str_radix(hex, 16)
    {
        return [(v >> 16) as u8, (v >> 8) as u8, v as u8];
    }
    match word.as_str() {
        "green" => default,
        "red" => [150, 24, 28],
        "blue" => [22, 58, 132],
        "black" | "matte black" => [26, 27, 30],
        "white" => [226, 228, 224],
        "yellow" => [214, 176, 34],
        "purple" => [74, 34, 110],
        _ => default,
    }
}

/// Largest side of the rendered picture in pixels; 2048 is the smallest texture limit in use.
const MAX_PICTURE_SIDE: usize = 2048;

/// Render the mesh for the current camera, reusing the last picture while
/// nothing it depends on has changed.
///
/// Why: the software renderer is far cheaper than a frame, but a still board
/// should cost nothing; while the camera moves it draws at one sample per
/// pixel, and once it rests it redraws at two by two.
///
/// # Rules
/// - Returns none until a mesh exists or while the viewport is too small.
/// - Never asks for a texture side above `MAX_PICTURE_SIDE`.
fn picture(
    view: &mut View3d,
    ctx: &egui::Context,
    rect: Rect,
    env: &Env<'_>,
    moving: bool,
) -> Option<egui::TextureId> {
    let revision = view.mesh.as_ref().map(|(r, _)| *r)?;
    let ppp = ctx.pixels_per_point().clamp(1.0, 3.0);
    // The picture is stretched over the viewport, so a tall or wide panel never needs a texture
    // larger than the smallest side every graphics device accepts.
    let size = [
        ((rect.width() * ppp).round() as usize).min(MAX_PICTURE_SIDE),
        ((rect.height() * ppp).round() as usize).min(MAX_PICTURE_SIDE),
    ];
    if size[0] < 8 || size[1] < 8 {
        return None;
    }
    let gold = {
        let f = env.project.board.finish.to_ascii_uppercase();
        f.contains("ENIG") || f.contains("GOLD")
    };
    let mask = project_colour(env.project, "mask_colour", raster::MASK_SRGB);
    let silk = project_colour(env.project, "silk_colour", raster::SILK_SRGB);
    let key = FrameKey {
        revision,
        model_gen: view.model_gen,
        camera: [
            view.yaw,
            view.pitch,
            view.dist,
            view.target[0],
            view.target[1],
            view.target[2],
        ],
        size,
        ss: if moving { 1 } else { 2 },
        selected: env.selected,
        gold,
        mask,
        silk,
        marking: view.mesh_marking,
    };
    if let Some(Held(held, tex)) = &view.frame
        && *held == key
    {
        return Some(tex.id());
    }
    let (_, mesh) = view.mesh.as_ref()?;
    let image = raster::render(
        mesh,
        &view.basis(),
        size[0],
        size[1],
        &raster::Look {
            gold,
            selected: env.selected,
            ss: key.ss,
            mask,
            silk,
        },
    );
    let tex = match view.frame.take() {
        Some(Held(_, mut tex)) => {
            tex.set(image, egui::TextureOptions::LINEAR);
            tex
        }
        None => ctx.load_texture("board3d", image, egui::TextureOptions::LINEAR),
    };
    let id = tex.id();
    view.frame = Some(Held(key, tex));
    Some(id)
}

/// Draw the tab. Returns a component the person picked, by click in the
/// viewport or by choosing a row in the parts list.
pub(crate) fn show(view: &mut View3d, ui: &mut egui::Ui, env: &mut Env<'_>) -> Option<Id> {
    view.refresh(env);
    let mut picked = None;
    // Parts are listed in the Layers tree; here only a model that did not load
    // needs saying, with the reason, so a kept box is never a mystery.
    let mut kept: Vec<String> = view
        .notes
        .iter()
        .filter_map(|(id, status)| match status {
            ModelStatus::Failed(why) => {
                let name = env
                    .project
                    .component(*id)
                    .map_or_else(|| format!("#{id}"), |c| c.reference.clone());
                Some(format!("Box kept. {name}: {why}"))
            }
            _ => None,
        })
        .collect();
    kept.sort();
    let loading = view.models.pending() > 0;
    if loading {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
    }

    // The enclosure layer row shows only while the board carries an enclosure.
    // The visibility is a project property, so the toggle asks the app to run
    // the engine command instead of writing the project here.
    if let Some(enc) = &env.project.board.enclosure {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(12.0);
            let mut visible = enc.visible;
            if ui
                .checkbox(&mut visible, t!("board.board3d.enclosure_layer"))
                .on_hover_text(t!("board.board3d.enclosure_layer.tip"))
                .changed()
            {
                view.enclosure_visible_request = Some(visible);
            }
        });
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(t!("board.board3d.drag_to_turn_the_board"))
                .font(crate::fonts::Role::Caption.font())
                .color(env.muted),
        );
    });
    if let Some(e) = &view.error {
        ui.label(t!("board.board3d.the_3d_view_could_not", e = e));
    }
    // A few notes read inline; many collapse into the footer line, with the
    // full list in a scrollable window on demand, so they never push the
    // board out of view.
    if kept.len() <= 3 {
        for note in &kept {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(note)
                        .font(crate::fonts::Role::Caption.font())
                        .color(env.muted),
                )
                .wrap(),
            );
        }
    }
    let size = ui.available_size_before_wrap();
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(size.x.max(120.0), (size.y - 28.0).max(120.0)),
        Sense::click_and_drag(),
    );
    view.rect = rect;
    let response = response.on_hover_text(t!("board.board3d.3d_board_drag_to_turn.tip"));
    let (shift, secondary, scroll) = ui.input(|i| {
        (
            crate::tool_modifiers::Held::new(i.modifiers, crate::tool_modifiers::Platform::host())
                .shift,
            i.pointer.button_down(egui::PointerButton::Secondary)
                || i.pointer.button_down(egui::PointerButton::Middle),
            i.smooth_scroll_delta.y,
        )
    });
    if response.dragged() {
        let d = response.drag_delta();
        if shift || secondary {
            view.pan(f64::from(d.x), f64::from(d.y), rect);
        } else {
            view.orbit(f64::from(d.x), f64::from(d.y));
        }
    }
    if response.hovered() && scroll != 0.0 {
        view.zoom(f64::from(scroll));
    }
    if response.clicked()
        && let Some(pos) = response.interact_pointer_pos()
        && let Some((id, _)) = view.pick(rect, pos)
    {
        picked = Some(id);
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, env.bg);
    let moving = response.dragged() || (response.hovered() && scroll != 0.0);
    if moving {
        ui.ctx().request_repaint();
    }
    if let Some(texture) = picture(view, ui.ctx(), rect, env, moving) {
        painter.image(
            texture,
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(if loading {
                t!("board.board3d.loading_models_note")
            } else {
                t!("board.board3d.part_bodies_are_default_boxes")
            })
            .font(crate::fonts::Role::Caption.font())
            .color(env.muted),
        );
        // What the mesh builder had to leave out, such as holes it could not cut.
        for line in view.mesh.iter().flat_map(|(_, mesh)| &mesh.warnings) {
            ui.label(
                egui::RichText::new(format!("· {line}"))
                    .font(crate::fonts::Role::Caption.font())
                    .color(env.muted),
            );
        }
        if kept.len() > 3 {
            ui.label(
                egui::RichText::new(format!(
                    "· {}",
                    t!("board.board3d.models_missing", n = kept.len())
                ))
                .font(crate::fonts::Role::Caption.font())
                .color(env.muted),
            );
            let label = if view.notes_open {
                t!("board.board3d.models_hide")
            } else {
                t!("board.board3d.models_show")
            };
            if ui
                .small_button(label)
                .on_hover_text(t!("board.board3d.models_show.tip"))
                .clicked()
            {
                view.notes_open = !view.notes_open;
            }
        }
    });
    if kept.len() > 3 && view.notes_open {
        let mut open = true;
        egui::Window::new(t!("board.board3d.models_missing", n = kept.len()))
            .id(egui::Id::new("board3d_missing_models"))
            .open(&mut open)
            .anchor(egui::Align2::RIGHT_BOTTOM, [-12.0, -40.0])
            .default_width(360.0)
            .show(ui.ctx(), |ui| {
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .show(ui, |ui| {
                        for note in &kept {
                            ui.label(
                                egui::RichText::new(note)
                                    .font(crate::fonts::Role::Caption.font())
                                    .color(env.muted),
                            );
                        }
                    });
            });
        if !open {
            view.notes_open = false;
        }
    }
    picked
}

/// Draw only the 3D viewport, sized `size`: the same mesh, camera and painter as the 3D
/// tab, without its parts list. The Library tab uses it to show one part on a small board.
///
/// # Rules
/// - Drag turns, shift or right drag pans, the wheel zooms, as in the tab.
/// - Model files load on the shared worker; the viewport never waits for them.
///
/// # Dependencies
/// - crates/ui-egui/src/board3d.rs (`show` shares `refresh`, `picture` and the camera with it)
///
/// # Do not
/// - Pick or select here; a one-part view has nothing to pick.
pub(crate) fn viewport(view: &mut View3d, ui: &mut egui::Ui, env: &mut Env<'_>, size: egui::Vec2) {
    view.refresh(env);
    if view.models.pending() > 0 {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
    }
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    view.rect = rect;
    let response = response.on_hover_text(t!("board.board3d.3d_board_drag_to_turn.tip"));
    let (shift, secondary, scroll) = ui.input(|i| {
        (
            crate::tool_modifiers::Held::new(i.modifiers, crate::tool_modifiers::Platform::host())
                .shift,
            i.pointer.button_down(egui::PointerButton::Secondary)
                || i.pointer.button_down(egui::PointerButton::Middle),
            i.smooth_scroll_delta.y,
        )
    });
    if response.dragged() {
        let d = response.drag_delta();
        if shift || secondary {
            view.pan(f64::from(d.x), f64::from(d.y), rect);
        } else {
            view.orbit(f64::from(d.x), f64::from(d.y));
        }
    }
    if response.hovered() && scroll != 0.0 {
        view.zoom(f64::from(scroll));
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, env.bg);
    let moving = response.dragged() || (response.hovered() && scroll != 0.0);
    if moving {
        ui.ctx().request_repaint();
    }
    if let Some(texture) = picture(view, ui.ctx(), rect, env, moving) {
        painter.image(
            texture,
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
}

/// The board-space z of the outward top copper surface in a mesh.
#[cfg(test)]
pub(crate) fn copper_top_surface_z(mesh: &BoardMesh) -> Result<f64, String> {
    mesh.parts
        .iter()
        .find(|p| p.kind == PartKind::CopperTop)
        .and_then(|p| p.bounds())
        .map(|(_, hi)| hi[2])
        .ok_or_else(|| "top copper mesh missing".into())
}

#[cfg(test)]
pub(crate) fn raster_probe_pixels(rect: Rect, max_side: usize) -> (usize, usize) {
    let rw = rect.width().max(1.0);
    let rh = rect.height().max(1.0);
    let scale = max_side as f32 / rw.max(rh);
    (
        ((rw * scale).round() as usize).clamp(1, max_side),
        ((rh * scale).round() as usize).clamp(1, max_side),
    )
}

/// Map a screen position in the 3D pane to raster pixels from the same probe size.
#[cfg(test)]
fn screen_to_raster_pixel(rect: Rect, w: usize, h: usize, at: Pos2) -> (usize, usize) {
    let rh = rect.height().max(1.0);
    let c = rect.center();
    let h_scale = h as f32 / rh;
    let x0 = (w as f32 / 2.0 + (at.x - c.x) * h_scale)
        .round()
        .clamp(0.0, w as f32 - 1.0) as usize;
    let y0 = (h as f32 / 2.0 + (at.y - c.y) * h_scale)
        .round()
        .clamp(0.0, h as f32 - 1.0) as usize;
    (x0, y0)
}

#[cfg(test)]
pub(crate) fn pad_halo_half_extents(
    view: &View3d,
    rect: Rect,
    image_w: usize,
    image_h: usize,
    center: V,
    pad_half_w: f64,
    pad_half_h: f64,
) -> Result<(usize, usize), String> {
    let rh = rect.height().max(1.0);
    let c = rect.center();
    let h_scale = image_h as f64 / f64::from(rh);
    let to_image = |p: Pos2| -> (f64, f64) {
        (
            image_w as f64 / 2.0 + f64::from(p.x - c.x) * h_scale,
            image_h as f64 / 2.0 + f64::from(p.y - c.y) * h_scale,
        )
    };
    let (center_screen, _) = view
        .project_point(rect, center)
        .ok_or("pad center should project")?;
    let (icx, icy) = to_image(center_screen);
    let [cx, cy, cz] = center;
    let corners = [
        [cx - pad_half_w, cy - pad_half_h, cz],
        [cx + pad_half_w, cy - pad_half_h, cz],
        [cx - pad_half_w, cy + pad_half_h, cz],
        [cx + pad_half_w, cy + pad_half_h, cz],
    ];
    let mut max_dx = 0.0f64;
    let mut max_dy = 0.0f64;
    for corner in corners {
        let (screen, _) = view
            .project_point(rect, corner)
            .ok_or("pad corner should project")?;
        let (ix, iy) = to_image(screen);
        max_dx = max_dx.max((ix - icx).abs());
        max_dy = max_dy.max((iy - icy).abs());
    }
    Ok((
        max_dx.ceil().max(1.0) as usize,
        max_dy.ceil().max(1.0) as usize,
    ))
}

#[cfg(test)]
const COPPER_DIFF_CHANNEL_DELTA: i16 = 40;

#[cfg(test)]
fn copper_diff_probe_look() -> raster::Look {
    raster::Look {
        gold: false,
        selected: None,
        ss: 2,
        mask: raster::MASK_SRGB,
        silk: raster::SILK_SRGB,
    }
}

#[cfg(test)]
fn mesh_for_copper_diff_probe(mesh: &BoardMesh, with_top_copper: bool) -> BoardMesh {
    let mut filtered = mesh.clone();
    filtered.parts.retain(|part| {
        if matches!(
            part.kind,
            PartKind::Body
                | PartKind::Lead
                | PartKind::MaskTop
                | PartKind::MaskBottom
                | PartKind::SilkTop
                | PartKind::SilkBottom
        ) {
            return false;
        }
        !(part.kind == PartKind::CopperTop && !with_top_copper)
    });
    filtered
}

#[cfg(test)]
fn copper_diff_probe_images(
    view: &View3d,
    mesh: &BoardMesh,
    rect: Rect,
) -> (usize, usize, egui::ColorImage, egui::ColorImage) {
    let max_side = 400usize;
    let (w, h) = raster_probe_pixels(rect, max_side);
    let basis = view.basis();
    let with_copper = mesh_for_copper_diff_probe(mesh, true);
    let without_top_copper = mesh_for_copper_diff_probe(mesh, false);
    let look = copper_diff_probe_look();
    let lit = raster::render(&with_copper, &basis, w, h, &look);
    let bare = raster::render(&without_top_copper, &basis, w, h, &look);
    (w, h, lit, bare)
}

#[cfg(test)]
fn count_tin_copper_pixels_in_image(
    image: &egui::ColorImage,
    rect: Rect,
    w: usize,
    h: usize,
    at: Pos2,
    half_dx: usize,
    half_dy: usize,
) -> usize {
    let (x0, y0) = screen_to_raster_pixel(rect, w, h, at);
    let mut count = 0usize;
    let half_dx = half_dx.min(w);
    let half_dy = half_dy.min(h);
    for dy in -(half_dy as i32)..=(half_dy as i32) {
        for dx in -(half_dx as i32)..=(half_dx as i32) {
            let x = x0 as i32 + dx;
            let y = y0 as i32 + dy;
            if x < 0 || y < 0 || x as usize >= w || y as usize >= h {
                continue;
            }
            let [r, g, b, a] = image[(x as usize, y as usize)].to_srgba_unmultiplied();
            if raster::pixel_reads_as_tin_copper(r, g, b, a) {
                count += 1;
            }
        }
    }
    count
}

#[cfg(test)]
fn count_copper_diff_pixels(
    rect: Rect,
    w: usize,
    h: usize,
    lit: &egui::ColorImage,
    bare: &egui::ColorImage,
    at: Pos2,
    half_dx: usize,
    half_dy: usize,
) -> usize {
    let (x0, y0) = screen_to_raster_pixel(rect, w, h, at);
    let mut count = 0usize;
    let half_dx = half_dx.min(w);
    let half_dy = half_dy.min(h);
    for dy in -(half_dy as i32)..=(half_dy as i32) {
        for dx in -(half_dx as i32)..=(half_dx as i32) {
            let x = x0 as i32 + dx;
            let y = y0 as i32 + dy;
            if x < 0 || y < 0 || x as usize >= w || y as usize >= h {
                continue;
            }
            let [lr, lg, lb, _] = lit[(x as usize, y as usize)].to_srgba_unmultiplied();
            let [br, bg, bb, _] = bare[(x as usize, y as usize)].to_srgba_unmultiplied();
            if i16::from(lr).abs_diff(i16::from(br)) > COPPER_DIFF_CHANNEL_DELTA
                || i16::from(lg).abs_diff(i16::from(bg)) > COPPER_DIFF_CHANNEL_DELTA
                || i16::from(lb).abs_diff(i16::from(bb)) > COPPER_DIFF_CHANNEL_DELTA
            {
                count += 1;
            }
        }
    }
    count
}

/// Count pixels where top copper changes the lit picture inside a screen window.
#[cfg(test)]
pub(crate) fn copper_halo_pixels(
    view: &View3d,
    mesh: &BoardMesh,
    rect: Rect,
    at: Pos2,
    half_dx: usize,
    half_dy: usize,
) -> usize {
    let (w, h, lit, _) = copper_diff_probe_images(view, mesh, rect);
    count_tin_copper_pixels_in_image(&lit, rect, w, h, at, half_dx, half_dy)
}

/// Pin-one layout probes on the software 3D top view using a copper difference render.
#[cfg(test)]
pub(crate) fn assert_skewed_pad_copper_halos_on_top_view(
    view: &View3d,
    mesh: &BoardMesh,
    rect: Rect,
    one: pcbcraft_geom::Point,
    two: pcbcraft_geom::Point,
    copper_z: f64,
) -> Result<(), String> {
    let (image_w, image_h) = raster_probe_pixels(rect, 400);
    let (w, h, lit, bare) = copper_diff_probe_images(view, mesh, rect);
    let tin_at = |board: V, half_mm: f64| -> Result<usize, String> {
        let (screen, _) = view
            .project_point(rect, board)
            .ok_or("pad sample point should project in the top view")?;
        let (half_dx, half_dy) =
            pad_halo_half_extents(view, rect, image_w, image_h, board, half_mm, half_mm)?;
        Ok(count_tin_copper_pixels_in_image(
            &lit, rect, w, h, screen, half_dx, half_dy,
        ))
    };
    let diff_at = |board: V, half_mm: f64| -> Result<usize, String> {
        let (screen, _) = view
            .project_point(rect, board)
            .ok_or("pad sample point should project in the top view")?;
        let (half_dx, half_dy) =
            pad_halo_half_extents(view, rect, image_w, image_h, board, half_mm, half_mm)?;
        Ok(count_copper_diff_pixels(
            rect, w, h, &lit, &bare, screen, half_dx, half_dy,
        ))
    };
    let center_one = [one.x, one.y, copper_z];
    let center_two = [two.x, two.y, copper_z];
    let (half_one_x, half_one_y) =
        pad_halo_half_extents(view, rect, image_w, image_h, center_one, 1.0, 1.0)?;
    let (half_two_x, half_two_y) =
        pad_halo_half_extents(view, rect, image_w, image_h, center_two, 1.0, 1.0)?;
    let (s1, _) = view
        .project_point(rect, center_one)
        .ok_or("pad 1 should project in the top view")?;
    let (s2, _) = view
        .project_point(rect, center_two)
        .ok_or("pad 2 should project in the top view")?;
    let halo_one = count_tin_copper_pixels_in_image(&lit, rect, w, h, s1, half_one_x, half_one_y);
    let halo_two = count_tin_copper_pixels_in_image(&lit, rect, w, h, s2, half_two_x, half_two_y);
    assert!(
        halo_one > 0 && halo_two > halo_one * 2,
        "exposed top copper under pad 2 should cover more pixels than pad 1: {halo_one} vs {halo_two}"
    );
    let centre_one = tin_at(center_one, 0.2)?;
    let centre_two = tin_at(center_two, 0.2)?;
    assert!(
        centre_one > 0 && centre_two > 0,
        "each pad centre should show exposed top copper: {centre_one} vs {centre_two}"
    );
    let empty_one = diff_at([one.x, two.y, copper_z], 0.2)?;
    let empty_two = diff_at([two.x, one.y, copper_z], 0.2)?;
    assert!(
        empty_one == 0 && empty_two == 0,
        "empty board corners should not show top copper: {empty_one} vs {empty_two}"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcbcraft_geom::Point;
    use pcbcraft_io::PartKind;

    #[test]
    fn top_view_keeps_pad_one_north_west_of_pad_two_on_screen() -> Result<(), String> {
        use pcbcraft_doc::LibraryFootprint;
        use pcbcraft_library::read_footprint;
        use std::f64::consts::FRAC_PI_2;
        const SKEWED: &str = "(footprint \"Skewed\" (layer \"F.Cu\") \
            (pad \"1\" smd rect (at -2 -1) (size 1 1) (layers \"F.Cu\" \"F.Paste\" \"F.Mask\")) \
            (pad \"2\" smd rect (at 2 1) (size 2 2) (layers \"F.Cu\" \"F.Paste\" \"F.Mask\")))";
        let mut session = pcbcraft_engine::Session::sample().map_err(|e| e.to_string())?;
        let definition = read_footprint(SKEWED).map_err(|e| e.to_string())?;
        let part = session
            .project
            .components
            .iter_mut()
            .find(|c| c.reference == "R1")
            .ok_or("no R1")?;
        part.library_footprint = Some(LibraryFootprint {
            library: "project".into(),
            definition,
        });
        session
            .execute("board.sync", serde_json::json!({}), None)
            .map_err(|e| e.to_string())?;
        let project = session.project;
        let fp = project.footprint(11).ok_or("no footprint")?;
        let one = fp.pad_position("1").ok_or("no pad 1")?;
        let two = fp.pad_position("2").ok_or("no pad 2")?;
        let mesh = pcbcraft_io::board_mesh(&project, pcbcraft_io::MeshLayers::default())?;
        let mut view = View3d {
            mesh: Some((1, mesh)),
            ..View3d::default()
        };
        view.fit();
        view.yaw = -FRAC_PI_2;
        view.pitch = 1.5;
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let mesh = view.mesh.as_ref().map(|(_, m)| m).ok_or("mesh missing")?;
        let copper = mesh
            .parts
            .iter()
            .find(|p| p.kind == PartKind::CopperTop)
            .ok_or("no top copper mesh")?;
        let copper_centroid = |target: Point| -> Result<Point, String> {
            let mut sum = [0.0, 0.0];
            let mut n = 0usize;
            for pos in &copper.positions {
                let dx = pos[0] - target.x;
                let dy = pos[1] - target.y;
                if dx * dx + dy * dy < 2.25 {
                    sum[0] += pos[0];
                    sum[1] += pos[1];
                    n += 1;
                }
            }
            if n < 8 {
                return Err(format!("not enough copper vertices near {target:?}"));
            }
            Ok(Point::new(sum[0] / n as f64, sum[1] / n as f64))
        };
        let mesh_one = copper_centroid(one)?;
        let mesh_two = copper_centroid(two)?;
        assert!(
            mesh_one.x < mesh_two.x && mesh_one.y > mesh_two.y,
            "mesh copper should keep pad 1 north west of pad 2: {mesh_one:?} vs {mesh_two:?}"
        );
        let copper_z = copper_top_surface_z(mesh)?;
        let (s1, _) = view
            .project_point(rect, [one.x, one.y, copper_z])
            .ok_or("pad 1 should project in the top view")?;
        let (s2, _) = view
            .project_point(rect, [two.x, two.y, copper_z])
            .ok_or("pad 2 should project in the top view")?;
        assert!(
            s1.x < s2.x && s1.y < s2.y,
            "pad 1 should be drawn north west of pad 2: {s1:?} vs {s2:?}"
        );
        assert_skewed_pad_copper_halos_on_top_view(&view, mesh, rect, one, two, copper_z)?;
        Ok(())
    }

    #[test]
    fn the_target_projects_to_the_centre_and_a_ray_returns_to_it() {
        let view = View3d {
            target: [10.0, 20.0, 0.0],
            dist: 50.0,
            ..View3d::default()
        };
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let (pos, depth) = view
            .project_point(rect, view.target)
            .unwrap_or((Pos2::ZERO, 0.0));
        assert!((pos.x - 400.0).abs() < 0.01 && (pos.y - 300.0).abs() < 0.01);
        assert!((depth - 50.0).abs() < 1e-9);
        let (o, d) = view.ray(rect, pos);
        let t = depth;
        let hit = [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
        assert!(sub(hit, view.target).iter().all(|v| v.abs() < 1e-6));
    }

    /// Prints how long a still frame and a moving frame take on the showcase.
    /// Run on demand: `cargo test --release -p pcbcraft-ui-egui frame_time -- --ignored --nocapture`.
    #[test]
    #[ignore = "timing report, run on demand in release mode, #367"]
    fn frame_time_report_on_the_showcase() -> Result<(), String> {
        let text = include_str!("../../../examples/showcase.pcbcraft");
        let project: Project = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mesh = pcbcraft_io::board_mesh(&project, MeshLayers::default())?;
        let mut view = View3d {
            mesh: Some((1, mesh)),
            ..View3d::default()
        };
        view.fit();
        let basis = view.basis();
        let (_, mesh) = view.mesh.as_ref().ok_or("no mesh")?;
        for (name, ss, w, h) in [("still", 2, 940, 780), ("moving", 1, 940, 780)] {
            let look = raster::Look {
                gold: false,
                selected: None,
                ss,
                mask: raster::MASK_SRGB,
                silk: raster::SILK_SRGB,
            };
            let mut best = f64::MAX;
            for _ in 0..12 {
                let t = pcbcraft_clock::instant_now();
                std::hint::black_box(raster::render(mesh, &basis, w, h, &look));
                best = best.min(t.elapsed().as_secs_f64() * 1000.0);
            }
            println!("frame {name}: {best:.1} ms (best of 12)");
        }
        Ok(())
    }
}

//! The item's workbench. Patch 45 owns the drag, GFx forwards wheel steps, and the game owns the
//! camera, model and material. A query only fills the cache. Only a live
//! editor may present a model, even if a query finishes after closing.
#![forbid(unsafe_code)]

use core::ffi::CStr;
use ragdoll::math::{atan2, sin_cos, sqrt};
use weapon_modules::{Affine, DictId, Kind};

use super::{draw, table};
use crate::vostok::attachments;
use crate::vostok::lobby_camera::{self, CameraPose, LobbyCamera};
use crate::vostok::resources::{self, Arrived, KeptModel, QueryResults, QueryTag};
use crate::vostok::{Context, Flow, GameCell, LobbyCall, NoExit, Thread};

#[derive(Clone, Copy)]
struct Orbit {
    yaw: f32,
    pitch: f32,
    scale: f32,
}

impl Orbit {
    /// Face the model toward the eye in the area left of the controls.
    /// Both parts share this frame and turn about the body's centre.
    fn frame(self, camera: CameraPose) -> Affine {
        let eye = camera.eye();
        let camera_axes = pitch(camera.pitch).then(&yaw(camera.yaw));
        let axes = Affine { t: [eye.x, eye.y, eye.z], ..camera_axes };
        let [x, y, z] = PIVOT;
        let front = pitch(atan2(y, sqrt(x*x + z*z))).then(&yaw(atan2(-x, z)));
        let turn = yaw(self.yaw).then(&pitch(self.pitch)).then(&front);
        let at = Affine { t: PIVOT, ..turn };
        draw::place(MAGNIFICATION * self.scale, &at, &axes)
    }
}

// Keep the lens centred in the space left of the modification column and inventory.
const PIVOT: [f32; 3] = [-0.44, 0., 0.72];
const MAGNIFICATION: f32 = 4.95;

/// The model-to-lens transform moves the centre as well. Undo just that
/// translation before the native bench rotation and uniform zoom.
fn pivot(origin: &Affine, [x, y, z]: [f32; 3]) -> Affine {
    let [x, y, z] = Affine::translation(x, y, z).then(origin).t;
    Affine::translation(-x, -y, -z)
}

fn yaw(angle: f32) -> Affine {
    let (s, c) = sin_cos(angle);
    Affine { x: [c, 0., s], z: [-s, 0., c], ..Affine::IDENTITY }
}

fn pitch(angle: f32) -> Affine {
    let (s, c) = sin_cos(angle);
    Affine { y: [0., c, -s], z: [0., s, c], ..Affine::IDENTITY }
}

#[derive(Clone, Copy)]
struct Editor {
    item: u32,
    path: &'static CStr,
    origin: Affine,
    zoom: u8,
    prediction: Option<[u32; 4]>,
}

impl Editor {
    fn open(thread: &Thread, item: u32, zoom: u8) -> Option<Self> {
        let (dict, _) = table::inspection(thread, item, None)?;
        let dict = DictId::new(dict)?;
        let module = attachments::modules(thread)?.guns().find_map(|gun| gun.fit(dict, Kind::Scope))?;
        let origin = draw::lens(&module)?.inverse()?;
        Some(Self { item, path: module.aimed().unwrap_or(module.model()), origin, zoom, prediction: None })
    }
}

static EDITOR: GameCell<Option<Editor>> = GameCell::new(None);
static SHOWN: GameCell<Option<KeptModel>> = GameCell::new(None);

pub(super) fn input(call: &LobbyCall<'_>) -> bool {
    let thread = call.thread();
    match call.method().to_bytes() {
        b"exit_item_upgrade" => {
            draw::set_bench(thread, None);
            return false;
        }
        b"srp_bench_reticles" => {
            let selection = call.uint_argument(0).and_then(|id| {
                let gun = u16::try_from(id).ok()?;
                let item = |n| call.uint_argument(n).filter(|id| *id != 0);
                Some(draw::Bench { gun, main: item(1), second: item(2) })
            });
            draw::set_bench(thread, selection);
        }
        b"srp_end_inspection" => close(thread),
        b"srp_inspect_reticle" => {
            if let Some(item) = call.uint_argument(0) {
                let zoom = EDITOR.get(thread).map_or(100, |old| old.zoom);
                match Editor::open(thread, item, zoom) {
                    Some(next) => EDITOR.set(thread, Some(next)),
                    None => close(thread),
                }
            }
        }
        b"srp_inspect_zoom" => {
            if let Some(mut editor) = EDITOR.get(thread)
                && let Some(direction @ 0..=1) = call.uint_argument(0)
            {
                editor.zoom = if direction == 1 { editor.zoom + 10 } else { editor.zoom - 10 }.clamp(50, 160);
                EDITOR.set(thread, Some(editor));
            }
        }
        b"srp_inspect_reset" => {
            if let Some(editor) = EDITOR.get(thread) {
                lobby_camera::reset_angles(thread);
                EDITOR.set(thread, Some(Editor { zoom: 100, ..editor }));
            }
        }
        _ => return false,
    }
    true
}

pub(super) fn predict(thread: &Thread, item: u32, numbers: [u32; 4]) {
    if let Some(editor) = EDITOR.get(thread).filter(|e| e.item == item) {
        EDITOR.set(thread, Some(Editor { prediction: Some(numbers), ..editor }));
    }
}

pub(super) fn acknowledge(thread: &Thread) {
    if let Some(editor) = EDITOR.get(thread) {
        EDITOR.set(thread, Some(Editor { prediction: None, ..editor }));
    }
}

/// One query in flight, one retained static model per distinct asset.
#[derive(Clone, Copy)]
enum Body {
    Loading,
    Loaded(Option<(KeptModel, [f32; 3])>),
}
type Bodies = [Option<(&'static CStr, Body)>; 16];
static BODIES: GameCell<Bodies> = GameCell::new([None; 16]);

fn body(thread: &Thread, path: &'static CStr) -> Option<(KeptModel, [f32; 3])> {
    let mut bodies = BODIES.get(thread);
    for &(key, state) in bodies.iter().flatten() {
        match state {
            Body::Loaded(model) if key == path => return model,
            Body::Loading => return None,
            _ => {}
        }
    }
    *bodies.iter_mut().find(|row| row.is_none())? = Some((path, Body::Loading));
    BODIES.set(thread, bodies);
    resources::query_assets(thread, path, &[], crate::vostok::reticle_on_body_entry());
    None
}

pub fn on_body(results: QueryResults<'_>, tag: QueryTag) {
    let thread = results.thread();
    let mut bodies = BODIES.get(thread);
    if let Arrived::Assets(assets) = results.arrived(tag)
        && let Some((_, state)) = bodies.iter_mut().flatten().find(|(_, state)| matches!(state, Body::Loading))
    {
        *state = Body::Loaded(assets.model.map(|model| (model, crate::vostok::reticle::centre(model).unwrap_or_default())));
        BODIES.set(thread, bodies);
    }
}

pub fn view(camera: &mut LobbyCamera<'_>, dt: f32, flight: impl FnOnce(CameraPose, CameraPose, f32) -> CameraPose) -> bool {
    let thread = camera.thread();
    let Some(editor) = EDITOR.get(thread) else { return false };
    let Some((_, choice)) = table::inspection(thread, editor.item, editor.prediction) else {
        close(thread);
        return false;
    };
    let Some((pose, scene)) = camera.inspect(dt, flight) else { return false };
    let Some((model, centre)) = body(thread, editor.path) else {
        if let Some(old) = SHOWN.get(thread) {
            scene.remove_lobby_model(old);
            SHOWN.set(thread, None);
            draw::inspect(thread, &scene, None);
        }
        return true;
    };
    if let Some(old) = SHOWN.get(thread).filter(|old| *old != model) {
        scene.remove_lobby_model(old);
    }
    SHOWN.set(thread, Some(model));
    let (yaw, pitch) = lobby_camera::inspection_angles(thread);
    let frame = Orbit { yaw, pitch, scale: f32::from(editor.zoom) * 0.01 }.frame(pose);
    let frame = pivot(&editor.origin, centre).then(&frame);
    scene.show_lobby_model(model, &editor.origin.then(&frame));
    draw::inspect(thread, &scene, Some(draw::Want {
        scope: None,
        model: choice.model,
        at: draw::place(choice.scale, &Affine::IDENTITY, &frame),
        emission: draw::emission(choice.rgb, choice.brightness),
    }));
    true
}

fn close(thread: &Thread) {
    EDITOR.set(thread, None);
    lobby_camera::end_inspection(thread, |scene| {
        draw::inspect(thread, scene, None);
        if let Some(model) = SHOWN.get(thread) {
            scene.remove_lobby_model(model);
        }
    });
    SHOWN.set(thread, None);
}

pub fn on_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    draw::set_bench(ctx.thread(), None);
    close(ctx.thread());
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use ragdoll::math::Vec3;

    #[test]
    fn drag_and_zoom_pivot_on_the_model_centre() {
        let pose = CameraPose { point: Vec3::new(4., 1., 3.), yaw: -1.57, pitch: -0.18, distance: 1.05, side: 0., zoom: 1. };
        let front = Orbit { yaw: 0., pitch: 0., scale: 1. }.frame(pose);
        let side = Orbit { yaw: 1.57, pitch: -1., scale: 1.5 }.frame(pose);
        assert_eq!(front.t, side.t);
        assert_ne!(front.z, side.z);
        let origin = Affine::translation(0.01, 0.04, -0.02).then(&yaw(0.81));
        let centre = Affine::translation(0.005, -0.03, 0.015);
        for pose in [front, side] {
            let frame = pivot(&origin, centre.t).then(&pose);
            let projected = centre.then(&origin.then(&frame));
            for (p, target) in projected.t.iter().zip(pose.t) {
                assert!((*p - target).abs() < 0.0001);
            }
        }
        let eye = pose.eye();
        let distance = sqrt(PIVOT.iter().map(|x| x*x).sum());
        for (i, start) in [eye.x, eye.y, eye.z].iter().enumerate() {
            assert!((front.t[i] - start - front.z[i] * (distance / MAGNIFICATION)).abs() < 0.0001);
        }
    }
}

//! The item's workbench. GFx owns the drag and wheel, the game owns the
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
    fn parse(turn: u32, tilt: u32, zoom: u32) -> Option<Self> {
        (turn < 3600 && tilt <= 1600 && (50..=160).contains(&zoom)).then(|| Self {
            yaw: (turn as f32 * 0.1).to_radians(),
            pitch: ((tilt as f32 - 800.0) * 0.1).to_radians(),
            scale: zoom as f32 * 0.01,
        })
    }

    /// The pivot is the glass. Face it towards the eye at rest even though
    /// it sits to the left of the controls. Both models share this frame.
    fn frame(self, camera: CameraPose) -> Affine {
        let eye = camera.eye();
        let camera_axes = pitch(camera.pitch).then(&yaw(camera.yaw));
        let axes = Affine { t: [eye.x, eye.y, eye.z], ..camera_axes };
        // Lift the glass a little above centre to leave space for the base.
        let [x, y, z] = PIVOT;
        let front = pitch(atan2(y, sqrt(x*x + z*z))).then(&yaw(atan2(-x, z)));
        let turn = yaw(self.yaw).then(&pitch(self.pitch)).then(&front);
        let at = Affine { t: PIVOT, ..turn };
        draw::place(MAGNIFICATION * self.scale, &at, &axes)
    }
}

const PIVOT: [f32; 3] = [-0.285, 0.0675, 0.72];
const MAGNIFICATION: f32 = 5.55;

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
    orbit: Orbit,
    prediction: Option<[u32; 4]>,
}

impl Editor {
    fn open(thread: &Thread, item: u32, orbit: Orbit) -> Option<Self> {
        let (dict, _) = table::inspection(thread, item, None)?;
        let dict = DictId::new(dict)?;
        let module = attachments::modules(thread)?.guns().find_map(|gun| gun.fit(dict, Kind::Scope))?;
        let origin = draw::lens(&module)?.inverse()?;
        Some(Self { item, path: module.aimed().unwrap_or(module.model()), origin, orbit, prediction: None })
    }
}

static EDITOR: GameCell<Option<Editor>> = GameCell::new(None);
static SHOWN: GameCell<Option<KeptModel>> = GameCell::new(None);

pub(super) fn input(call: &LobbyCall<'_>) -> bool {
    let thread = call.thread();
    match call.method().to_bytes() {
        b"srp_end_inspection" => close(thread),
        b"srp_inspect_reticle" => {
            if let [Some(item), Some(turn), Some(tilt), Some(zoom)] = [0, 1, 2, 3].map(|i| call.uint_argument(i))
                && let Some(orbit) = Orbit::parse(turn, tilt, zoom)
            {
                let next = match EDITOR.get(thread) {
                    Some(editor) if editor.item == item => Some(Editor { orbit, ..editor }),
                    _ => Editor::open(thread, item, orbit),
                };
                EDITOR.set(thread, next);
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
    Loaded(Option<KeptModel>),
}
type Bodies = [Option<(&'static CStr, Body)>; 16];
static BODIES: GameCell<Bodies> = GameCell::new([None; 16]);

fn body(thread: &Thread, path: &'static CStr) -> Option<KeptModel> {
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
        *state = Body::Loaded(assets.model);
        BODIES.set(thread, bodies);
    }
}

pub fn view(camera: &mut LobbyCamera<'_>) -> bool {
    let thread = camera.thread();
    let Some(editor) = EDITOR.get(thread) else { return false };
    let Some((_, choice)) = table::inspection(thread, editor.item, editor.prediction) else {
        close(thread);
        return false;
    };
    let Some(model) = body(thread, editor.path) else { return false };
    let Some((pose, scene)) = camera.inspect() else { return false };
    if let Some(old) = SHOWN.get(thread).filter(|old| *old != model) {
        scene.remove_lobby_model(old);
    }
    SHOWN.set(thread, Some(model));
    let frame = editor.orbit.frame(pose);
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
    close(ctx.thread());
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use ragdoll::math::Vec3;

    #[test]
    fn drag_and_zoom_pivot_on_the_mark() {
        let pose = CameraPose { point: Vec3::new(4., 1., 3.), yaw: -1.57, pitch: -0.18, distance: 1.05, side: 0., zoom: 1. };
        let front = Orbit::parse(0, 800, 100).unwrap().frame(pose);
        let side = Orbit::parse(900, 0, 150).unwrap().frame(pose);
        assert_eq!(front.t, side.t);
        assert_ne!(front.z, side.z);
        let eye = pose.eye();
        let distance = sqrt(PIVOT.iter().map(|x| x*x).sum());
        for (i, start) in [eye.x, eye.y, eye.z].iter().enumerate() {
            assert!((front.t[i] - start - front.z[i] * (distance / MAGNIFICATION)).abs() < 0.0001);
        }
        assert!(Orbit::parse(3600, 800, 100).is_none());
        assert!(Orbit::parse(0, 800, 161).is_none());
    }
}

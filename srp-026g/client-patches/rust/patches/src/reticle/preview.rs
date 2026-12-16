//! The item's workbench. Patch 45 owns the camera, wheel and drag. The game owns the
//! model and material. A query only fills the cache. Only a live
//! editor may present a model, even if a query finishes after closing.
#![forbid(unsafe_code)]

use core::ffi::CStr;
use ragdoll::math::sin_cos;
use weapon_modules::{Affine, DictId, Kind};

use super::{draw, table};
use crate::vostok::attachments;
use crate::vostok::lobby_camera::{self, LobbyCamera};
use crate::vostok::resources::{self, Arrived, KeptModel, QueryResults, QueryTag};
use crate::vostok::{Context, Flow, GameCell, LobbyCall, NoExit, Thread};

// A fixed display scale for small items. The wheel changes only the
// native camera distance. The default orientation faces the bench eye
// (view_pitch in patch 45) before its common spin, tilt and room turn.
fn frame(bench: &Affine, origin: &Affine, centre: [f32; 3]) -> Affine {
    let (s, c) = sin_cos(-0.25);
    let front = Affine { x: [0., 0., -1.], y: [-s, c, 0.], z: [c, s, 0.], t: [0.; 3] };
    pivot(origin, centre).then(&draw::place(3.6, &front, bench))
}

/// The model-to-lens transform moves the centre as well. Undo just that
/// translation before the native bench rotation and uniform zoom.
fn pivot(origin: &Affine, [x, y, z]: [f32; 3]) -> Affine {
    let [x, y, z] = Affine::translation(x, y, z).then(origin).t;
    Affine::translation(-x, -y, -z)
}

#[derive(Clone, Copy)]
enum Subject {
    Owned { item: u32, prediction: Option<[u32; 4]> },
    Offer { dict: u16, numbers: [u32; 4] },
}

impl Subject {
    fn choice(self, thread: &Thread) -> Option<(u16, table::Drawn)> {
        match self {
            Self::Owned { item, prediction } => table::inspection(thread, item, prediction),
            Self::Offer { dict, numbers } => Some((dict, table::offer(thread, dict, numbers)?)),
        }
    }
}

#[derive(Clone, Copy)]
struct Editor {
    subject: Subject,
    path: &'static CStr,
    origin: Affine,
    dragging: Option<table::Brightness>,
}

impl Editor {
    fn open(thread: &Thread, subject: Subject) -> Option<Self> {
        let (dict, _) = subject.choice(thread)?;
        let dict = DictId::new(dict)?;
        let module = attachments::modules(thread)?.guns().find_map(|gun| gun.fit(dict, Kind::Scope))?;
        let origin = draw::lens(&module)?.inverse()?;
        // The aimed mesh omits geometry behind the first-person view on
        // some models. The rotating workbench needs the complete body.
        Some(Self { subject, path: module.model(), origin, dragging: None })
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
                match Editor::open(thread, Subject::Owned { item, prediction: None }) {
                    Some(next) => EDITOR.set(thread, Some(next)),
                    None => close(thread),
                }
            }
        }
        b"srp_inspect_offer" => {
            let offer = (|| {
                let dict = u16::try_from(call.uint_argument(0)?).ok()?;
                let numbers = [call.uint_argument(1)?, call.uint_argument(2)?, call.uint_argument(3)?, call.uint_argument(4)?];
                Editor::open(thread, Subject::Offer { dict, numbers })
            })();
            match offer {
                Some(next) => EDITOR.set(thread, Some(next)),
                None => close(thread),
            }
        }
        b"srp_inspect_brightness" => {
            if let Some(editor) = EDITOR.get(thread)
                && let Subject::Owned { item, .. } = editor.subject
                && call.uint_argument(0) == Some(item)
            {
                let dragging = call.uint_argument(1)
                    .and_then(|n| u8::try_from(n).ok()).and_then(table::Brightness::new);
                EDITOR.set(thread, Some(Editor { dragging, ..editor }));
            }
        }
        b"srp_inspect_reset" => lobby_camera::reset_inspection(thread),
        _ => return false,
    }
    true
}

pub(super) fn predict(thread: &Thread, item: u32, numbers: [u32; 4]) {
    if let Some(mut editor) = EDITOR.get(thread)
        && matches!(editor.subject, Subject::Owned { item: id, .. } if id == item)
    {
        editor.subject = Subject::Owned { item, prediction: Some(numbers) };
        editor.dragging = None;
        EDITOR.set(thread, Some(editor));
    }
}

pub(super) fn acknowledge(thread: &Thread) {
    if let Some(mut editor) = EDITOR.get(thread)
        && let Subject::Owned { item, .. } = editor.subject
    {
        editor.subject = Subject::Owned { item, prediction: None };
        EDITOR.set(thread, Some(editor));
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

pub fn view(camera: &LobbyCamera<'_>) {
    let thread = camera.thread();
    let Some(editor) = EDITOR.get(thread) else { return };
    let Some((_, mut choice)) = editor.subject.choice(thread) else {
        close(thread);
        return;
    };
    if let Some(brightness) = editor.dragging {
        choice.brightness = brightness;
    }
    let Some((bench, scene)) = camera.inspect() else { return };
    let Some((model, centre)) = body(thread, editor.path) else {
        if let Some(old) = SHOWN.get(thread) {
            scene.remove_lobby_model(old);
            SHOWN.set(thread, None);
            draw::inspect(thread, &scene, None);
        }
        return;
    };
    if let Some(old) = SHOWN.get(thread).filter(|old| *old != model) {
        scene.remove_lobby_model(old);
    }
    SHOWN.set(thread, Some(model));
    let frame = frame(&bench, &editor.origin, centre);
    scene.show_lobby_model(model, &editor.origin.then(&frame));
    draw::inspect(thread, &scene, Some(draw::Want {
        scope: None,
        model: choice.model,
        at: draw::place(choice.scale, &Affine::IDENTITY, &frame),
        emission: draw::emission(choice.rgb, choice.brightness),
    }));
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

    #[test]
    fn native_turn_holds_the_model_centre_at_the_workbench() {
        let origin = Affine::translation(0.01, 0.04, -0.02);
        let centre = Affine::translation(0.005, -0.03, 0.015);
        let spot = Affine::translation(4., 1., 3.);
        let side = Affine { x: [0., 0., 1.], z: [-1., 0., 0.], ..spot };
        let frames = [spot, side].map(|bench| frame(&bench, &origin, centre.t));
        assert_ne!(frames[0].z, frames[1].z);
        for at in &frames {
            let projected = centre.then(&origin.then(at));
            for (p, target) in projected.t.iter().zip(spot.t) {
                assert!((*p - target).abs() < 0.0001);
            }
        }
    }
}

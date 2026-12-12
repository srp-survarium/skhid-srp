//! V2 sight alignment. The 0.69d aim slot follows the animated mount
//! (0x2002b9070, 0x2006cf320). Patch 172 aligns to an idle locator. Move
//! that frame's result into the current mount frame before the game's
//! aim blend. Keep its saved locator and the shared animation untouched.
#![forbid(unsafe_code)]

use crate::attachments::{Resolved, resolved};
use crate::vostok::{Context, attachments, sight_view::SightedGun};
use weapon_modules::{Affine, BoneIndex, EyeAnchor, Gun};

fn stock(gun: Gun<'_>) -> BoneIndex {
    // The full model contains the stock rear sight. Its aim slot can
    // move on a different bone from the model's own aim.
    use weapon_modules::SlotId;
    gun.stock()
        .find_map(|(slot, part)| {
            // The port bakes default iron alignment into own_aim, so the
            // stock rear module need not have an attach eye of its own.
            if !matches!(
                slot,
                SlotId::PicatinnyIronsightRear | SlotId::IronsightRear | SlotId::Ironsight
            ) {
                part.attach(slot)?.eye()?;
            }
            Some(gun.slot(slot)?.bone)
        })
        .unwrap_or_else(|| gun.aim_bone())
}

fn correction(current: Affine, idle: Affine) -> Option<Affine> {
    // For a point p on the sight, p * current * fix * aimed must
    // equal p * idle * aimed, including when the mount turns.
    let fix = current.inverse()?.then(&idle);
    fix.is_finite().then_some(fix)
}

pub(super) fn follow(ctx: &Context<'_>) -> Option<Affine> {
    let pose = attachments::SightPose::at(ctx)?;
    let thread = ctx.thread();
    let item = crate::weapon_lab::sight_item(thread, pose.key())?;
    let gun = attachments::modules(thread)?.gun(item)?;
    let sight = SightedGun::at_eye(ctx)?;
    let bone = match sight
        .kept()
        .filter(|kept| kept.named.gun == item)
        .map(|kept| resolved(thread, kept.named))
    {
        Some(Resolved::Bare(_, bare)) => {
            let second = bare.second.and_then(|second| {
                let view = sight.view_at_tick()?;
                (view.shown() == second_sight::Sight::Second).then_some(second.eye)
            });
            second
                .or(bare.eye)
                .map_or_else(|| stock(gun), |eye| eye.placed(EyeAnchor::Optic).bone)
        }
        _ => stock(gun),
    };
    correction(pose.bone(bone)?, gun.pose(bone)?)
}

#[cfg(test)]
mod tests {
    use super::super::Adjustment;
    use super::*;

    #[test]
    fn current_mount_turn_and_translation_cancel_only_in_the_aimed_result() {
        let idle = Affine::translation(0.1, 0.2, 0.3);
        let current = Affine {
            x: [0., 1., 0.],
            y: [-1., 0., 0.],
            z: [0., 0., 1.],
            t: [0.2, 0.1, 0.35],
        };
        let aimed = Affine::translation(0.2, 0., -0.5);
        let by = [0., 0., -0.01];
        let legacy = Adjustment { by, follow: None }.apply(aimed.matrix());
        let aligned = Adjustment {
            by,
            follow: correction(current, idle),
        }
        .apply(aimed.matrix());
        let observed = current.then(&Affine::from_matrix(&aligned));
        let wanted = idle.then(&Affine::from_matrix(&legacy));
        for (a, b) in observed.floats().into_iter().zip(wanted.floats()) {
            assert!((a - b).abs() < 1e-6);
        }
        assert_eq!(
            legacy,
            Adjustment { by, follow: None }.apply(aimed.matrix())
        );
        assert!(correction(Affine { x: [0.; 3], ..idle }, idle).is_none());
    }

    #[test]
    fn live_ak12_default_and_fitted_sights_follow_the_mount() {
        use weapon_modules::{DictId, Kind, Loadout, Role, Table, Wanted, resolve};
        let Some(path) = std::env::var_os("SRP_LAB_TEST_MODULES") else {
            return;
        };
        let bytes = std::fs::read(path).unwrap();
        let table = Table::parse(&bytes).unwrap();
        let gun = table.gun(DictId::new(363).unwrap()).unwrap();
        let rear = stock(gun);
        assert_ne!(gun.aim_bone(), rear);
        assert!(gun.pose(rear).is_some());
        let mut count = 0;
        for module in gun.fits().filter(|m| m.role() == Role::Fitted(Kind::Scope)) {
            let Ok(Loadout::Bare(bare)) = resolve(
                gun,
                Wanted {
                    scope: Some(module.dict()),
                    ..Wanted::default()
                },
            ) else {
                continue;
            };
            let eye = bare.eye.unwrap();
            assert_eq!(eye.placed(EyeAnchor::Optic).bone, rear);
            count += 1;
        }
        assert_eq!(count, 15);
    }
}

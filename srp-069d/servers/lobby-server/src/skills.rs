//! Skills: apply 47 00 (learn) and reset 47 01 (unlearn, paid). Rules in `game_data::skills`.
//!
//! The client has no `83 47` reply case: the skill list comes back in 8C (`u8 n, n x {u16 id, u8 points}`), a reset
//! also changes the money (8B). Every request is answered with 8C (and 8B), also a refused one, so the window shows
//! the stored state again.

use game_data::skills::{ResetPayment, Skills};
use protocol::s2c::*;

use crate::build;
use crate::dispatch::{update, Ctx};
use crate::peer::Peer;
use accounts::Currency;

/// 47 00 `u8 n, n x {u16 id, u8 points}`: the whole learned set after the player's Apply.
pub fn apply(cx: &mut Ctx, peer: &mut Peer, requested: &[(u16, u8)]) {
    let gd = &cx.lobby.data;
    let res = update(cx, peer, |p| {
        let avail = gd.skills.points_for_level(build::skill_points(gd, p));
        let new = gd.skills.apply(&p.skills, requested, avail)?;
        p.skills = new;
        Ok::<u32, game_data::SkillError>(p.skill_points_spent())
    });
    let changed = match res {
        Some(Ok(spent)) => {
            log::info!("{}: 47 00 skills learned: {} skills, {spent} points: 8C and 87 (the skill block)", peer.addr, requested.len());
            true
        }
        Some(Err(e)) => {
            log::info!("{}: 47 00 refused: {e}", peer.addr);
            false
        }
        None => false,
    };
    resync(cx, peer, false, changed);
}

/// 47 01 `u8 branch (0..4 = id / 100 - 1), u8 payment (0 silver, 1 gold)`: take the points of a branch back for money.
pub fn reset(cx: &mut Ctx, peer: &mut Peer, branch: u8, payment: u8) {
    let gd = &cx.lobby.data;
    let res = update(cx, peer, |p| {
        let pay = Skills::payment(payment)?;
        let points = gd.skills.reset_points(&p.skills, branch)?;
        if points == 0 {
            return Ok((0, 0));
        }
        let cost = gd.skills.reset_cost(points, pay);
        let cur = if pay == ResetPayment::Gold { Currency::Gold } else { Currency::Silver };
        if p.spend(cur, cost).is_err() {
            return Err(game_data::SkillError::NoMoney);
        }
        p.skills = gd.skills.without_branch(&p.skills, branch);
        Ok::<(u32, u64), game_data::SkillError>((points, cost))
    });
    let changed = match res {
        Some(Ok((0, _))) => {
            log::info!("{}: 47 01 branch {branch}: nothing learned", peer.addr);
            false
        }
        Some(Ok((points, cost))) => {
            log::info!("{}: 47 01 branch {branch} reset: {points} points back for {cost} (payment {payment}): 8B, 8C and 87 (the skill block)", peer.addr);
            true
        }
        Some(Err(e)) => {
            log::info!("{}: 47 01 refused: {e}", peer.addr);
            false
        }
        None => false,
    };
    // a reset that took Supply Pocket away lowers the pockets now, so the one 87 below shows them within the capacity
    if changed {
        if let Some(id) = peer.account {
            crate::equip::clamp_stored(cx, id, "skill reset");
        }
    }
    resync(cx, peer, true, changed);
}

/// 8B (a reset), 8C; after a change of the learned set also 87: the lobby reads the skill block (ammo bags, pocket
/// count, stats panel) only from the 87 profile and recomputes it only on 87 / `83 48 02` (`fill_player_profile_items`
/// 0x2001BEC60 from the 87 handler; the 8C handler 0x20018E5C2 only stores the list), so without it a learn or reset
/// shows in the lobby only after the next 87 (build::skill_block).
fn resync(cx: &mut Ctx, peer: &mut Peer, money: bool, changed: bool) {
    let Some(id) = peer.account else { return };
    let Ok(p) = cx.lobby.store.load_profile(id) else { return };
    if money {
        peer.push(&S2c::Money(build::money_8b(&p)));
    }
    peer.push(&S2c::Level(build::level_8c(&cx.lobby.data, &p)));
    if changed {
        peer.push(&S2c::Account(build::account_87(&cx.lobby.data, &p, &peer.name)));
    }
    crate::achievements::after_skills(cx, peer);
}

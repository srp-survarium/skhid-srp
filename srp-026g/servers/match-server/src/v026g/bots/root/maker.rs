//! The one place a bot of a place is put together: the match's setup makes every bot with it (`root/setup.rs`), from what it
//! knows of the whole match ([`BotMaker`]). It takes the crew's skill as it is and never makes a dial anew, so a bot made while
//! the match runs takes nothing from what the match has learned.

use survarium::v026g::arms_race::Ladder;
use survarium::v026g::loadouts::BotRole;
use survarium::v026g::match_msgs::static_info::MatchProfile;
use survarium::v026g::twist::Armed;

use super::super::Bot;
use super::super::bot_state::NextKit;
use super::super::guns::ArmError;
use super::super::recoil::ClientSway;
use super::super::side_states::SideSlot;
use super::super::side_states::SideStates;
use super::super::tuning::Tuning;
use super::super::view::Place;

/// What a match knows of every bot it makes.
pub(in super::super) struct BotMaker {
    match_id: u32,
    /// [A241] Whether the clients sway the bots' aimed automatic shots.
    pub(super) client_sway: ClientSway,
    /// Arms Race's, the one the match's profiles were armed with.
    pub(super) ladder: Option<Ladder>,
    /// The match's twist.
    pub(super) twist: Option<Armed>,
}

impl BotMaker {
    pub(in super::super) fn new(match_id: u32) -> Self {
        Self { match_id, client_sway: ClientSway::default(), ladder: None, twist: None }
    }

    /// The bot of `place`, whose side's state is in `slot`, of `role`, with what its role holds: no kit of the match.
    pub(in super::super) fn make(&self, place: Place, slot: SideSlot, role: Option<BotRole>, sides: &SideStates) -> Bot {
        let tuning = sides.tuning(slot);
        let mut bot = Bot::new(self.match_id, place, sides.side(slot).side, role, tuning);
        bot.gear.client_sway = self.client_sway;
        bot.gear.next_kit = self.next_kit(tuning);
        bot.take_skill(sides.crew_of(slot).life_skill());
        bot
    }

    /// [`Self::make`], armed by the kits the match issued the place (`profile`, the one the games were given): in the first of
    /// them, with its drugs and its armour against zones.
    pub(in super::super) fn make_armed(
        &self,
        place: Place,
        slot: SideSlot,
        role: Option<BotRole>,
        profile: &MatchProfile,
        sides: &SideStates,
    ) -> Result<Bot, ArmError> {
        let mut bot = self.make(place, slot, role, sides);
        bot.arm_issued(profile, self.ladder.as_ref())?;
        Ok(bot)
    }

    /// How its bots come to another kit. A twist that deals everyone the same kits has a bot draw one of them for every life, as
    /// the players there do; a bot that kept the first until it was spent would hold one gun from the match's start to its end,
    /// and so would every other.
    pub(super) fn next_kit(&self, tuning: &Tuning) -> NextKit {
        let kit = &tuning.kit;
        match self.twist {
            Some(Armed::Roulette(_)) => NextKit::Drawn { shares: kit.roulette_shares, drawn: false },
            Some(Armed::Pistols(_)) => NextKit::Drawn { shares: kit.pistols_shares, drawn: false },
            Some(Armed::Racket(_) | Armed::Cowboy(_)) | None => NextKit::WhenSpent,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use survarium::v026g::arms_race::{self, Gun as RungGun, Race, Tier};
    use survarium::v026g::loadouts::{BotEquipment, BotTier, RusherKits, bot_profile};
    use survarium::v026g::maps::RuleMode;
    use survarium::v026g::roulette::{Band, Hand};

    use super::*;
    use crate::v026g::bots::Bots;
    use crate::v026g::bots::bot_state::LadderArms;
    use crate::v026g::bots::live_grenades::Player;
    use crate::v026g::bots::side::Side;
    use crate::v026g::bots::trace::Trace;
    use crate::v026g::registry::BotIdentity;

    /// What the setup gives a bot, and where its random stream stands.
    fn made(bot: &Bot) -> impl PartialEq + std::fmt::Debug {
        let gear = &bot.gear;
        (
            (bot.place, bot.side, bot.role, bot.personality, bot.rng.state()),
            (bot.skill, bot.tactics_skill),
            (gear.kits.map(|kit| kit.map(|kit| (kit.arms, kit.left, kit.stacks, kit.rates))), gear.kit, gear.kit_chosen),
            (gear.next_kit, gear.client_sway, gear.life_carried, bot.reflex.held_gun().item),
            (gear.technical, gear.ladder.as_ref().map(LadderArms::held), bot.hits.fall_scale),
            (bot.features.traps.habit.clone(), bot.features.stock.pantry.clone(), bot.features.crossing.armour.clone()),
        )
    }

    /// Arms Race's ladder is one of what the maker keeps: a bot made while the match runs holds each gun of it too.
    #[test]
    fn a_bot_made_alone_holds_the_ladders_guns() {
        let role = BotRole::Support;
        let who = BotIdentity { equipment: BotEquipment::of(BotTier::Mid, RusherKits::default()), role };
        let race = Race::draw(Tier::Full, &mut |_| 0).expect("a race");
        let mut profile = bot_profile(1, 0, role, who.equipment);
        arms_race::arm(&mut profile, &race);
        let side = Side::Lone(0);
        let mut bots = Bots::new(
            0x3A7E, RuleMode::Batteries, 1,
            &[side], &[true], &[Some(role.name())], Arc::new(Tuning::default()), Trace::none(0),
        )
        .with_issued_kits(&[Some(who)], std::slice::from_ref(&profile), Some(race.ladder()))
        .expect("a bot can hold every gun of the ladder");
        let slot = bots.sides.slot_of(side);
        let mut alone = bots.maker.make_armed(0, slot, Some(role), &profile, &bots.sides).expect("its kits");
        let started = bots.bots[0].as_mut().unwrap();
        assert_eq!(made(&alone), made(started));
        let second = RungGun::new(1).expect("a second rung");
        assert!(started.hold_rung(second, None) && alone.hold_rung(second, None));
        assert_eq!(made(&alone), made(started));
    }

    /// A bot on a place added to the match while it runs holds the ladder's guns as those of its start do.
    #[test]
    fn a_bot_on_a_new_place_holds_the_ladders_guns() {
        let role = BotRole::Support;
        let who = BotIdentity { equipment: BotEquipment::of(BotTier::Mid, RusherKits::default()), role };
        let race = Race::draw(Tier::Full, &mut |_| 0).expect("a race");
        let armed = |place| {
            let mut profile = bot_profile(place, 0, role, who.equipment);
            arms_race::arm(&mut profile, &race);
            profile
        };
        let mut bots = Bots::new(
            0x3A7E, RuleMode::FreeForAll, 0,
            &[Side::Lone(0)], &[true], &[Some(role.name())], Arc::new(Tuning::default()), Trace::none(0),
        )
        .with_issued_kits(&[Some(who)], &[armed(1)], Some(race.ladder()))
        .expect("a bot can hold every gun of the ladder");
        bots.push_place(Side::Lone(1), Player::Bot, &armed(2));
        assert!(bots.bots[1].is_none(), "made once every game has the place");
        bots.join(1, Some(role), 5_000).expect("its kits, the ladder's guns among them");
        let joined = bots.bots[1].as_mut().expect("made");
        assert!(joined.hold_rung(RungGun::new(1).expect("a second rung"), None));
    }

    /// A bot made alone, as one made while the match runs will be, is the bot the match's setup made; it takes its crew's
    /// present skill and leaves the dials as they are.
    #[test]
    fn a_bot_made_alone_is_the_one_the_setup_made() {
        let role = BotRole::Support;
        let who = BotIdentity { equipment: BotEquipment::of(BotTier::High, RusherKits::default()), role };
        let twist = Armed::Roulette(Hand::deal(Band::Low, &mut |_| 0));
        let mut profile = bot_profile(1, 0, role, who.equipment);
        twist.arm(&mut profile);
        let sides = [Side::Lone(0), Side::Lone(1)];
        let mut bots = Bots::new(
            0x3A7E, RuleMode::FreeForAll, 0,
            &sides, &[true; 2], &[Some(role.name()); 2], Arc::new(Tuning::default()), Trace::none(0),
        )
        .with_client_sway(ClientSway::Live)
        .with_twist(Some(twist))
        .with_issued_kits(&[Some(who); 2], &[profile.clone(), profile.clone()], None)
        .expect("a bot can use every issued kit");
        let slot = bots.sides.slot_of(sides[1]);
        let alone = bots.maker.make_armed(1, slot, Some(role), &profile, &bots.sides).expect("its kits");
        assert_eq!(made(&alone), made(bots.bots[1].as_ref().unwrap()));
        assert!(matches!(alone.gear.next_kit, NextKit::Drawn { .. }));

        bots.sides.crew_of_mut(slot).dial.skill = 0.2;
        let later = bots.maker.make(1, slot, Some(role), &bots.sides);
        assert_eq!(later.skill, 0.2);
        assert_eq!(bots.sides.crew_of(slot).dial.skill, 0.2, "no dial is made anew");
    }
}

//! A mission's man who is to sit: by the story's word or by his post. Where the map has a seat for him he takes it, walks
//! to where his boots are then, turns as the seat faces and sits; where it has none he stays where he was to be.

#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::time::Duration;

use ::mission::Name;
use ::mission::map::{Position, Post as SitePost, Seat};
use ::mission::shared::Bearing;
use ::mission::story::Order;
use ::mission::words::{Base, PostKind, Rest};
use mapdata::Vec3;
use mission_rule::MotionRow;

use super::People;
use crate::v026g::bots::{Duty, Post, SitsOn};
use crate::v026g::game::Game;
use crate::v026g::missions::{AskedOfASeat, OnGuard, Presence, Stand, bots, held_row, pose_row, post_of, seat_row, stays_row};
use crate::v026g::missions::unseen::position;

/// The pose of who holds a post of the kind "sit".
const SIT: &str = "sit";
/// The pose of who holds a post of the kind "work" at a counter.
const STAND: &str = "stand";
/// A player nearer to where a man's boots would be than this is in his seat, metres (a choice).
const PLAYER_ON_IT_M: f64 = 0.6;
/// A man whom a scene has this near his seat (on the ground) is at it.
const AT_HIS_SEAT_M: f32 = 1.0;

impl People {
    /// The point at which this man is to sit or stay now, and the pose that he is to have there, by name.
    fn poses_at(&self, man: usize) -> Option<(Name, Name)> {
        let told = self.standing.postures[man].pose.clone();
        match self.standing.orders[man].order() {
            Some(Order::Stay { at, .. }) => told.map(|pose| (at.clone(), pose)),
            Some(_) => None,
            None if self.standing.bodies.goes_to(man).is_some() => None,
            None => {
                let post = self.post_held(man)?;
                let ::mission::map::PostPlace::Point(point) = &post.place else { return None };
                let default_pose = match post.kind {
                    PostKind::Sit => SIT,
                    PostKind::Work
                        if self
                            .mission
                            .map
                            .points
                            .get(point)
                            .and_then(|p| p.seat)
                            .is_some_and(|s| s.kind == Rest::Counter) =>
                    {
                        STAND
                    }
                    _ => return None,
                };
                Some((point.clone(), told.unwrap_or_else(|| Name::new(default_pose).expect("a name"))))
            }
        }
    }

    /// Whether the seat that he sits on, or is to sit on, is at this place.
    pub(super) fn has_his_seat_at(&self, man: usize, at: Vec3) -> bool {
        let taken = self.standing.seats.of(man).cloned();
        let Some(point) = taken.or_else(|| self.poses_at(man).map(|(point, _)| point)) else {
            return false;
        };
        let seat = bots::at(&self.mission.map, &point);
        (seat.x - at.x).hypot(seat.z - at.z) < AT_HIS_SEAT_M
    }

    /// The post that this man holds himself: not the one beside whose holder he stands.
    fn post_held(&self, man: usize) -> Option<Cow<'_, SitePost>> {
        match self.standing.guards.of(&self.mission, &self.standing.holders, man) {
            Some(OnGuard::At(post)) => Some(post),
            Some(OnGuard::Beside { .. }) => None,
            None => match post_of(&self.mission, &self.standing.holders, man)? {
                (post, Stand::At(_)) => Some(Cow::Borrowed(post)),
                (_, Stand::Beside(_)) => None,
            },
        }
    }

    fn is_clear_of_players(&self, seat: Position) -> bool {
        let mut players = self.men.players().filter_map(|place| self.in_steps.feet(place));
        players.all(|feet| {
            let feet = position(feet);
            (feet.x - seat.x).hypot(feet.z - seat.z) >= PLAYER_ON_IT_M || (feet.y - seat.y).abs() >= 1.0
        })
    }

    /// `duty`, as a man who is to sit does it: on his seat if he has one, and else crouched where it has him.
    pub(super) fn sits_down(&mut self, man: usize, duty: Duty) -> Duty {
        let wish = self.poses_at(man);
        let (Some((point, pose)), Duty::Post(post)) = (wish, &duty) else {
            self.standing.seats.leaves(man);
            return duty;
        };
        let mut seats = std::mem::take(&mut self.standing.seats);
        let motions = &self.mission.shared.motions;
        let asked = AskedOfASeat {
            lives: &|man| matches!(self.standing.bodies.presence(man), Presence::Coming | Presence::Alive),
            fits: &|seat: Seat| seat_row(motions, pose.as_str(), seat).is_some(),
            is_clear: &|at| self.is_clear_of_players(at),
        };
        let seat = seats.take(&self.mission.map, man, &point, &asked).cloned();
        self.standing.seats = seats;
        let Some(seat) = seat else {
            // Sitting on the ground, or whatever else the post's own pose has him do.
            let grounded = post.pose.or_else(|| (pose.as_str() == SIT).then_some(Base::Crouch));
            return Duty::Post(Post { pose: grounded, ..post.clone() });
        };
        let map = &self.mission.map;
        let sits = map.points[&seat].seat.expect("a seat");
        let (_, rises) = seat_row(motions, pose.as_str(), sits).expect("it fits him");
        let (duty_pose, duty_seat) = match sits.kind {
            Rest::Counter => (Some(Base::Stand), None),
            _ => (Some(Base::Crouch), Some(SitsOn { height_m: sits.height.0 as f32, rises })),
        };
        Duty::Post(Post {
            at: bots::at(map, &seat),
            looks: bots::ahead(map, &seat).into_iter().collect(),
            pace: post.pace,
            pose: duty_pose,
            seat: duty_seat,
        })
    }

    /// The row of the pose that the man at this place plays when he holds it, by the story's word, his post or the pastime that
    /// he is at, with what he has in his hand, if the game has
    /// a clip for it.
    pub(super) fn pose_of(&self, place: usize) -> Option<MotionRow> {
        let man = self.men.man_at(place)?;
        let posture = &self.standing.postures[man];
        let pastime = self.pastime_bearing(man);
        let pose = posture.pose.clone().or_else(|| self.poses_at(man).map(|(_, pose)| pose));
        let pose = pose.or_else(|| pastime.map(|bearing| bearing.pose.clone()))?;
        let motions = &self.mission.shared.motions;
        if let Some(seat) = self.standing.seats.of(man) {
            let sits = self.mission.map.points[seat].seat?;
            return seat_row(motions, pose.as_str(), sits).map(|(row, _): (MotionRow, Duration)| row);
        }
        // what the story gave him to hold goes with the story's pose, what a pastime gives with the pastime's
        let holding = match &posture.pose {
            Some(_) => posture.holding.as_ref(),
            None => pastime.filter(|bearing| bearing.pose == pose).and_then(|bearing| bearing.holding.as_ref()),
        };
        match holding {
            Some(thing) => held_row(&self.mission, &pose, thing),
            None => pose_row(motions, pose.as_str()),
        }
    }

    /// How the pastime that this man is at has him hold himself. One whom the story tells to stay is at none.
    pub(super) fn pastime_bearing(&self, man: usize) -> Option<&Bearing> {
        let is_told_to_stay = matches!(self.standing.orders[man].order(), Some(Order::Stay { .. }));
        self.standing.calm.bearing_of(man).filter(|_| !is_told_to_stay)
    }

    /// `pose`, for a man who has made a motion on his seat and holds the same pose still: the row without the way in,
    /// or he would be seen to sit down again. Another pose, or none, and that motion is forgotten.
    pub(super) fn as_he_sits_on(&mut self, place: usize, pose: Option<MotionRow>) -> Option<MotionRow> {
        let sat_in = self.sat_through.get(&place).copied();
        if sat_in.is_none() || sat_in != pose {
            self.sat_through.remove(&place);
            return pose;
        }
        pose.and_then(|row| stays_row(&self.mission, row)).or(pose)
    }

    /// The men on their way to a seat in which a player is now.
    fn finds_his_seat_taken(&self, man: usize) -> bool {
        let seat = self.standing.seats.of(man).map(|seat| self.mission.map.points[seat].position);
        let sits = self.men.place_of(man).is_some_and(|place| self.posed.contains_key(&place));
        !sits && seat.is_some_and(|seat| !self.is_clear_of_players(seat))
    }
}

impl Game {
    /// Gives a man another seat, or another way to stay, when a player is in his before he is.
    pub(super) fn look_to_the_seats(&mut self, people: &mut People) {
        for man in 0..people.mission.cast.men().len() {
            if !people.finds_his_seat_taken(man) {
                continue;
            }
            if let Some(entry) = people.standing.bodies.entry_of(man).cloned() {
                self.has_a_duty(people, man, &entry);
            }
        }
    }
}

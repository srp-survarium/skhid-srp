//! The late word of a mate. One who has gone to look into something says beyond a man's shout that there was nothing, or that he
//! looks no farther, and the man who waits for him does not hear it. He hears it once that mate is back within a shout of him:
//! else he would miss a mate who stands beside him again, and search for him.

use mapdata::Vec3;

use super::super::super::alert::Call;
use super::super::super::view::Place;
use super::Said;

/// What the mates for whom a man waits have said out of his earshot, to end his wait: the last of each.
#[derive(Clone, Debug, Default)]
pub(super) struct LateWord(Vec<Said>);

impl LateWord {
    /// What reaches him now: of the calls newly made, those that carry to him, and what he hears late of a mate who is back.
    /// `carries`: from a place to him; `waits_for`: whether he expects to hear of that mate; `stands`: where a living man is now.
    pub(super) fn hears(
        &mut self,
        calls: impl IntoIterator<Item = Said>,
        carries: impl Fn(Vec3) -> bool,
        waits_for: impl Fn(Place) -> bool,
        stands: impl Fn(Place) -> Option<Vec3>,
    ) -> Vec<Said> {
        let mut heard = Vec::new();
        for said in calls {
            // What he says now takes the place of what he said before.
            self.0.retain(|old| old.by != said.by);
            if said.by_radio || carries(said.from) {
                heard.push(said);
            } else if matches!(said.call, Call::Nothing(_) | Call::BreaksOff) && waits_for(said.by) {
                self.0.push(said);
            }
        }
        self.0.retain(|said| {
            let waits = waits_for(said.by);
            let is_back = waits && stands(said.by).is_some_and(&carries);
            if is_back {
                heard.push(*said);
            }
            waits && !is_back
        });
        heard
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MATE: Place = 2;
    const NEAR: Vec3 = Vec3::new(10.0, 0.0, 0.0);
    const FAR: Vec3 = Vec3::new(40.0, 0.0, 0.0);

    fn said(from: Vec3, call: Call) -> Said {
        Said { by: MATE, from, call, by_radio: false, of_ally: false, caused_by: None }
    }

    /// How many calls reach a man at the origin, who hears 25 m far, as the mate is at `at` now.
    fn hears(late: &mut LateWord, calls: &[Said], waits: bool, at: Option<Vec3>) -> usize {
        late.hears(calls.iter().copied(), |from| from.distance_xz(Vec3::ZERO) <= 25.0, |_| waits, |_| at).len()
    }

    #[test]
    fn what_was_said_too_far_off_is_heard_once_the_mate_is_back() {
        let mut late = LateWord::default();
        assert_eq!(hears(&mut late, &[said(FAR, Call::BreaksOff)], true, Some(FAR)), 0);
        assert_eq!(hears(&mut late, &[], true, None), 0, "a dead man comes back to nobody");
        assert_eq!(hears(&mut late, &[], true, Some(NEAR)), 1);
        assert_eq!(hears(&mut late, &[], true, Some(NEAR)), 0, "once");
    }

    #[test]
    fn a_man_who_waits_for_nothing_or_has_heard_newer_is_told_nothing_late() {
        let mut late = LateWord::default();
        assert_eq!(hears(&mut late, &[said(FAR, Call::BreaksOff)], false, Some(NEAR)), 0);
        assert_eq!(hears(&mut late, &[said(FAR, Call::BreaksOff)], true, Some(FAR)), 0);
        assert_eq!(hears(&mut late, &[said(NEAR, Call::BreaksOff)], true, Some(NEAR)), 1, "the newer one alone");
        assert_eq!(hears(&mut late, &[], true, Some(NEAR)), 0);
    }
}

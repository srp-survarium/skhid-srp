//! The match's hit share as the game counts it, by who fired: each crew of bots by the shooter's skill band, and the humans. The
//! counts are the trusted worlds' statistics, events 22 (`BULLET_FIRE`) and 23 (`BULLET_HIT`) of each place, summed over its
//! kits (`match_msgs::snapshot::event`); a world's rise over the world before is put to the place's shooter then: a bot at
//! the skill of its life (`Bot::skill`, set at each spawn), or a human. A count that fell (a place reused by a new entry) starts
//! over from the new value. Counts only: nothing decides by them. The match-end line (`Bots::hit_share_line`) is what the
//! live check of the aim's skill curve reads (the rev-75 PvB test of 2026-11-28: 13.6 / 14.1 / 14.3 % by band, flat).

use super::side::Crew;

/// A shooter's skill band: under 0.45, 0.45 to 0.7, 0.7 and over (the bands of that test's analysis).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Band {
    Low,
    Mid,
    High,
}

impl Band {
    const ALL: [Band; 3] = [Band::Low, Band::Mid, Band::High];

    fn of(skill: f32) -> Self {
        if skill < 0.45 {
            Band::Low
        } else if skill < 0.7 {
            Band::Mid
        } else {
            Band::High
        }
    }

    fn label(self) -> &'static str {
        match self {
            Band::Low => "under 0.45",
            Band::Mid => "0.45-0.7",
            Band::High => "0.7+",
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Who fired a world's new bullets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Shooter {
    Bot { crew: Crew, skill: f32 },
    Human,
}

/// Bullets fired and hits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Tally {
    fired: u64,
    hits: u64,
}

impl Tally {
    fn add(&mut self, fired: u32, hits: u32) {
        self.fired += u64::from(fired);
        self.hits += u64::from(hits);
    }

    fn text(self) -> String {
        if self.fired == 0 {
            return "0/0".to_owned();
        }
        format!("{}/{} {:.1} %", self.hits, self.fired, 100.0 * self.hits as f64 / self.fired as f64)
    }
}

/// The match's tallies.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct HitShare {
    /// Each place's counts at the last world: (fired, hits).
    last: Vec<Option<(u32, u32)>>,
    /// By the bots' crew and band.
    bots: [[Tally; 3]; Crew::MOST],
    humans: Tally,
}

impl HitShare {
    /// A trusted world's counts by place, `(fired, hits)`, and each place's shooter (`None`: an empty place).
    pub(super) fn world(&mut self, counts: &[(u32, u32)], shooter: impl Fn(usize) -> Option<Shooter>) {
        if self.last.len() < counts.len() {
            self.last.resize(counts.len(), None);
        }
        for (place, &(fired, hits)) in counts.iter().enumerate() {
            let before = self.last[place].replace((fired, hits));
            let Some(who) = shooter(place) else {
                continue;
            };
            // The first world, or a count that fell: no rise to put to anyone.
            let Some((fired_before, hits_before)) = before.filter(|&(f, h)| fired >= f && hits >= h) else {
                continue;
            };
            let (fired, hits) = (fired - fired_before, hits - hits_before);
            match who {
                Shooter::Bot { crew, skill } => self.bots[crew.index()][Band::of(skill).index()].add(fired, hits),
                Shooter::Human => self.humans.add(fired, hits),
            }
        }
    }

    /// The tally of a crew's band.
    #[cfg(test)]
    fn bots(&self, crew: Crew, band: Band) -> Tally {
        self.bots[crew.index()][band.index()]
    }

    #[cfg(test)]
    fn humans(&self) -> Tally {
        self.humans
    }

    /// The match-end line, `crews` the match's crews' names (`SideStates::crew_names`).
    pub(super) fn line(&self, crews: impl Iterator<Item = String>) -> String {
        let bots = crews
            .zip(&self.bots)
            .map(|(crew, by_band)| {
                let bands: Vec<String> =
                    Band::ALL.iter().map(|&band| format!("skill {} {}", band.label(), by_band[band.index()].text())).collect();
                format!("{crew}'s bots {}; ", bands.join(", "))
            })
            .collect::<String>();
        format!(
            "hit share as the game counts it (bullets hit / fired, statistics events 23 / 22): {bots}humans {}",
            self.humans.text()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A world's rise goes to the shooter's crew and band at that world; the first world and a fallen count put nothing;
    /// a human's goes to the humans.
    #[test]
    fn each_rise_goes_to_its_shooters_band() {
        let mut share = HitShare::default();
        let mut skill = 0.3;
        let shooter = |skill: f32| {
            move |place: usize| match place {
                0 => Some(Shooter::Human),
                1 => Some(Shooter::Bot { crew: Crew::SECOND, skill }),
                _ => None,
            }
        };
        share.world(&[(10, 2), (5, 1), (9, 9)], shooter(skill));
        assert_eq!(share, HitShare { last: share.last.clone(), ..HitShare::default() }, "the first world puts nothing");
        share.world(&[(20, 6), (25, 4), (9, 9)], shooter(skill));
        assert_eq!(share.humans(), Tally { fired: 10, hits: 4 });
        assert_eq!(share.bots(Crew::SECOND, Band::Low), Tally { fired: 20, hits: 3 });
        skill = 0.8;
        share.world(&[(20, 6), (35, 6), (9, 9)], shooter(skill));
        assert_eq!(share.bots(Crew::SECOND, Band::High), Tally { fired: 10, hits: 2 });
        // A new entry in the place: its counts start again; the next rise counts.
        share.world(&[(20, 6), (3, 0), (9, 9)], shooter(skill));
        share.world(&[(20, 6), (13, 1), (9, 9)], shooter(skill));
        assert_eq!(share.bots(Crew::SECOND, Band::High), Tally { fired: 20, hits: 3 });
        assert_eq!(share.bots(Crew::FIRST, Band::High), Tally::default());
        let line = share.line(["team 0", "team 1"].map(str::to_owned).into_iter());
        assert!(line.contains("team 1's bots skill under 0.45 3/20 15.0 %, skill 0.45-0.7 0/0, skill 0.7+ 3/20 15.0 %"), "{line}");
        assert!(line.ends_with("humans 4/10 40.0 %"), "{line}");
    }

    #[test]
    fn the_bands_split_at_045_and_07() {
        assert_eq!(Band::of(0.3), Band::Low);
        assert_eq!(Band::of(0.45), Band::Mid);
        assert_eq!(Band::of(0.69), Band::Mid);
        assert_eq!(Band::of(0.7), Band::High);
        assert_eq!(Band::of(0.9), Band::High);
    }
}

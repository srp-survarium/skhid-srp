//! Which of the story's characters the players have hurt, as the match's rule sums it: what `on hurt=` waits for.

use mission::Name;
use mission::story::{Happening, Regard};
use mission::Spot;
use mission_rule::{Friendly, grown};

/// The sums as last heard, of every body: whoever comes to be a character's body has sums from before.
#[derive(Default)]
pub(crate) struct Hurts {
    heard: Friendly,
}

impl Hurts {
    /// What has happened since the last sums: each of `bodies`, a character with his body's place in the match, whom a
    /// player's fire, blow or grenade has taken pain off.
    pub fn hear(&mut self, sums: &Friendly, bodies: &[(Name, usize)]) -> Vec<Happening> {
        let mut hurt = vec![false; sums.len()];
        for ((heard, now), hurt) in self.heard.iter_mut().zip(sums).zip(&mut hurt) {
            for (heard, now) in heard.iter_mut().zip(now) {
                let struck = grown(&mut heard.struck, now.struck);
                let burst = grown(&mut heard.burst, now.burst);
                *hurt |= struck > 0 || burst > 0;
            }
        }
        let hurt_ones = bodies.iter().filter(|&&(_, place)| hurt.get(place) == Some(&true));
        let happened = hurt_ones.map(|(name, _)| Happening::Look { at: Spot::Character(name.clone()), how: Regard::Harm });
        happened.collect()
    }
}

#[cfg(test)]
mod tests;

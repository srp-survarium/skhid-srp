//! srp's own player modifiers beside the game's 68 (`docs/notes/srp-modifiers.md`): their kinds,
//! each a key of an item config's `parameters` that exe patch 229 reads from the worn items, and a
//! whole armour set's lines of them ([`SetLines`], `docs/notes/set-bonuses.md`), which srp packs
//! into the kit's modifier [`SET_MODIFIER`] and patch 229 adds to the items'. One definition for
//! the exe's arena and srp's servers. Pure Rust, no game bindings.
#![cfg_attr(not(test), no_std)]

use core::ffi::CStr;

/// srp's modifiers, additive: a kit's value is the sum of its items' and its whole set's (0
/// without one).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SrpModifier {
    /// The trousers' crouch-walk speed (1382-1384): the crouch states' speeds times 1 + it
    /// (patch 228).
    CrouchSpeed,
    /// The trousers' backpedal speed (1392-1394): the backward states' speeds times 1 + it
    /// (patch 228).
    BackpedalSpeed,
    /// The Artifact-master's mark (1350): above 0, its holder's artefacts keep 90 % per
    /// activation, not 80 % (patch 109).
    ArtefactWear,
    /// The Anomalous Force Protein's knockback (1330): a gun-stock kill's ragdoll is pushed
    /// 1 + it times as hard (patch 76, visual only).
    MeleeKnockback,
    /// Body armour's blast protection (1402-1404): a blast's damage to its wearer times
    /// max(0, 1 + it) (patch 229).
    BlastDamage,
    /// The boots' quiet steps (1412-1414): the wearer's steps are heard 1 - it as far, by every
    /// listener (patch 259).
    QuietSteps,
    /// The gloves' rolled change to the duration of a grenade throw (1422-1424).
    GrenadeThrowTime,
    /// The backpacks' ammo crate refill time (1452-1454): a crate's time times max(0, 1 + it)
    /// (patch 229).
    CrateRefillTime,
    /// The Pilgrim container's restoration (1460): the share of full power its holder's worn
    /// artefacts get back per second of game time (patch 109).
    ArtefactRestore,
    /// Full Pilgrim set. Multiplies the power remaining after wear.
    ArtefactPower,
    /// The full suit lets the green medkit and painkiller overlap safely.
    /// One packed step records eligibility. Both medicines retain their usual effects.
    GreenMedkitStack,
    /// What a mission's tough man takes of every hit but a blast's: his damage times 1 + it, on the
    /// head less of a cut ([`hit_damage`], exe patch 229). No item carries it: srp packs it into the
    /// man's kit ([`tough_line`]).
    HitDamage,
}

impl SrpModifier {
    pub const ALL: [SrpModifier; 12] = [
        SrpModifier::CrouchSpeed,
        SrpModifier::BackpedalSpeed,
        SrpModifier::ArtefactWear,
        SrpModifier::MeleeKnockback,
        SrpModifier::BlastDamage,
        SrpModifier::QuietSteps,
        SrpModifier::GrenadeThrowTime,
        SrpModifier::CrateRefillTime,
        SrpModifier::ArtefactRestore,
        SrpModifier::ArtefactPower,
        SrpModifier::GreenMedkitStack,
        SrpModifier::HitDamage,
    ];

    /// Its key in an item config's `parameters` table.
    pub const fn name(self) -> &'static CStr {
        match self {
            SrpModifier::CrouchSpeed => c"srp_crouch_speed_modifier",
            SrpModifier::BackpedalSpeed => c"srp_backpedal_speed_modifier",
            SrpModifier::ArtefactWear => c"srp_artefact_wear_modifier",
            SrpModifier::MeleeKnockback => c"srp_melee_knockback_modifier",
            SrpModifier::BlastDamage => c"srp_blast_damage_modifier",
            SrpModifier::QuietSteps => c"srp_quiet_steps_modifier",
            SrpModifier::GrenadeThrowTime => c"srp_grenade_throw_time_modifier",
            SrpModifier::CrateRefillTime => c"srp_crate_refill_time_modifier",
            SrpModifier::ArtefactRestore => c"srp_artefact_restore_modifier",
            SrpModifier::ArtefactPower => c"srp_artefact_power_modifier",
            SrpModifier::GreenMedkitStack => c"srp_green_medkit_stack_modifier",
            SrpModifier::HitDamage => c"srp_hit_damage_modifier",
        }
    }

    /// Its place in [`Self::ALL`].
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The kind whose key is `key` (`srp_quiet_steps_modifier`).
    pub fn from_key(key: &str) -> Option<SrpModifier> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.name().to_bytes() == key.as_bytes())
    }
}

/// Kit modifier 37, `use_artefact`: no code of the exe reads it and no config sets it
/// (`stamina_and_modifiers.md`, "Not read"). srp puts a whole armour set's [`SetLines`] there.
pub const SET_MODIFIER: usize = 37;

/// A line's value is a whole number of steps: half a percent.
const STEPS_PER_UNIT: f32 = 200.0;
/// A line's bits in the packed modifier: its kind's place + 1 above its steps (a byte).
const LINE_BITS: u32 = 12;
const LINE_MASK: u32 = (1 << LINE_BITS) - 1;
const STEP_BITS: u32 = 8;

// A kind's code (its place + 1) has the four bits above a line's steps.
const _: () = assert!(SrpModifier::ALL.len() < 1 << (LINE_BITS - STEP_BITS));

/// One srp modifier a whole set adds: its kind and its value, a whole number of half percents from
/// -64 % to +63.5 %.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetLine {
    kind: SrpModifier,
    steps: i8,
}

impl SetLine {
    /// `value` of `kind`, when it is a whole number of half percents in the range: else none.
    pub fn new(kind: SrpModifier, value: f32) -> Option<SetLine> {
        let scaled = value * STEPS_PER_UNIT;
        if !scaled.is_finite() {
            return None;
        }
        // To the nearest (no `round` in no_std); `as` saturates far out of the range.
        let rounded = (if scaled < 0.0 { scaled - 0.5 } else { scaled + 0.5 }) as i32;
        let line = SetLine { kind, steps: i8::try_from(rounded).ok()? };
        (line.value() == value).then_some(line)
    }

    pub fn kind(self) -> SrpModifier {
        self.kind
    }

    pub fn value(self) -> f32 {
        f32::from(self.steps) / STEPS_PER_UNIT
    }

    fn bits(self) -> u32 {
        (self.kind.index() as u32 + 1) << STEP_BITS | u32::from(self.steps as u8)
    }

    /// A line's bits: none for 0, else its kind (one of [`SrpModifier::ALL`]) and its steps.
    fn parse(bits: u32) -> Result<Option<SetLine>, Malformed> {
        let code = bits >> STEP_BITS;
        let Some(place) = code.checked_sub(1) else {
            return if bits == 0 { Ok(None) } else { Err(Malformed) };
        };
        let kind = *SrpModifier::ALL.get(place as usize).ok_or(Malformed)?;
        Ok(Some(SetLine { kind, steps: (bits & ((1 << STEP_BITS) - 1)) as u8 as i8 }))
    }
}

/// The most a man can be made tougher: the most that a line holds (-63.5 %).
pub const TOUGH_MOST: f32 = 2.75;
/// A head hit is cut by no more than for a man this tough: a head shot stays worth its aim.
pub const TOUGH_HEAD_MOST: f32 = 1.5;

/// The line of a man who takes `tough` times as many hits (1 to [`TOUGH_MOST`]) before his pools
/// are empty; none for a number outside them, and for one so near 1 that it cuts nothing.
pub fn tough_line(tough: f32) -> Option<SetLine> {
    if !(1.0..=TOUGH_MOST).contains(&tough) {
        return None;
    }
    let steps = ((1.0 - 1.0 / tough) * STEPS_PER_UNIT + 0.5) as i8;
    (steps > 0).then_some(SetLine { kind: SrpModifier::HitDamage, steps: -steps })
}

/// Where a hit lands, as far as toughness tells the body's parts apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Struck {
    /// The head, the brain or the face.
    Head,
    Body,
}

impl Struck {
    /// By the part's name in `human_hit_params`.
    pub fn of(part: &[u8]) -> Struck {
        match part {
            b"head" | b"brain" | b"face" => Struck::Head,
            _ => Struck::Body,
        }
    }
}

/// The damage of a hit that is no blast, before armour, on a player whose kit's
/// [`SrpModifier::HitDamage`] is `sum` (below 0 for a tough man). Exactly `damage` for 0, so that
/// whoever is not tough is hit as ever.
pub fn hit_damage(damage: f32, sum: f32, struck: Struck) -> f32 {
    if sum == 0.0 {
        return damage;
    }
    let factor = (1.0 + sum).max(1.0 / TOUGH_MOST);
    let factor = match struck {
        Struck::Head => factor.max(1.0 / TOUGH_HEAD_MOST),
        Struck::Body => factor,
    };
    damage * factor
}

/// A modifier that holds no packing of [`SetLines`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed;

/// The srp modifiers of a whole armour set: two lines at most, in the set's order. srp packs them
/// into the kit's modifier [`SET_MODIFIER`] as an exact integer below 2^24 ([`Self::modifier`]),
/// each line 12 bits: its kind's place + 1, then its steps as a byte; the first line lowest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SetLines {
    #[default]
    Empty,
    One(SetLine),
    Two(SetLine, SetLine),
}

impl SetLines {
    /// The lines a set may have at most.
    pub const MOST: usize = 2;

    /// `lines` in their order; none for more than [`Self::MOST`].
    pub fn of(lines: &[SetLine]) -> Option<SetLines> {
        match *lines {
            [] => Some(SetLines::Empty),
            [first] => Some(SetLines::One(first)),
            [first, second] => Some(SetLines::Two(first, second)),
            _ => None,
        }
    }

    /// The modifier's value that holds them: 0 for none.
    pub fn modifier(self) -> f32 {
        let packed = match self {
            SetLines::Empty => 0,
            SetLines::One(first) => first.bits(),
            SetLines::Two(first, second) => first.bits() | second.bits() << LINE_BITS,
        };
        packed as f32
    }

    /// The lines the kit's modifier `modifier` holds.
    pub fn parse(modifier: f32) -> Result<SetLines, Malformed> {
        let packed = modifier as u32;
        if packed as f32 != modifier || packed >> (2 * LINE_BITS) != 0 {
            return Err(Malformed);
        }
        let first = SetLine::parse(packed & LINE_MASK)?;
        let second = SetLine::parse(packed >> LINE_BITS)?;
        match (first, second) {
            (None, None) => Ok(SetLines::Empty),
            (Some(first), None) => Ok(SetLines::One(first)),
            (Some(first), Some(second)) => Ok(SetLines::Two(first, second)),
            (None, Some(_)) => Err(Malformed),
        }
    }

    /// These lines and `line` after them; none if there is no room for it.
    pub fn with(self, line: SetLine) -> Option<SetLines> {
        match self {
            SetLines::Empty => Some(SetLines::One(line)),
            SetLines::One(first) => Some(SetLines::Two(first, line)),
            SetLines::Two(..) => None,
        }
    }

    /// What they add to `kind`: its lines' values, the first first.
    pub fn get(self, kind: SrpModifier) -> f32 {
        let value = |line: SetLine| if line.kind == kind { line.value() } else { 0.0 };
        match self {
            SetLines::Empty => 0.0,
            SetLines::One(first) => value(first),
            SetLines::Two(first, second) => value(first) + value(second),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_is_found_by_its_key() {
        for kind in SrpModifier::ALL {
            assert_eq!(SrpModifier::from_key(kind.name().to_str().unwrap()), Some(kind));
        }
        assert_eq!(SrpModifier::from_key("movement_speed_modifier"), None);
        assert_eq!(SrpModifier::from_key("srp_quiet_steps"), None);
    }

    #[test]
    fn a_line_is_a_whole_number_of_half_percents() {
        let quiet = SetLine::new(SrpModifier::QuietSteps, 0.1).unwrap();
        assert_eq!((quiet.kind(), quiet.value()), (SrpModifier::QuietSteps, 0.1));
        for value in [0.075, -0.15, 0.125, 0.635, -0.64, 0.005] {
            assert_eq!(SetLine::new(SrpModifier::BlastDamage, value).map(SetLine::value), Some(value));
        }
        for value in [0.0008, 0.64, -0.645, 1.0, 15.0, f32::NAN, f32::INFINITY] {
            assert_eq!(SetLine::new(SrpModifier::ArtefactRestore, value), None, "{value}");
        }
    }

    #[test]
    fn the_lines_pack_into_one_exact_integer_and_back() {
        let blast = SetLine::new(SrpModifier::BlastDamage, -0.15).unwrap();
        let quiet = SetLine::new(SrpModifier::QuietSteps, 0.1).unwrap();
        let crouch = SetLine::new(SrpModifier::CrouchSpeed, 0.05).unwrap();
        // The values the exe's check (check_srp_modifiers_026g.py) writes into a kit's block.
        assert_eq!(SetLines::One(crouch).modifier(), 266.0);
        assert_eq!(SetLines::Two(crouch, quiet).modifier(), (266 | (6 << 8 | 20) << 12) as f32);
        assert_eq!(SetLines::Empty.modifier(), 0.0);
        for lines in [SetLines::Empty, SetLines::One(blast), SetLines::One(quiet), SetLines::Two(blast, quiet)] {
            let modifier = lines.modifier();
            assert!(modifier < 16_777_216.0);
            assert_eq!(SetLines::parse(modifier), Ok(lines));
        }
        let both = SetLines::Two(blast, quiet);
        assert_eq!((both.get(SrpModifier::BlastDamage), both.get(SrpModifier::QuietSteps)), (-0.15, 0.1));
        assert_eq!(both.get(SrpModifier::CrouchSpeed), 0.0);
        let twice = SetLines::Two(quiet, SetLine::new(SrpModifier::QuietSteps, 0.025).unwrap());
        assert_eq!(twice.get(SrpModifier::QuietSteps), 0.1 + 0.025);
        assert_eq!(SetLines::of(&[blast, quiet, crouch]), None);
        assert_eq!(SetLines::of(&[blast]), Some(SetLines::One(blast)));
    }

    #[test]
    fn a_tough_man_takes_as_many_times_the_hits_as_his_number_says_and_a_head_shot_stays_worth_it() {
        let sum = |tough| tough_line(tough).unwrap().value();
        assert_eq!((sum(2.0), sum(TOUGH_MOST)), (-0.5, -0.635));
        for tough in [1.25, 1.5, 2.0, 2.5, TOUGH_MOST] {
            let taken = hit_damage(1.0, sum(tough), Struck::Body);
            assert!((1.0 / taken - tough).abs() < 0.03, "{tough}: {taken}");
            let head = 1.0 / hit_damage(1.0, sum(tough), Struck::Head);
            assert!(head <= TOUGH_HEAD_MOST + 0.01 && head <= 1.0 / taken + 0.01, "{tough}: {head}");
        }
        for tough in [0.0, 1.0, 1.001, 2.76, f32::NAN] {
            assert_eq!(tough_line(tough), None, "{tough}");
        }
    }

    #[test]
    fn whoever_is_not_tough_takes_the_very_damage_of_the_game() {
        for damage in [0.0, 0.123_456_7, 1.0, 37.5] {
            for struck in [Struck::Head, Struck::Body] {
                assert_eq!(hit_damage(damage, 0.0, struck).to_bits(), damage.to_bits());
            }
        }
    }

    #[test]
    fn the_head_is_the_head_the_brain_and_the_face() {
        for part in ["head", "brain", "face"] {
            assert_eq!(Struck::of(part.as_bytes()), Struck::Head);
        }
        for part in ["body", "front", "back", "right_hand", "pain", ""] {
            assert_eq!(Struck::of(part.as_bytes()), Struck::Body);
        }
    }

    #[test]
    fn a_line_joins_a_sets_lines_while_there_is_room() {
        let tough = tough_line(2.0).unwrap();
        let quiet = SetLine::new(SrpModifier::QuietSteps, 0.1).unwrap();
        assert_eq!(SetLines::Empty.with(tough), Some(SetLines::One(tough)));
        assert_eq!(SetLines::One(quiet).with(tough), Some(SetLines::Two(quiet, tough)));
        assert_eq!(SetLines::Two(quiet, quiet).with(tough), None);
        assert_eq!(SetLines::parse(SetLines::One(tough).modifier()), Ok(SetLines::One(tough)));
    }

    #[test]
    fn green_medkit_eligibility_stays_separate_from_existing_set_effects() {
        let kind = SrpModifier::from_key("srp_green_medkit_stack_modifier").unwrap();
        assert_eq!(kind, SrpModifier::GreenMedkitStack);
        let line = SetLine::new(kind, 0.005).unwrap();
        let marker = SetLines::One(line);
        assert_eq!(marker.modifier(), 2817.0);
        let restored = SetLines::parse(marker.modifier()).unwrap();
        assert_eq!(restored, marker);
        assert_eq!(restored.get(kind), 0.005);
        for other in SrpModifier::ALL {
            if other != kind {
                assert_eq!(restored.get(other), 0.0);
                assert_eq!(SetLines::One(SetLine::new(other, 0.005).unwrap()).get(kind), 0.0);
            }
        }
        assert_eq!(SetLines::Empty.get(kind), 0.0);
    }

    #[test]
    fn a_modifier_that_is_no_packing_is_malformed() {
        // Not a whole number, negative, past 24 bits, a code past the kinds, steps without a kind,
        // a second line without a first.
        let unknown = ((SrpModifier::ALL.len() + 1) << STEP_BITS) as f32;
        for modifier in [0.5, -266.0, 16_777_216.0, f32::NAN, unknown, 20.0, (266 << 12) as f32] {
            assert_eq!(SetLines::parse(modifier), Err(Malformed), "{modifier}");
        }
    }
}

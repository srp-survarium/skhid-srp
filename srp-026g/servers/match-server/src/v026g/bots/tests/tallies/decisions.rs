use super::*;

/// Every input the bots made and every note they wrote, as one number:
/// two runs that decide the same give the same digest. The proof that a
/// change for speed or memory left the bots as they were
/// (`docs/notes/player_bots_mapdata.md` §6).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Decisions {
    pub(crate) digest: mapdata::digest::Digest,
    pub(crate) inputs: u64,
    pub(crate) notes: u64,
}

impl Decisions {
    pub(crate) fn made(&mut self, made: &Made) {
        // The input as a client's message carries it (`wire_input`), not its `Debug` text: renaming a field or changing how
        // a type prints is no decision.
        self.text(&format!("{} {} {}", made.place, made.time, wire_input(&made.input)));
        self.inputs += 1;
    }

    pub(crate) fn note(&mut self, note: &Note) {
        use crate::v026g::bots::NoteKind;
        // [S3] The log's lines by their text, as the digest told them before notes were typed: A285's nav lines, A292's trap
        // notes, nav-team 2b's dead-link list (written with `unstick.dead_links` off as well), the death record's line and that of
        // an artefact offered to nobody.
        let by_text = note.text.starts_with(crate::v026g::bots::nav_log::PREFIX)
            || note.text.starts_with(crate::v026g::bots::traps::tally::PREFIX)
            || note.text.starts_with(crate::v026g::bots::dead_links::PREFIX)
            || note.text.starts_with(crate::v026g::bots::death_log::PREFIX)
            || note.text.starts_with(crate::v026g::bots::holds::PREFIX);
        // [S3] The transition's check: every site that makes a note gave it the kind its text gave it, so the digest's bytes
        // stay as they were. It goes once the digest is typed through and the log's lines may drop their prefixes.
        assert_eq!(note.kind == NoteKind::Log, by_text, "note kind {:?} disagrees with its text: {}", note.kind, note.text);
        // A log line is made from what was already decided: no decision (it leaves the hash as it was).
        if note.kind == NoteKind::Log {
            return;
        }
        // A302's "; placed by <rule>" in a smoke plan's note is the log's too (the rule that already chose the landing).
        let text = without_placed_by(&note.text);
        self.text(&format!("{} {} {}", note.place, note.time, crate::v026g::bots::stuck::without_evidence(&text)));
        self.notes += 1;
    }

    /// With `SRP_TRACE_DECISIONS=<file>`, each line is also appended
    /// there: two runs' files show where they part.
    pub(crate) fn text(&mut self, text: &str) {
        if let Some(path) = std::env::var_os("SRP_TRACE_DECISIONS") {
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .unwrap();
            writeln!(file, "{text}").unwrap();
        }
        self.digest.len(text.len());
        for chunk in text.as_bytes().chunks(8) {
            let mut word = [0u8; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.digest.u64(u64::from_le_bytes(word));
        }
    }

    pub(crate) fn line(&self) -> String {
        format!(
            "decisions {:016x} ({} inputs, {} notes)",
            self.digest.finish(),
            self.inputs,
            self.notes
        )
    }
}

/// A bot's input as the bytes of the client message that would carry it (`survarium::v026g::match_msgs`, ids 0xDC and
/// 0xDD: the id, the tick, the milliseconds when it has them, the rotation's two half floats, the actions), in hex.
fn wire_input(input: &survarium::v026g::match_msgs::PlayerInput) -> String {
    use survarium::v026g::match_msgs::id;
    let mut bytes = vec![if input.time.ms.is_some() { id::INPUT_PRECISE } else { id::INPUT }, input.time.tick];
    bytes.extend(input.time.ms);
    bytes.extend(input.rotation);
    bytes.extend(input.actions.to_le_bytes());
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A smoke plan's note without its A302 clause "; placed by <rule>" (the digest of a run before A302 and after it agree).
fn without_placed_by(text: &str) -> std::borrow::Cow<'_, str> {
    const CLAUSE: &str = "; placed by ";
    match text.find(CLAUSE) {
        Some(at) => {
            let rest = &text[at + CLAUSE.len()..];
            let end = rest.find(';').map_or(text.len(), |e| at + CLAUSE.len() + e);
            std::borrow::Cow::Owned(format!("{}{}", &text[..at], &text[end..]))
        }
        None => std::borrow::Cow::Borrowed(text),
    }
}

#[cfg(test)]
mod placed_by_tests {
    #[test]
    fn the_placed_by_clause_leaves_the_digest_text_as_before_a302() {
        let before = "decides a smoke for CrossLane: the lane of player 3; to land at (1.0, 2.0, 3.0), covering 9.0 m of the line";
        let after = "decides a smoke for CrossLane: the lane of player 3; placed by best_cover; to land at (1.0, 2.0, 3.0), covering 9.0 m of the line";
        assert_eq!(super::without_placed_by(after), before);
        assert_eq!(super::without_placed_by(before), before);
    }

    /// [TR1] A death line leaves the digest and the note count as they were: its text (the speed, the range) is the log's.
    #[test]
    fn a_death_line_leaves_the_digest_as_it_was() {
        use super::{Decisions, Note};
        let mut with = Decisions::default();
        let mut without = Decisions::default();
        let play = Note::decision(3, 1_000, "takes Roam Battery(0) (score 0.50: x)".to_string());
        with.note(&play);
        without.note(&play);
        with.note(&crate::v026g::bots::death_log::note(
            usize::MAX,
            1_500,
            format!("{}bot 3 killed by human 9 at 20.0 m, plain kill; victim standing, 4.2 m/s, Rifle", crate::v026g::bots::death_log::PREFIX),
        ));
        assert_eq!(with.line(), without.line());
        assert_eq!(with.notes, 1);
    }

    /// An input is hashed as its wire bytes: the id, tick, milliseconds when precise, rotation and actions.
    #[test]
    fn an_input_is_hashed_as_its_wire_bytes() {
        use survarium::v026g::match_msgs::{PlayerInput, WireTime};
        let input = PlayerInput { time: WireTime { tick: 7, ms: Some(20) }, rotation: [1, 2, 3, 4], actions: 0x8000_0101 };
        assert_eq!(super::wire_input(&input), "dd07140102030401010080");
        let tick = PlayerInput { time: WireTime { tick: 7, ms: None }, ..input };
        assert_eq!(super::wire_input(&tick), "dc070102030401010080");
    }

    /// [S3] The log modules' notes are the log's ([`crate::v026g::bots::NoteKind::Log`]), whatever their text.
    #[test]
    fn the_log_modules_make_log_notes() {
        use crate::v026g::bots::{NoteKind, dead_links, death_log, holds, nav_log, traps};
        for note in [
            nav_log::note(1, 10, format!("{}fell 2.0 m", nav_log::PREFIX)),
            death_log::note(usize::MAX, 20, format!("{}bot 3 killed", death_log::PREFIX)),
            dead_links::note(usize::MAX, 30, format!("{}5 (Tdm)", dead_links::PREFIX)),
            traps::tally::note(2, 40, format!("{}own trap: x", traps::tally::PREFIX)),
            holds::note(50, format!("{}at x", holds::PREFIX)),
        ] {
            assert_eq!(note.kind, NoteKind::Log, "{}", note.text);
        }
        assert_eq!(super::Note::decision(1, 10, "ends Collect: x".to_string()).kind, NoteKind::Decision);
    }
}

/// How a soak run went.
#[derive(Debug, Default)]
pub(crate) struct Outcome {
    pub(crate) decisions: Decisions,
    pub(crate) winner: Option<Side>,
    pub(crate) end_s: f32,
    /// By crew.
    pub(crate) kills: [u32; 2],
    pub(crate) delivered: [u32; 2],
    pub(crate) stolen: u32,
    pub(crate) taken: u32,
    pub(crate) taken_killed: u32,
    pub(crate) shots: u32,
    pub(crate) hits: u32,
    pub(crate) team_hits: u32,
    pub(crate) team_kills: u32,
    pub(crate) walled: u32,
    pub(crate) hidden: u32,
    /// Sight and aim rays the bots cast (`aimpoint`), per bot and second
    /// of play.
    pub(crate) rays_per_bot_s: f32,
    pub(crate) least_moved_m: f32,
    pub(crate) stuck_notes: usize,
    #[allow(dead_code)]
    pub(crate) notes: Vec<Note>,
    /// Every raid taken (play 24), as it went.
    pub(crate) raids: Vec<RaidRun>,
    pub(crate) carry: CarryTally,
    /// A match of lone players' own counts.
    pub(crate) lone: Option<LoneTally>,
}

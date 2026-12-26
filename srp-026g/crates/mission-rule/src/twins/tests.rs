use super::*;

fn slot(stance: &str, name: &str) -> ClipSlot {
    let row = rows(LIST).find(|row| row.stance == stance && row.name == name).expect(name);
    ClipSlot::new(row.slot).expect("a slot")
}

/// The line of the list with this stance and name, from its length on.
fn rest_of(stance: &str, name: &str) -> &'static str {
    let line = LIST.lines().find(|line| line.split('\t').take(2).eq([stance, name])).expect(name);
    line.splitn(3, '\t').nth(2).expect("a length")
}

/// A man who plays the twin must end, move his hand and show his things as the others do at the same fire.
#[test]
fn every_twin_has_its_plain_clip_with_the_same_length_and_marks() {
    let twins = rows(LIST).filter_map(|row| Some((row.stance, row.name.strip_suffix(SUFFIX)?, row.name)));
    let mut count = 0;
    for (stance, plain, name) in twins {
        assert_eq!(rest_of(stance, name), rest_of(stance, plain), "{name}");
        count += 1;
    }
    assert!(count >= 3);
}

#[test]
fn a_list_without_the_twin_gives_the_plain_clip() {
    const PLAIN: &str = "stand\ta\t100\ncrouch\tb\t100\ncrouch\tc\t100\ncrouch\tb_bulky\t100\n";
    let at = |slot| ClipSlot::new(slot).expect("a slot");
    assert_eq!(twin_in(PLAIN, at(OF_A_STANCE)), Some(at(OF_A_STANCE + 2)));
    assert_eq!(twin_in(PLAIN, at(OF_A_STANCE + 1)), None);
    assert_eq!(twin_in(PLAIN, at(0)), None);
}

#[test]
fn a_bulky_man_plays_the_twin_and_any_other_the_plain_clip() {
    let fire = slot("crouch", "srp_fire_hold");
    let twin = slot("crouch", "srp_fire_hold_bulky");
    assert_eq!(worn(&mut None, fire, 7, || true), twin);
    assert_eq!(worn(&mut None, fire, 7, || false), fire);
    let talk = slot("stand", "srp_talk_long");
    assert_eq!(worn(&mut None, talk, 7, || true), talk);
}

#[test]
fn the_choice_is_made_as_the_clip_starts_and_not_again() {
    let fire = slot("crouch", "srp_fire_hold");
    let mut kept = None;
    assert_eq!(worn(&mut kept, fire, 7, || false), fire);
    assert_eq!(worn(&mut kept, fire, 7, || true), fire);
    assert_eq!(worn(&mut kept, fire, 40, || true), slot("crouch", "srp_fire_hold_bulky"));
}

/// The game gives a man's hands, his thing and his slung gun to the clip only while it knows the clip he plays for a
/// motion's: that is so of a bulky man only if every twin of a named clip is in the set, a later twin too.
#[test]
fn whatever_clip_a_man_is_given_is_one_of_the_motions_clips() {
    let mut twinned = 0;
    for row in rows(LIST) {
        let plain = ClipSlot::new(row.slot).expect("a slot");
        let all = with_twins([plain]);
        for bulky in [false, true] {
            let worn = worn(&mut None, plain, 0, || bulky);
            assert!(all.iter().any(|clip| clip == worn), "{} of a man, bulky: {bulky}", row.name);
        }
        twinned += u32::from(twin(plain).is_some());
    }
    assert!(twinned >= 3);
}

#[test]
fn the_twin_of_a_named_clip_is_named_with_it_and_no_other_clip() {
    let hold = slot("stand", "srp_give_flat_hold");
    let talk = slot("stand", "srp_talk_long");
    let mut wanted = [hold, slot("stand", "srp_give_flat_hold_bulky"), talk];
    wanted.sort_by_key(|clip| clip.get());
    assert!(with_twins([hold, talk]).iter().eq(wanted));
}


/// The game takes a clip by its slot from the list of the man's weapon: each list of motions, the rifles' and each
/// pistol family's, has at every slot the clip that the list of the motions' clips has there, a twin among them.
#[test]
fn every_list_of_motions_has_each_clip_and_each_twin_at_its_slot() {
    const LISTS: [&str; 2] = [
        include_str!("../../../../scripts/content-edit/motions-1.json"),
        include_str!("../../../../scripts/content-edit/pistols-1.json"),
    ];
    let quoted = |line: &'static str, key: &str| line.split_once(key)?.1.split('"').next();
    let entries: std::collections::BTreeMap<_, _> = LISTS
        .iter()
        .flat_map(|list| list.lines())
        .filter_map(|line| {
            let file = quoted(line, "\"file\": \"").filter(|file| file.ends_with("/motions.user_animations"))?;
            Some(((file, quoted(line, "\"path\": \"")?), quoted(line, "\"to\": \"")?))
        })
        .collect();
    let files: std::collections::BTreeSet<_> = entries.keys().map(|&(file, _)| file).collect();
    assert!(files.len() >= 4, "the rifles' list and one for each family of pistols: {files:?}");
    for file in files {
        for Row { slot, name, .. } in rows(LIST) {
            let tables = ["stand", "aimed_stand", "crouch", "aimed_crouch"];
            let path = format!("{}[{}]", tables[usize::from(slot / crate::TABLE)], slot % crate::TABLE);
            let has = entries.get(&(file, path.as_str()));
            assert!(has.is_some_and(|to| to.ends_with(&format!("/{name}"))), "{file} {path}: {name}, not {has:?}");
        }
    }
}

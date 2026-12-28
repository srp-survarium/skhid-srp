use crate::rules::tests::{DIFFICULTIES, broken_with, head};

/// What is told with this `cast` of the small mission and these `rules` in its stage.
fn of_the_cast(cast: &str, rules: &str) -> Vec<String> {
    let cast = format!("format 1\nside hamlet with-players=#true\nside guards\n{cast}\n");
    broken_with("", rules, &[("first/cast.kdl", &cast)])
}

#[test]
fn a_pair_stays_together() {
    let told = |walks: &str| {
        let cast = format!(
            "group watch side=guards {{
    characters 2 look=villager profile=man name=villager
    life {{
        patrol route=round {walks}
    }}
}}"
        );
        of_the_cast(&cast, "")
    };
    let apart = |metres: &str| {
        vec![format!(
            "first/cast.kdl:7: the two of a pair can be {metres} m apart: beyond 10 m the one never misses the other"
        )]
    };
    assert_eq!(told("formation=pair-lead gap=\"3 10\""), [""; 0]);
    assert_eq!(told("formation=pair-lead gap=\"3 10.5\""), apart("10.5"));
    assert_eq!(told("formation=pair-side gap=\"3 12\""), apart("12"));
    assert_eq!(told("formation=single gap=\"3 12\""), [""; 0]);
    assert_eq!(told("formation=pair-lead"), [""; 0]);
}

#[test]
fn a_man_who_turns_round_has_a_reason() {
    let told = |settings: &str, first: &str, last: &str| {
        let routes = format!(
            "format 1
map \"meadow\"
route round{settings} {{
    stop at=bridge{first}
    stop at=tree_1
    stop at=bridge{last}
}}
"
        );
        broken_with("", "", &[("maps/meadow/routes.kdl", &routes)])
    };
    let there_and_back = " loop=#false";
    let looks = " wait=\"5 12\" look=\"tree_1\"";
    let turns = |lines: &[u32]| {
        let told = "a route that goes there and back turns here: it needs wait=, and something to do or to look at";
        let told = lines
            .iter()
            .map(|line| format!("maps/meadow/routes.kdl:{line}: {told}"));
        told.collect::<Vec<_>>()
    };
    assert_eq!(told("", "", ""), [""; 0]);
    assert_eq!(told(" loop=#true", "", ""), [""; 0]);
    assert_eq!(told(there_and_back, "", ""), turns(&[4, 6]));
    assert_eq!(told(there_and_back, looks, ""), turns(&[6]));
    assert_eq!(told(there_and_back, looks, " wait=\"5 12\""), turns(&[6]));
    assert_eq!(told(there_and_back, looks, " look=\"tree_1\""), turns(&[6]));
    for deed in ["look=\"tree_1\"", "gun=up", "pose=sit"] {
        let does = format!(" wait=\"5 12\" {deed}");
        assert_eq!(told(there_and_back, looks, &does), [""; 0], "{deed}");
    }
}

#[test]
fn a_man_turns_round_at_the_end_of_every_way_of_a_fork() {
    let looks = " wait=\"5 12\" look=\"tree_1\"";
    let told = |ways: &str| {
        let routes = format!("format 1\nmap \"meadow\"\nroute round loop=#false {{\n{ways}}}\n");
        let told = broken_with("", "", &[("maps/meadow/routes.kdl", &routes)]);
        let lines = told.iter().map(|told| {
            let place = told.split(": ").next().unwrap();
            let line = place.strip_prefix("maps/meadow/routes.kdl:").unwrap();
            line.parse().unwrap()
        });
        lines.collect::<Vec<u32>>()
    };
    let stop = "stop at=bridge\n";
    let busy = format!("stop at=bridge{looks}\n");
    let fork = |one: &str, other: &str| {
        format!("fork {{\nleg one {{\n{one}}}\nleg other {{\n{other}}}\n}}\n")
    };
    // The first line of a way is the 4th of the file.
    let ends = |last: &str| told(&format!("{busy}{stop}{last}"));
    assert_eq!(ends(&fork(&busy, &busy)), [0; 0]);
    assert_eq!(ends(&fork(&format!("{busy}{stop}"), &busy)), [9]);
    assert_eq!(ends(&fork(&busy, stop)), [11]);
    // He who goes a way without a stop turns at the one before the fork.
    assert_eq!(ends(&fork(&busy, "")), [5]);
    let begins = |first: &str| told(&format!("{first}{stop}{busy}"));
    assert_eq!(begins(&fork(&format!("{stop}{busy}"), &busy)), [6]);
    assert_eq!(begins(&fork(&busy, "")), [11]);
    // One that is both the first and the last is told once.
    assert_eq!(told(&format!("{stop}{}", fork(&busy, ""))), [4]);
}

#[test]
fn everybody_is_somewhere() {
    let men = "    characters 2 look=villager profile=man name=villager\n";
    let porter = "    character porter look=villager profile=man name=villager {\n        starts at=bridge\n    }\n";
    let life = "    life {\n        patrol route=round\n    }\n";
    let told = |settings: &str, people: &str, rules: &str| {
        of_the_cast(
            &format!("group watch side=guards{settings} {{\n{people}}}"),
            rules,
        )
    };
    let nowhere = "first/cast.kdl:4: nothing says where the men of the group 'watch' are: they have no life and no order";
    let order = |who: &str| format!("on entered {{\norder {who} {{\nstay at=bridge\n}}\n}}");
    assert_eq!(told("", men, ""), [nowhere]);
    assert_eq!(told("", &format!("{men}{life}"), ""), [""; 0]);
    assert_eq!(told("", men, &order("watch")), [""; 0]);
    assert_eq!(
        told("", &format!("{porter}{men}"), &order("porter")),
        [nowhere]
    );
    assert_eq!(told("", porter, ""), [""; 0]);
    // Its people come with a wave.
    let mix = "    mix look=villager profile=man name=villager share=1\n";
    assert_eq!(told(" template=#true", mix, ""), [""; 0]);
}

/// The stage orders 'herd', which stands for one of the two groups, by the option that is drawn.
#[test]
fn a_group_that_is_ordered_by_an_alias_has_a_place() {
    let head = "    variant way {
        option left {
            let herd watch
        }
        option right {
            let herd guests
        }
    }
";
    let people = "    characters 2 look=villager profile=man name=villager";
    let cast = format!(
        "format 1
side hamlet with-players=#true
side guards
group watch side=guards {{
{people}
}}
group guests side=guards {{
{people}
}}
group strays side=guards {{
{people}
}}
"
    );
    let rules = "on entered {\norder herd {\nstay at=bridge\n}\n}\non enter=bridge_end {\nwin\n}";
    let told = "first/cast.kdl:10: nothing says where the men of the group 'strays' are: they have no life and no order";
    let files = [("first/cast.kdl", &*cast)];
    assert_eq!(broken_with(head, rules, &files), [told]);
}

#[test]
fn whoever_prefers_a_post_can_come_to_hold_it() {
    let sites = "format 1
map \"meadow\"
site mill center=bridge {
    post door guard prio=1 at=bridge
}
site barn center=tree_1 {
    post stall inside prio=1
}
";
    let told = |life: &str, rules: &str| {
        let cast = format!(
            "format 1
side hamlet with-players=#true
side guards
group watch side=guards {{
    character porter name=villager look=villager profile=man prefers=door
    life {{
        {life}
    }}
}}
"
        );
        let files = [("maps/meadow/sites.kdl", sites), ("first/cast.kdl", &*cast)];
        broken_with("", rules, &files)
    };
    let man =
        |who: &str, site: &str| format!("on entered {{\norder {who} {{\nman site={site}\n}}\n}}");
    let never = |why: &str| {
        vec![format!(
            "first/cast.kdl:5: 'porter' can never take the post 'door': his group {why}"
        )]
    };
    let nowhere = never("lives at no site and is never told to man one");
    let walks = "patrol route=round";
    assert_eq!(told("site mill", ""), [""; 0]);
    assert_eq!(
        told("site barn", ""),
        never("holds the posts of barn alone")
    );
    assert_eq!(told(walks, ""), nowhere);
    for who in ["porter", "watch", "guards"] {
        assert_eq!(told(walks, &man(who, "mill")), [""; 0], "{who}");
    }
    assert_eq!(told("site barn", &man("watch", "mill")), [""; 0]);
    assert_eq!(told(walks, &man("hamlet", "mill")), nowhere);
}

#[test]
fn boss_inside_has_a_boss_to_take_and_a_house_to_take_him_to() {
    let told = |boss: &str, keep: &str, entry: &str| {
        let sites = format!(
            "format 1
map \"meadow\"
site mill center=bridge {{
    post door guard prio=2 at=bridge
    {boss}
    {entry}
    when-wary keep=\"{keep}\" boss-inside=#true
}}
"
        );
        let points = "format 1
map \"meadow\"
point tree_1 x=0 y=0 z=0
point bridge x=5 y=0 z=0
point room x=6 y=0 z=0
respawn-group meadow_start {
    tree_1
}
project \"valley/day\"
";
        broken_with("", "", &[("maps/meadow/sites.kdl", &sites), ("maps/meadow/points.kdl", points)])
    };
    let stays_out = |why: &str| {
        vec![format!(
            "maps/meadow/sites.kdl:7: `boss-inside` takes the holder of the post `boss` into the house, and {why}"
        )]
    };
    let (boss, entry) = ("post boss stand prio=1 at=bridge", "entry at=room");
    assert_eq!(told(boss, "door", entry), [""; 0]);
    assert_eq!(told("", "door", entry), stays_out("this site has no such post"));
    assert_eq!(
        told("post boss inside prio=1", "door", entry),
        stays_out("that post has no point at=")
    );
    assert_eq!(
        told(boss, "door boss", entry),
        stays_out("keep=, man= or leave= names that post too")
    );
    assert_eq!(
        told(boss, "door", ""),
        stays_out("this site has no entry, which is what inside means")
    );
}

#[test]
fn a_camp_has_a_post_for_each_of_its_men() {
    let sites = "format 1
map \"meadow\"
site mill center=bridge {
    post door guard prio=1 at=bridge
    post stall guard prio=1 at=tree_1
    post watch guard prio=1 at=tree_1
    when-wary keep=\"door\" man=\"watch\"
}
";
    let told = |men: &str| {
        let cast = format!(
            "format 1
side hamlet with-players=#true
side guards
group watch side=guards {{
    {men}
    life {{
        site mill
    }}
}}
"
        );
        let files = [("maps/meadow/sites.kdl", sites), ("first/cast.kdl", &*cast)];
        broken_with("", "", &files)
    };
    let crowded = |men: i64| {
        vec![format!(
            "first/cast.kdl:7: 'watch' can have {men} men at the site 'mill', which has posts for 2: a man without a post has no body, and nobody can kill him"
        )]
    };
    let two = "characters 2 look=villager profile=man name=villager";
    assert_eq!(told(two), [""; 0]);
    let three = "characters 3 look=villager profile=man name=villager";
    assert_eq!(told(three), crowded(3));
    // A man who is brought later needs no post at the start.
    let later = format!(
        "{two}\n    character porter name=villager look=villager profile=man {{\n        starts at=bridge body=#false\n    }}"
    );
    let cast = format!(
        "format 1
side hamlet with-players=#true
side guards
group watch side=guards {{
    {later}
    life {{
        site mill
    }}
}}
"
    );
    let files = [("maps/meadow/sites.kdl", sites), ("first/cast.kdl", &*cast)];
    let brought = "on enter=bridge_end {\nbring porter at=bridge\n}";
    assert_eq!(broken_with("", brought, &files), [""; 0]);
}

/// A line may say that the man on the roof sees the gate: every match then has to have him there.
#[test]
fn a_post_that_is_always_manned_has_a_man_in_the_smallest_match() {
    let sites = "format 1
map \"meadow\"
site mill center=bridge {
    post door guard prio=1 at=bridge always=#true
    post stall guard prio=1 at=tree_1 always=#true
    post watch guard prio=1 at=tree_1
}
";
    let told = |men: &str, level: &str| {
        let cast = format!(
            "format 1
side hamlet with-players=#true
side guards
group watch side=guards {{
    {men}
    life {{
        site mill
    }}
}}
"
        );
        let levels = DIFFICULTIES.replace("count=1.0", level);
        let for_two = head("").replace("humans 1 1", "humans 1 2");
        let files = [
            ("first/mission.kdl", &*for_two),
            ("maps/meadow/sites.kdl", sites),
            ("first/cast.kdl", &*cast),
            ("shared/difficulty.kdl", &*levels),
        ];
        broken_with("", "", &files)
    };
    let empty = |men: i64| {
        vec![format!(
            "first/cast.kdl:7: 'watch' can have as few as {men} men at the start, and the site 'mill' has 2 posts that are always manned: one of them would stand empty"
        )]
    };
    let men = |n: &str| format!("characters {n} look=villager profile=man name=villager");
    assert_eq!(told(&men("2"), "count=1.0"), [""; 0]);
    assert_eq!(told(&men("1"), "count=1.0"), empty(1));
    // One player is the fewest: the man who comes with a second one is not there for him.
    assert_eq!(told(&men("1 per-player=1"), "count=1.0"), empty(1));
    // And a level with fewer enemies takes men away.
    assert_eq!(told(&men("2"), "count=0.5"), empty(1));
}

/// Each group alone has too few men for the posts that are always manned, and few enough for all of them.
#[test]
fn the_groups_that_live_at_one_site_are_counted_together() {
    let sites = "format 1
map \"meadow\"
site mill center=bridge {
    post door guard prio=1 at=bridge always=#true
    post stall guard prio=1 at=tree_1 always=#true
    post watch guard prio=1 at=tree_1
}
";
    let told = |[watch, porters]: [i64; 2]| {
        let group = |name: &str, men: i64| {
            format!(
                "group {name} side=guards {{\n    characters {men} look=villager profile=man name=villager\n    life {{\n        site mill\n    }}\n}}\n"
            )
        };
        let sides = "format 1\nside hamlet with-players=#true\nside guards\n";
        let cast = [sides, &group("watch", watch), &group("porters", porters)].concat();
        let files = [("maps/meadow/sites.kdl", sites), ("first/cast.kdl", &*cast)];
        broken_with("", "", &files)
    };
    assert_eq!(told([1, 1]), [""; 0]);
    assert_eq!(told([2, 1]), [""; 0]);
    let crowded = "first/cast.kdl:7: 'watch' and 'porters' can have 4 men at the site 'mill', which has posts for 3: a man without a post has no body, and nobody can kill him";
    assert_eq!(told([2, 2]), [crowded]);
}

#[test]
fn whoever_has_no_body_or_no_place_at_first_is_brought_by_a_line() {
    let told = |man: &str, rules: &str| {
        let cast = format!(
            "format 1
side hamlet with-players=#true
side guards
group strays side=guards {{
    character porter name=villager look=villager profile=man{man}
}}
"
        );
        broken_with("", rules, &[("first/cast.kdl", &cast)])
    };
    let never = "first/cast.kdl:5: 'porter' never comes: he has no body or no place at the start, and no line brings or orders him";
    let later = " {\n        starts at=bridge body=#false\n    }";
    for man in ["", later] {
        assert_eq!(told(man, ""), [never], "{man}");
        for who in ["porter", "strays", "guards"] {
            let rules = format!("on enter=bridge_end {{\nbring {who} at=bridge\n}}");
            assert_eq!(told(man, &rules), [""; 0], "{who}");
        }
    }
    assert_eq!(told(" {\n        starts at=bridge\n    }", ""), [""; 0]);
}

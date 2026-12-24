//! Who holds which post of a site.

use mission::Name;
use mission::map::{Post, Site};

mod table;

pub use table::{PostTable, Posts, Stand};

/// The posts of a site that are not manned only after an alarm, as the file orders them.
pub fn manned_while_calm(site: &Site) -> impl Iterator<Item = &Post> {
    let is_only_when_wary = |name: &Name| site.when_wary.as_ref().is_some_and(|wary| wary.man.contains(name));
    site.posts.iter().filter(move |post| !is_only_when_wary(&post.name))
}

/// The post of each of these men while the site is calm: by the men's order, each given as the post he prefers. None
/// for a man for whom none is left.
///
/// A man gets the post he prefers, if nobody before him does. Then the others take the posts that are left, the one
/// with the highest priority first; of two alike the one that the file names first. A post that is manned only after
/// an alarm is nobody's.
pub fn held<'a>(site: &'a Site, prefers: &[Option<&Name>]) -> Vec<Option<&'a Post>> {
    let mut free: Vec<&Post> = manned_while_calm(site).collect();
    free.sort_by_key(|post| std::cmp::Reverse(post.priority));

    let mut take = |is_his: &dyn Fn(&Post) -> bool| {
        let at = free.iter().position(|post| is_his(post))?;
        Some(free.remove(at))
    };
    let mut held: Vec<Option<&Post>> = prefers
        .iter()
        .map(|prefers| prefers.and_then(|name| take(&|post| post.name == *name)))
        .collect();
    for post in held.iter_mut().filter(|post| post.is_none()) {
        *post = take(&|_| true);
    }
    held
}

#[cfg(test)]
pub(super) mod tests {
    use std::collections::BTreeMap;

    use mission::map::{PostPlace, WhenWary};
    use mission::words::PostKind;

    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).unwrap()
    }

    /// A mill with these posts and priorities, of which `man` are manned only after an alarm.
    pub(in super::super) fn mill(posts: &[(&str, i64)], man: &[&str]) -> Site {
        let post = |&(post, priority): &(&str, i64)| Post {
            name: name(post),
            kind: PostKind::Guard,
            priority,
            always: false,
            weight: 1,
            place: PostPlace::Point(name(post)),
            look: Vec::new(),
            face: None,
            behind: None,
        };
        Site {
            center: name("wheel"),
            posts: posts.iter().map(post).collect(),
            gatherings: BTreeMap::new(),
            reliefs: Vec::new(),
            radio: None,
            alarm: None,
            entries: Vec::new(),
            when_wary: Some(WhenWary {
                keep: Vec::new(),
                man: man.iter().map(|post| name(post)).collect(),
                leave: Vec::new(),
                pairs: false,
                boss_inside: false,
            }),
        }
    }

    /// The posts that men with these preferences hold, `-` for none.
    fn hold(site: &Site, prefers: &[Option<&str>]) -> Vec<String> {
        let prefers: Vec<Option<Name>> = prefers.iter().map(|post| post.map(name)).collect();
        let prefers: Vec<Option<&Name>> = prefers.iter().map(Option::as_ref).collect();
        let told = |post: Option<&Post>| post.map_or("-".to_owned(), |post| post.name.to_string());
        held(site, &prefers).into_iter().map(told).collect()
    }

    #[test]
    fn the_most_important_posts_are_held_first_and_nobody_shares_one() {
        let mill = mill(
            &[("loft", 5), ("door", 40), ("weir", 20), ("yard", 20)],
            &[],
        );
        assert_eq!(hold(&mill, &[None; 3]), ["door", "weir", "yard"]);
        assert_eq!(
            hold(&mill, &[None; 5]),
            ["door", "weir", "yard", "loft", "-"]
        );
    }

    #[test]
    fn a_man_holds_the_post_he_prefers_and_the_second_who_does_takes_another() {
        let mill = mill(&[("door", 40), ("weir", 20), ("loft", 5)], &[]);
        assert_eq!(hold(&mill, &[None, Some("loft")]), ["door", "loft"]);
        assert_eq!(
            hold(&mill, &[None, Some("door"), Some("door")]),
            ["weir", "door", "loft"]
        );
    }

    #[test]
    fn a_post_for_after_an_alarm_is_nobodys_while_it_is_calm() {
        let mill = mill(&[("door", 40), ("roof", 35), ("loft", 5)], &["roof"]);
        assert_eq!(
            hold(&mill, &[None, Some("roof"), None]),
            ["door", "loft", "-"]
        );
    }
}

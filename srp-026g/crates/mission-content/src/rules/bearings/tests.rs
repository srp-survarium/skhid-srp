use crate::compile::tests::{compiled, texts};

/// What is told of the small mission with these files besides, or in place of others.
fn told(files: &[(&str, &str)]) -> Vec<String> {
    let mut texts = texts();
    texts.extend(files.iter().map(|&(path, text)| (path.to_owned(), text.to_owned())));
    compiled(&texts).err().unwrap_or_default()
}

/// The same with a pastime in which each man holds himself as `each` says.
fn of_a_pastime(each: &str) -> Vec<String> {
    let motions = "format 1\npose sit clip=\"sit_idle\"\npose idle\n";
    let props = "format 1\nprop cigarette hand model=\"relay\"\nprop sheet hand model=\"papers\"\nprop parcel hand model=\"papers\"\n";
    let pastimes = format!("format 1\npastime smoke men=\"2 2\" lasts=\"30 60\" {{\n    each {each}\n}}\n");
    told(&[("shared/motions.kdl", motions), ("shared/props.kdl", props), ("shared/pastimes.kdl", &pastimes)])
}

#[test]
fn what_each_of_a_pastime_holds_and_where_his_gun_is_can_be_shown() {
    let refused = |why: &str| vec![format!("shared/pastimes.kdl:3: {why}")];
    assert_eq!(of_a_pastime("pose=sit gun=down holding=cigarette"), [""; 0]);
    assert_eq!(of_a_pastime("pose=idle gun=ready"), [""; 0]);
    let up = "gun=up: the game has no clip for it; a calm man has his gun low (gun=down)";
    assert_eq!(of_a_pastime("pose=idle gun=up"), refused(up));
    assert_eq!(of_a_pastime("pose=idle gun=hidden"), refused("gun=hidden would take a calm man out of his group's alarm"));
    assert_eq!(of_a_pastime("pose=sit gun=ready"), refused("gun=ready in a pose with a clip: the games play it for a calm man only"));
    let bare = "holding= in a pose without a clip: nothing shows the thing in his hand";
    assert_eq!(of_a_pastime("pose=idle holding=cigarette"), refused(bare));
    assert_eq!(of_a_pastime("pose=sit holding=parcel"), refused("holding= names a thing that the game has no model of"));
}

#[test]
fn a_stops_gun_is_low_or_ready() {
    let of_a_stop = |says: &str| {
        let routes = format!("format 1\nmap \"meadow\"\nroute round loop=#true {{\n    stop at=bridge {says}\n    stop at=tree_1\n}}\n");
        told(&[("maps/meadow/routes.kdl", &routes)])
    };
    let refused = |why: &str| vec![format!("maps/meadow/routes.kdl:4: {why}")];
    assert_eq!(of_a_stop("gun=down"), [""; 0]);
    assert_eq!(of_a_stop("gun=ready"), [""; 0]);
    let up = "gun=up: the game has no clip for it; a calm man has his gun low (gun=down)";
    assert_eq!(of_a_stop("gun=up"), refused(up));
    assert_eq!(of_a_stop("gun=hidden"), refused("gun=hidden would take a calm man out of his group's alarm"));
    let busy = "gun=ready at a stop with do= or meet: he is not shown calm there, and makes no motion";
    assert_eq!(of_a_stop("gun=ready meet=#true"), refused(busy));
}

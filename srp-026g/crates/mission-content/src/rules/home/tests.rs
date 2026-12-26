use super::super::tests::broken_with;

#[test]
fn only_a_group_that_holds_a_site_stays_home() {
    let cast = "format 1\nside hamlet with-players=#true\nside guards\ngroup watch side=guards stays-home=#true {\n    characters 2 look=villager profile=man name=villager\n    life {\n        patrol route=round\n    }\n}\n";
    let told = broken_with("", "", &[("first/cast.kdl", cast)]);
    assert!(told.iter().any(|told| told.contains("first/cast.kdl:4: 'watch' is to stay home and holds no site")), "{told:?}");
}

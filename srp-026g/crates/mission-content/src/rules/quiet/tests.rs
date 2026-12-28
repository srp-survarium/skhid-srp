use crate::files::tests::files;
use crate::rules::tests::broken_with;

#[test]
fn only_a_man_who_holds_his_fire_leads_the_quiet_way() {
    let order = "    on enter=bridge_end {\n        order porter {\n            walk route=round how=quiet\n        }\n    }";
    let told = |profiles: &str| {
        let texts = files();
        let profiles = format!("{}{profiles}", texts["shared/profiles.kdl"].replace("profile man {\n}\n", ""));
        broken_with("", order, &[("shared/profiles.kdl", &profiles)])
    };
    let shoots = told("profile man {\n}\n");
    assert!(shoots.len() == 1 && shoots[0].contains("'porter' is to lead quietly, and opens fire by himself"), "{shoots:?}");
    assert_eq!(told("profile man {\n    fight fire=with-humans\n}\n"), Vec::<String>::new());
}

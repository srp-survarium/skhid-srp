//! Exercise the capture writer with a composed server database, including new maps.
//! SRP_GAME_DATA=<server-game-data.db> cargo test -p match-server --test map_replays -- --ignored

use match_server::v026g::{sur, sur_convert};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::maps::{self, GameMode, MatchMap};
use survarium::v026g::match_msgs::static_info;
use survarium::v026g::{game_data, lzma2};

#[test]
#[ignore = "requires SRP_GAME_DATA from a content build"]
fn the_client_options_and_config_round_trip_for_every_playable_map() {
    game_data::init().unwrap();
    let mut count = 0;
    for row in maps::playable() {
        let map = MatchMap::of(row.id).unwrap();
        let file = sur_convert::of_map(map, 60_000).unwrap_or_else(|e| panic!("{}: {e}", row.config));
        let chunks = sur::chunks(&file).unwrap();
        let unpack = |id| {
            let (_, bytes) = chunks.iter().find(|(kind, _)| *kind == id).unwrap();
            lzma2::unpack(bytes, sur::MAX_DECODED).unwrap()
        };
        let options = unpack(sur::chunk::OPTIONS);
        let parsed = static_info::parse_options(&options, Dictionary::shared()).unwrap();
        assert_eq!(parsed.map, map);
        assert_eq!(parsed.ladder.is_some(), map.mode() == GameMode::ArmsRace);
        assert_eq!(&unpack(sur::chunk::CONFIG)[4..], sur_convert::config(row.config).unwrap());
        count += 1;
    }
    assert!(count > 0);
    println!("Verified options and config for {count} playable maps");
}

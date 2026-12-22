//! Every client→server message, from bytes laid out by hand
//! (`lobby_requests.md` §1..§3, `social.md` §1.5 and §3.3).

use super::super::requests::*;
use super::h;

/// Parses `id body`.
#[track_caller]
fn read(text: &str) -> ClientMessage {
    let bytes = h(text);
    parse(bytes[0], &bytes[1..]).unwrap_or_else(|error| panic!("{text}: {error}"))
}

use ClientMessage as M;

#[test]
fn player_comments_accept_only_the_seven_menu_choices() {
    let choices = [
        (1, 1, PlayerComment::BotOrCheater),
        (1, 2, PlayerComment::Swearing),
        (1, 3, PlayerComment::UnsportingBehavior),
        (1, 4, PlayerComment::AccountTrading),
        (2, 1, PlayerComment::Friendly),
        (2, 2, PlayerComment::GoodPlayer),
        (2, 3, PlayerComment::BornLeader),
    ];
    for kind in (0..=u8::MAX).filter(|&kind| kind != super::super::CHAT_MUTE_ACTION) {
        for reason in 0..=u8::MAX {
            let parsed = parse(0x49, &[5, 3, b'B', b'o', b'b', kind, reason]);
            match choices.iter().find(|(k, r, _)| (*k, *r) == (kind, reason)) {
                Some((_, _, comment)) => {
                    assert_eq!(comment.wire(), (kind, reason));
                    assert_eq!(
                        parsed,
                        Ok(M::CommentAboutUser {
                            nickname: "Bob".into(),
                            comment: *comment,
                        })
                    );
                }
                None => assert_eq!(parsed, Err(ParseError::InvalidComment { kind, reason })),
            }
        }
    }
    assert!(matches!(
        parse(0x49, &[5, 3, b'B', b'o', b'b', 1]),
        Err(ParseError::Truncated { .. })
    ));
}

#[test]
fn chat_mute_extension_is_typed_and_rejects_unknown_modes() {
    use super::super::ChatMuteMode::{Hidden, Placeholder};
    for (wire, mode) in [
        ("49 05 'Bob' FE 00", None),
        ("49 05 'Bob' FE 01", Some(Hidden)),
        ("49 05 'Bob' FE 02", Some(Placeholder)),
    ] {
        assert_eq!(
            read(wire),
            M::SetChatMute {
                nickname: "Bob".into(),
                mode
            }
        );
    }
    let bytes = h("49 05 'Bob' FE 03");
    assert!(parse(bytes[0], &bytes[1..]).is_err());
}

#[test]
fn sign_in_and_play() {
    assert_eq!(
        read("2E 78563412 FF"),
        M::SignIn {
            session_id: 0x12345678,
            need_shop_items: true
        }
    );
    assert_eq!(
        read("2E 01000000 00"),
        M::SignIn {
            session_id: 1,
            need_shop_items: false
        }
    );
    assert_eq!(read("2F 02000000"), M::Play { kit_id: 2 });
    assert_eq!(read("30 02000000"), M::ClanPlay { kit_id: 2 });
    assert_eq!(
        read("31 07000000 00"),
        M::Leave {
            order_id: 7,
            left_match: false
        }
    );
    assert_eq!(
        read("31 FFFFFFFF FF"),
        M::Leave {
            order_id: u32::MAX,
            left_match: true
        }
    );
    assert_eq!(read("32 00 00"), M::AfterSignIn { flag: false });
    assert_eq!(read("32 00 FF"), M::AfterSignIn { flag: true });
}

#[test]
fn queries_skip_their_leading_zero() {
    assert_eq!(
        read("34 00 05000000 09000000"),
        M::QuerySquadMember {
            account_id: 5,
            kit_id: 9
        }
    );
    assert_eq!(read("37 00"), M::QuerySkills);
    assert_eq!(read("39 00"), M::QueryReputations);
    assert_eq!(
        read("3B 00 14000000 0A"),
        M::QueryRanking {
            start: 20,
            count: 10
        }
    );
    assert_eq!(read("3C 00"), M::QueryQuests);
    assert_eq!(
        read("3D 00 05000000 23010000"),
        M::QueryPlayerDetails {
            player_id: 5,
            match_id: 0x123
        }
    );
    assert_eq!(read("3E 00"), M::QueryServices);
    assert_eq!(read("40 00"), M::QueryUnlockedFactions);
    assert_eq!(
        read("41 00 23010000"),
        M::QueryMatchStats { match_id: 0x123 }
    );
    assert_eq!(read("42 00 07000000"), M::QueryDrop { drop_id: 7 });
    assert_eq!(read("43 00"), M::QueryDailyBonus);
    // No leading zero: the byte is the language.
    assert_eq!(read("45 02"), M::QueryVideoLink { language: 2 });
}

#[test]
fn inventory_actions() {
    // `46 00`: kit, `u8 n`, n x 16 bytes.
    assert_eq!(
        read(
            "46 00 01000000 02
             09000000 1200 64 07 01000000 00000000
             0A000000 3200 08 64 32000000 96000000"
        ),
        M::MoveItems {
            kit_id: 1,
            moves: vec![
                Relocation {
                    item_id: 9,
                    dict_id: 18,
                    source_slot: INVENTORY_SLOT,
                    target_slot: 7,
                    count: 1,
                    count_in_inventory: 0,
                },
                Relocation {
                    item_id: 10,
                    dict_id: 50,
                    source_slot: 8,
                    target_slot: INVENTORY_SLOT,
                    count: 50,
                    count_in_inventory: 150,
                },
            ],
        }
    );
    assert_eq!(
        read("46 00 01000000 00"),
        M::MoveItems {
            kit_id: 1,
            moves: Vec::new()
        }
    );
    // `46 01`: the 8 zero bytes are part of it.
    assert_eq!(
        read("46 01 01000000 02000000 03000000 04 0000000000000000"),
        M::AttachUpgrade {
            kit_id: 1,
            a0: 2,
            a1: 3,
            a2: 4
        }
    );
    assert_eq!(
        read("46 02 01000000 05000000 06000000"),
        M::DetachUpgrade {
            kit_id: 1,
            upgrade_item_id: 5,
            host_item_id: 6
        }
    );
    // A stock client's `46 02` names no host (patch 30 adds it): host 0,
    // the first item holding the upgrade. Cut inside the upgrade: short.
    assert_eq!(
        read("46 02 01000000 05000000"),
        M::DetachUpgrade {
            kit_id: 1,
            upgrade_item_id: 5,
            host_item_id: 0
        }
    );
    let short = h("46 02 01000000 0500");
    assert_eq!(
        parse(short[0], &short[1..]),
        Err(ParseError::Truncated { id: 0x46 })
    );
    assert_eq!(
        read("46 03 05000000 23010000"),
        M::UseDropCard { a0: 5, a1: 0x123 }
    );
    // No usable items: the one-day premium voucher is gone.
    assert_eq!(
        parse(0x46, &h("04 05000000")),
        Err(ParseError::UnknownSubType { id: 0x46, sub: 4 })
    );
    assert_eq!(
        read("46 05 01000000 05000000 02000000 0807060504030201"),
        M::ApplyDecal {
            kit_id: 1,
            item_id: 5,
            a: 2,
            value: 0x0102030405060708
        }
    );
    assert_eq!(read("46 06 05000000"), M::OpenReroll { item_id: 5 });
    assert_eq!(read("46 0B 05000000"), M::SwitchForm { item_id: 5 });
    assert_eq!(
        read("46 0C 05000000 06 D0BFD0B5D180"),
        M::RenameItem {
            item_id: 5,
            name: "пер".into()
        }
    );
    assert_eq!(
        read("46 0D 03000000 07 536E6970657273"),
        M::RenameLoadout {
            loadout: super::super::presets::Loadout::from_number(3).unwrap(),
            name: "Snipers".into()
        }
    );
    for number in [0u8, 6] {
        assert_eq!(
            parse(0x46, &[0x0D, number, 0, 0, 0, 1, b'x']),
            Err(ParseError::NoSuchLoadout(u32::from(number)))
        );
    }
    assert_eq!(
        read("46 07 05000000 1A040000 FF"),
        M::RerollModifier {
            item_id: 5,
            modification_id: 1050,
        }
    );
    assert_eq!(
        read("46 08 05000000 1A040000 1B040000"),
        M::ChooseModifier {
            item_id: 5,
            old_modification_id: 1050,
            new_modification_id: 1051
        }
    );
    assert_eq!(
        read("46 09 05000000 06000000 00"),
        M::Craft { a0: 5, a1: 6 }
    );
    // The stock windows' "paid in gold" byte is read and changes nothing.
    assert_eq!(
        read("46 09 05000000 06000000 01"),
        M::Craft { a0: 5, a1: 6 }
    );
    assert_eq!(read("46 0A"), M::TutorialWeaponChosen);
}

#[test]
fn shop_actions() {
    // `u16 dict, u32 count, u8 faction, u8 00, u8 target slot, u32 kit`.
    assert_eq!(
        read("47 00 3200 03000000 00 00 64 01000000"),
        M::Buy {
            dict_id: 50,
            count: 3,
            faction: 0,
            target_slot: INVENTORY_SLOT,
            kit_id: 1
        }
    );
    assert_eq!(
        read("47 01 0A000000 02000000"),
        M::Sell {
            item_id: 10,
            amount: 2
        }
    );
    assert_eq!(
        read("47 02 07000000 00000000 00000000"),
        M::BuyOffer { offer_id: 7 }
    );
    // No repair: srp has none.
    assert_eq!(
        parse(0x47, &h("03 09000000 00")),
        Err(ParseError::UnknownSubType { id: 0x47, sub: 3 })
    );
    // No exchange: gold is gone.
    assert_eq!(
        parse(0x47, &h("04 64000000")),
        Err(ParseError::UnknownSubType { id: 0x47, sub: 4 })
    );
    // No premium account: its offers' answers are not read.
    assert_eq!(
        parse(
            0x47,
            &h("05 01000000 0000003F 02000000 03000000 04000000 02")
        ),
        Err(ParseError::UnknownSubType { id: 0x47, sub: 5 })
    );
    assert_eq!(
        parse(0x47, &h("06 01000000 0000803E")),
        Err(ParseError::UnknownSubType { id: 0x47, sub: 6 })
    );
}

#[test]
fn skills() {
    // `u8 n`, n x {u16 skill, u8 points}: no kit id, no perks.
    assert_eq!(
        read("48 00 02 6500 02 D100 01"),
        M::SetSkills {
            skills: vec![(101, 2), (209, 1)],
            set: Vec::new()
        }
    );
    assert_eq!(read("48 00 00"), M::SetSkills { skills: Vec::new(), set: Vec::new() });
    assert_eq!(read("48 01 01 00"), M::ResetSkills { branch: 1 });
    assert_eq!(read("48 01 01 01"), M::ResetSkills { branch: 1 });
}

#[test]
fn kit_and_account_actions() {
    assert_eq!(
        read("49 00 02000000 'Sniper'"),
        M::RenameKit {
            kit_id: 2,
            name: "Sniper".into()
        }
    );
    assert_eq!(read("49 02 02000000"), M::SetActiveKit { kit_id: 2 });
    assert_eq!(
        read("49 03 'Alice'"),
        M::CheckNickname {
            nickname: "Alice".into()
        }
    );
    assert_eq!(
        read("49 04 'Alice' 4D000000"),
        M::ChangeNickname {
            nickname: "Alice".into()
        }
    );
    assert_eq!(
        read("49 05 'Bob' 01 02"),
        M::CommentAboutUser {
            nickname: "Bob".into(),
            comment: PlayerComment::Swearing
        }
    );
    assert_eq!(read("49 24 00"), M::HideVideoLink);
}

#[test]
fn clan_requests() {
    use ClanRequest as C;
    let clan = |text: &str| match read(text) {
        M::Clan(request) => request,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        clan("49 06 'Wolves' 'WLF'"),
        C::ReserveName {
            name: "Wolves".into(),
            tag: "WLF".into()
        }
    );
    assert_eq!(clan("49 07"), C::Create);
    assert_eq!(
        clan("49 08 'Wolves'"),
        C::CheckName {
            name: "Wolves".into()
        }
    );
    assert_eq!(clan("49 09 'WLF'"), C::CheckTag { tag: "WLF".into() });
    assert_eq!(
        clan("49 0A 07000000 01"),
        C::AnswerInvite {
            inviter_id: 7,
            answer: 1
        }
    );
    assert_eq!(
        clan("49 0B 'Bob'"),
        C::InviteSent {
            target_name: "Bob".into()
        }
    );
    assert_eq!(clan("49 0C 05000000"), C::BuyRegistration { value: 5 });
    assert_eq!(clan("49 0D"), C::LeaveOrDisband);
    assert_eq!(clan("49 0E 04"), C::QueryInfo { what: 4 });
    assert_eq!(
        clan("49 0F 'Bob'"),
        C::Invite {
            target_name: "Bob".into()
        }
    );
    assert_eq!(
        clan("49 10 01 01 02"),
        C::SetPermission {
            rank: 1,
            permission: 2,
            value: 1
        }
    );
    assert_eq!(
        clan("49 11 07000000 01"),
        C::ChangeRank {
            account_id: 7,
            up: true
        }
    );
    assert_eq!(clan("49 12 07000000"), C::AskRankUp { account_id: 7 });
    assert_eq!(clan("49 13 07000000"), C::Kick { account_id: 7 });
    assert_eq!(
        clan("49 14 'Chief'"),
        C::CreateRank {
            name: "Chief".into()
        }
    );
    assert_eq!(clan("49 15 03"), C::RemoveRank { rank: 3 });
    // `u16 count` and UTF-16LE units: two Cyrillic letters.
    assert_eq!(
        clan("49 16 0200 3E04 3A04"),
        C::SetDailyMessage {
            text: "\u{43E}\u{43A}".into()
        }
    );
    assert_eq!(clan("49 17"), C::CreateTeam);
    assert_eq!(clan("49 18"), C::AskToJoinTeam);
    assert_eq!(
        clan("49 19 'Bob'"),
        C::InviteToTeam {
            target_name: "Bob".into()
        }
    );
    assert_eq!(
        clan("49 1A 07000000 00"),
        C::AnswerTeamInvite {
            inviter_id: 7,
            answer: 0
        }
    );
    assert_eq!(clan("49 1B"), C::LeaveTeam);
    assert_eq!(clan("49 1C"), C::DisbandTeam);
    assert_eq!(
        clan("49 1D 'Bob' 02"),
        C::SetTeamMemberStatus {
            member_name: "Bob".into(),
            status: 2
        }
    );
    assert_eq!(clan("49 1E"), C::OustCommander);
    assert_eq!(
        clan("49 1F 'Bob'"),
        C::RemoveTeamMember {
            member_name: "Bob".into()
        }
    );
    assert_eq!(clan("49 20 FF"), C::SoldierReady { ready: true });
    assert_eq!(clan("49 21 01"), C::CommanderReady { ready: true });
    assert_eq!(
        clan("49 22 'Bob'"),
        C::SetTeamCommander {
            member_name: "Bob".into()
        }
    );
    assert_eq!(clan("49 23"), C::MatchClosed);
}

#[test]
fn squad_and_quest_actions() {
    assert_eq!(read("4A 01"), M::DisbandSquad);
    assert_eq!(
        read("4A 02 'Bob'"),
        M::AddSquadMember { name: "Bob".into() }
    );
    assert_eq!(read("4A 03 07000000"), M::DropSquadMember { account_id: 7 });
    assert_eq!(read("4A 04"), M::LeaveSquad);
    assert_eq!(read("4B 00 03"), M::ChooseQuestFaction { faction: 3 });
    assert_eq!(read("4B 01 02"), M::TutorialStep { step: 2 });
    assert_eq!(read("4B 02"), M::SkipTutorial);
}

/// The results' menu sends a clan member's name as its row shows it,
/// `[TAG] name`: add to friends, ignore, a report or praise all name the
/// player, not the shown form.
#[test]
fn a_target_shown_with_its_clan_tag_is_the_player() {
    assert_eq!(
        read("4D 00000000 '[ARTS] Strelok_NK' 00 00"),
        M::Important {
            target_name: "Strelok_NK".into(),
            kind: 0,
            text: String::new(),
            extra: None
        }
    );
    assert_eq!(
        read("4E 04 '[A B] Troll'"),
        M::Friendship(FriendshipAction::IgnoreByName {
            name: "Troll".into()
        })
    );
    assert_eq!(
        read("49 05 '[ARTS] Bob' 02 02"),
        M::CommentAboutUser {
            nickname: "Bob".into(),
            comment: PlayerComment::GoodPlayer
        }
    );
    assert_eq!(
        read("4C 00000000 '[ARTS] Bob' 04 'psst'"),
        M::ChatText {
            channel_id: 0,
            receiver: "Bob".into(),
            channel: 4,
            body: "psst".into()
        }
    );
    // A name with brackets but no tag before a blank is the name.
    assert_eq!(
        read("4E 04 '[Bob]'"),
        M::Friendship(FriendshipAction::IgnoreByName {
            name: "[Bob]".into()
        })
    );
}

#[test]
fn chat_messages() {
    // `u32 channel id, string receiver, u8 channel, string body`.
    assert_eq!(
        read("4C 01000000 00 01 'hello'"),
        M::ChatText {
            channel_id: 1,
            receiver: String::new(),
            channel: 1,
            body: "hello".into()
        }
    );
    assert_eq!(
        read("4C 00000000 'Bob' 04 'psst'"),
        M::ChatText {
            channel_id: 0,
            receiver: "Bob".into(),
            channel: 4,
            body: "psst".into()
        }
    );
    // `u32 0, string target, u8 type, string text`.
    assert_eq!(
        read("4D 00000000 'Bob' 02 'invite'"),
        M::Important {
            target_name: "Bob".into(),
            kind: 2,
            text: "invite".into(),
            extra: None
        }
    );
    assert_eq!(
        read("4D 00000000 'Bob' 00 00"),
        M::Important {
            target_name: "Bob".into(),
            kind: 0,
            text: String::new(),
            extra: None
        }
    );
    // The long form of a clan invite ends with a u32.
    assert_eq!(
        read("4D 00000000 'Bob' 07 'Wolves' 05000000"),
        M::Important {
            target_name: "Bob".into(),
            kind: 7,
            text: "Wolves".into(),
            extra: Some(5)
        }
    );
    use FriendshipAction as F;
    assert_eq!(
        read("4E 02 07000000"),
        M::Friendship(F::RemoveFriend { account_id: 7 })
    );
    assert_eq!(
        read("4E 03 07000000"),
        M::Friendship(F::Ignore { account_id: 7 })
    );
    assert_eq!(
        read("4E 04 'Troll'"),
        M::Friendship(F::IgnoreByName {
            name: "Troll".into()
        })
    );
    assert_eq!(
        read("4E 05 07000000"),
        M::Friendship(F::StopIgnoring { account_id: 7 })
    );
    assert_eq!(
        read("4E 06 'Bo'"),
        M::Friendship(F::FindPlayers { name: "Bo".into() })
    );
    // A search whose text is a room create is that create (`rooms::RoomCreate`), a bad one
    // refused, never a search.
    use crate::v026g::lobby::rooms::{BadCreate, PoolPick, PrivateKind, RoomCreate};
    assert_eq!(
        read("4E 06 'S1C;P0042;5'"),
        M::RoomCreate(Ok(RoomCreate {
            pin: Some(42),
            kind: PrivateKind::Players,
            pool: PoolPick::default().with(0).with(2),
        }))
    );
    assert_eq!(read("4E 06 'S1C;P42;5'"), M::RoomCreate(Err(BadCreate)));
    // 10 x u32 by channel number, then the language.
    assert_eq!(
        read(
            "4F 00000000 01000000 FFFFFFFF 00000000 01000000
                00000000 00000000 00000000 55000000 00000000 02"
        ),
        M::Subscribe {
            channel_ids: [0, 1, u32::MAX, 0, 1, 0, 0, 0, 0x55, 0],
            language: 2
        }
    );
    assert_eq!(
        read("50 01100000 01"),
        M::ImportantRead {
            message_id: 0x1001,
            answer: 1
        }
    );
}

#[test]
fn live_reticle_identifies_its_acquisition_without_an_account_or_inventory_item() {
    let bytes = h("0E 07 00 00 80 0A 03 2A 00 00 00 34 12 02 01 04 0A");
    let M::MatchReticle { seed, mark } = parse(0x46, &bytes).unwrap() else { panic!() };
    assert_eq!(seed, 0x8000_0007);
    assert_eq!(mark.request(seed).as_slice(), bytes);
    assert_eq!(mark.dict, 0x1234);
    assert_eq!(mark.numbers, [2, 1, 4, 10]);
    for (at, bad) in [(5, 9), (6, 8)] {
        let mut malformed = bytes.clone();
        malformed[at] = bad;
        assert_eq!(parse(0x46, &malformed), Err(ParseError::InvalidMatchReticle));
    }
}

#[test]
fn what_is_not_a_client_message_is_refused() {
    // Ids the client never makes, and ids of the other direction.
    for id in id::NEVER_SENT
        .into_iter()
        .chain([0x00, 0x2D, 0x51, 0x80, 0xFF])
    {
        assert_eq!(parse(id, &[0]), Err(ParseError::UnknownId(id)), "{id:#04X}");
    }
    // Every other id in the client's range is read.
    for id in 0x2E..=0x50_u8 {
        if !id::NEVER_SENT.contains(&id) {
            assert!(
                !matches!(parse(id, &[]), Err(ParseError::UnknownId(_))),
                "{id:#04X}"
            );
        }
    }
    assert_eq!(
        parse(0x46, &h("0F")),
        Err(ParseError::UnknownSubType {
            id: 0x46,
            sub: 0x0F
        })
    );
    assert_eq!(
        parse(0x47, &h("07")),
        Err(ParseError::UnknownSubType { id: 0x47, sub: 7 })
    );
    assert_eq!(
        parse(0x49, &h("25")),
        Err(ParseError::UnknownSubType {
            id: 0x49,
            sub: 0x25
        })
    );
    assert_eq!(
        parse(0x4A, &h("00")),
        Err(ParseError::UnknownSubType { id: 0x4A, sub: 0 })
    );
    // Friendship actions 0, 1, 7, 8 and 9 are never sent.
    for sub in [0, 1, 7, 8, 9] {
        assert_eq!(
            parse(0x4E, &[sub, 0, 0, 0, 0]),
            Err(ParseError::UnknownSubType { id: 0x4E, sub })
        );
    }
}

#[test]
fn a_cut_or_overlong_message_is_reported() {
    assert_eq!(
        parse(0x2E, &h("01000000")),
        Err(ParseError::Truncated { id: 0x2E })
    );
    assert_eq!(parse(0x2E, &[]), Err(ParseError::Truncated { id: 0x2E }));
    // A string whose length byte runs past the body.
    assert_eq!(
        parse(0x4A, &h("02 05 \"Bo\"")),
        Err(ParseError::Truncated { id: 0x4A })
    );
    // A move list shorter than its count.
    assert_eq!(
        parse(
            0x46,
            &h("00 01000000 02 09000000 1200 64 07 01000000 00000000")
        ),
        Err(ParseError::Truncated { id: 0x46 })
    );
    // Bytes after a whole message: reported, with the message.
    match parse(0x2F, &h("02000000 AA BB")) {
        Err(ParseError::Trailing { message, extra }) => {
            assert_eq!(*message, M::Play { kit_id: 2 });
            assert_eq!(extra, 2);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn text_that_is_no_utf8_is_still_read() {
    assert_eq!(
        read("4A 02 03 41 FF 42"),
        M::AddSquadMember {
            name: "A\u{FFFD}B".into()
        }
    );
}

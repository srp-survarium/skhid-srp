//! A player's own room made with bots (`docs/notes/rooms.md`, "With bots"): its match of two teams stays at the room's
//! size, and a member who comes while it is played takes a bot's place until the match has given its 20 places.

use session::MAX_PLAYERS_PER_MATCH;
use session::matchmaking_policy::{BotFill, TeamFill};
use session::v026g::match_kind::{BotsFrom, MatchKind};
use survarium::v026g::lobby::rooms::{PoolPick, PrivateKind, RoomCreate};

use super::standing_bots::with_maps;
use super::*;

const PIN: u16 = 1234;

/// A room with bots of `size` a side, its match, and who is in that match now.
pub(super) struct Made {
    pub world: World,
    pub key: u32,
    size: usize,
    pub owner: usize,
    /// The match being played: the match server's id and the lobby's.
    pub playing: Option<(u32, u32)>,
    /// A bit a place.
    pub present: u32,
}

impl Made {
    pub fn new(size: u8) -> Self {
        let mut world = with_maps();
        let owner = world.connect("Alice");
        let pool = (0..world.core.room_entries().len()).fold(PoolPick::default(), PoolPick::with);
        let create = RoomCreate { pin: Some(PIN), kind: PrivateKind::WithBots { size, version: None }, pool };
        let answers = create_in_one(&mut world, owner, &create.text());
        let key = header(&answers[0])[KEY].parse().unwrap();
        Self { world, key, size: usize::from(size), owner, playing: None, present: 0 }
    }

    /// A new player joins the room with its PIN.
    pub fn comes(&mut self, name: &str) -> usize {
        let member = self.world.connect(name);
        rows(&mut self.world, member, ROOM_PIN_BASE + u32::from(PIN), 1);
        rows(&mut self.world, member, ROOM_JOIN_BASE + self.key, 1);
        assert_eq!(self.world.core.rooms.key_of(self.world.ids[member].0), Some(self.key), "{name} is let in");
        self.world.take(member);
        member
    }

    /// The owner starts its match: `size` a side.
    pub fn starts(&mut self) {
        let (ticket, _) = sent_to_match(&press_start(&mut self.world, self.owner)).expect("a match");
        let setup = self.world.host.made.locked().last().unwrap().1.clone();
        assert_eq!(setup.kind, MatchKind::WithBots(BotsFrom::Room(Entry::Pin)));
        let fill = TeamFill { a_side: self.size };
        assert_eq!(setup.bots.map(|bots| bots.fill), Some(BotFill::Teams(fill)), "the match server takes the bots out by it");
        for side in [0, 1] {
            let on = setup.players.iter().filter(|player| player.profile.team == side).count();
            assert_eq!(on, self.size, "team {side}");
        }
        let id = *self.world.core.matches.iter().find(|(_, running)| running.ticket.match_id == ticket).unwrap().0;
        self.playing = Some((ticket, id));
        self.present = u32::MAX >> (32 - 2 * self.size);
        self.tells();
    }

    pub fn running(&self) -> &crate::v026g::play::Running {
        &self.world.core.matches[&self.playing.expect("a match").1]
    }

    /// The match server tells the lobby who is in the match, and that it takes players.
    pub fn tells(&mut self) {
        let (ticket, _) = self.playing.expect("a match");
        let view = LiveView {
            present: self.present,
            points: None,
            kills: [0, 0],
            played: Some(Duration::from_secs(60)),
            time_left: Some(Duration::from_secs(600)),
        };
        self.world.host.live.locked().insert(ticket, view);
        self.world.host.admitting.locked().insert(ticket);
    }

    /// Whether `member`, waiting in the room, is sent into the match within its 15 s, and on which team. It takes a new
    /// place, and a bot of its team leaves when that team is past the room's size.
    pub fn goes_in(&mut self, member: usize) -> Option<u8> {
        self.tells();
        self.world.advance(Duration::from_secs(17));
        let (ticket, id) = self.playing.expect("a match");
        assert_eq!(sent_to_match(&self.world.take(member)).map(|sent| sent.0)?, ticket);
        let (session, account) = (self.world.ids[member].1, self.world.ids[member].0);
        assert_ne!(session, 0, "account {account}");
        let running = &self.world.core.matches[&id];
        let place = running.seats.iter().rposition(|seat| seat.0 == session).expect("its place");
        let team = running.seats[place].1;
        self.present |= 1 << place;
        if self.on(team).len() > self.size {
            let running = self.running();
            let bot = self.on(team).into_iter().find(|place| running.server_bots.contains(place)).expect("a bot leaves");
            self.present &= !(1 << bot);
        }
        assert_eq!(self.on(team).len(), self.size, "its team stays full");
        self.tells();
        Some(team)
    }

    /// The places of `team` in the match now.
    pub fn on(&self, team: u8) -> Vec<usize> {
        let seats = self.running().seats.iter().enumerate();
        seats.filter(|&(place, seat)| self.present >> place & 1 != 0 && seat.1 == team).map(|(place, _)| place).collect()
    }

    /// The humans of each team in the match now.
    fn humans(&self) -> [usize; 2] {
        let bots = self.running().server_bots.clone();
        [0, 1].map(|team| self.on(team).iter().filter(|place| !bots.contains(place)).count())
    }

    /// What the list says of the room: its members, its free places, and how many would play if they came now.
    pub fn listed(&mut self) -> (usize, usize, usize) {
        let list = rows(&mut self.world, self.owner, ROOMS_LIST, 32);
        let row = list.iter().find(|row| row.starts_with(&format!("{};", self.key))).expect("its row");
        let fields: Vec<&str> = row.split(';').collect();
        let count = |at: usize| fields[at].parse().unwrap();
        (count(4), count(11), count(13))
    }
}

/// Each newcomer takes one bot's place on the team with fewer people, 8 of them in 6 v 6 and 4 in 8 v 8. The next one is
/// let in, told that the match has reached its player
/// limit, and plays the next match in a bot's place. The list says beside the room's free seats how many would play.
#[test]
fn newcomers_take_the_bots_places_until_the_match_has_given_its_twenty() {
    for (size, takes) in [(6, 8), (8, 4)] {
        let mut room = Made::new(size);
        let size = room.size;
        let seats = 2 * size;
        assert_eq!(room.listed(), (1, seats - 1, seats - 1), "before the match a newcomer takes a bot's place");
        room.starts();
        for n in 0..takes {
            assert_eq!(room.listed(), (1 + n, seats - 1 - n, takes - n), "{size} v {size}");
            let member = room.comes(&format!("Late{n}"));
            assert_eq!(room.listed().2, takes - n - 1, "it holds a place from the door on");
            assert!(room.goes_in(member).is_some(), "{size} v {size}: newcomer {n}");
            let humans = room.humans();
            assert!(humans[0].abs_diff(humans[1]) <= 1, "{size} v {size}: {humans:?}");
        }
        assert_eq!(room.running().seats.len(), MAX_PLAYERS_PER_MATCH, "every place is given");
        assert_eq!(room.listed(), (1 + takes, seats - 1 - takes, 0), "{size} v {size}: seats, and no place to play in");

        let next = room.comes("Next");
        assert_eq!(room.goes_in(next), None);
        assert_eq!(join_row(&state(&mut room.world, next)), Some("J;-1;7"), "{size} v {size}: told of the limit");
        let (ticket, _) = room.playing.take().expect("a match");
        room.world.end_match(ticket, 0);
        room.world.advance(Duration::from_secs(2));
        room.world.take(room.owner);
        room.world.take(next);
        assert_eq!(room.listed(), (2 + takes, seats - 2 - takes, seats - 2 - takes));
        room.starts();
        assert!(sent_to_match(&room.world.take(next)).is_some(), "{size} v {size}: it plays the next match");
        room.world.assert_clean();
    }
}

/// A member who missed the start (its game started anew) goes in on the team its owner put it on, though the other has
/// fewer people; a newcomer goes to the one with fewer. What the owner arranged stays for the next match.
#[test]
fn an_arranged_member_goes_to_its_own_team_and_a_newcomer_to_the_one_with_fewer() {
    let mut room = Made::new(6);
    let members = ["Bob", "Carol", "Dave"].map(|name| room.comes(name));
    let owner = room.owner;
    assert_eq!(arrangement(&mut room.world, owner), "0101");
    assert_eq!(move_member(&mut room.world, owner, 1), "0001");
    assert_eq!(move_member(&mut room.world, owner, 3), "0000");
    let dave = restart_game(&mut room.world, members[2]);
    room.starts();
    assert_eq!(room.humans(), [3, 0]);
    state(&mut room.world, dave);
    assert_eq!(room.goes_in(dave), Some(0));
    assert_eq!(arrangement(&mut room.world, owner), "0000");
    let erin = room.comes("Erin");
    assert_eq!(room.goes_in(erin), Some(1));
    assert_eq!(room.humans(), [4, 1]);
    assert_eq!(arrangement(&mut room.world, owner), "00001");
}

/// A squad stays together: one whose mate plays goes beside it, though the other team has fewer people; two who come
/// together take two bots' places on one team.
#[test]
fn a_squad_takes_bots_places_on_one_team() {
    let mut room = Made::new(6);
    let bob = room.comes("Bob");
    let owner = room.owner;
    assert_eq!(move_member(&mut room.world, owner, 1), "00");
    room.starts();
    room.world.take(bob);
    assert_eq!(room.humans(), [2, 0]);
    let carol = room.world.connect("Carol");
    form_squad(&mut room.world, bob, carol);
    room.world.take(carol);
    let pin = ROOM_PIN_BASE + u32::from(PIN);
    rows(&mut room.world, carol, pin, 1);
    rows(&mut room.world, carol, ROOM_JOIN_BASE + room.key, 1);
    room.world.take(carol);
    assert_eq!(room.goes_in(carol), Some(0));
    assert_eq!(room.humans(), [3, 0]);

    let [dave, erin] = ["Dave", "Erin"].map(|name| room.world.connect(name));
    form_squad(&mut room.world, dave, erin);
    rows(&mut room.world, dave, pin, 1);
    rows(&mut room.world, dave, ROOM_JOIN_BASE + room.key, 1);
    room.world.take(dave);
    room.world.take(erin);
    room.tells();
    room.world.advance(Duration::from_secs(17));
    for member in [dave, erin] {
        assert!(sent_to_match(&room.world.take(member)).is_some());
    }
    let seats = &room.running().seats;
    let teams = [dave, erin].map(|member| seats.iter().find(|seat| seat.0 == room.world.ids[member].1).unwrap().1);
    assert_eq!(teams, [1, 1]);
}

/// Offline (`Profile::Offline`, `srp_offline`), where no public room is there, a player's own room with bots plays its match
/// as online: made alone and started at once, it needs no other way to a match against bots.
#[test]
fn offline_a_room_with_bots_starts_its_match() {
    let mut room = Made::new(6);
    room.world.core.settings.profile = crate::v026g::Profile::Offline;
    room.world.advance(Duration::from_secs(1));
    room.starts();
    assert_eq!(room.humans(), [1, 0]);
}

/// The list counts the bots of a player's own room while its match is played, beside its people: a newcomer's place comes
/// out of theirs. Before the match it says none.
#[test]
fn the_list_counts_the_bots_in_the_match_of_a_players_own_room() {
    const BOTS: usize = 10;
    let bots = |room: &mut Made| {
        let list = rows(&mut room.world, room.owner, ROOMS_LIST, 32);
        let row = list.iter().find(|row| row.starts_with(&format!("{};", room.key))).expect("its row");
        row.split(';').nth(BOTS).unwrap().parse::<usize>().unwrap()
    };
    let mut room = Made::new(8);
    assert_eq!(bots(&mut room), 0);
    room.starts();
    assert_eq!(bots(&mut room), 15);
    let bob = room.comes("Bob");
    assert!(room.goes_in(bob).is_some());
    assert_eq!(bots(&mut room), 14);
}

package survarium.rooms
{
    import flash.external.ExternalInterface;
    import survarium.constants.Faction;
    import survarium.constants.GameMode;
    import survarium.constants.RoomKind;

    // The rooms' wire (srp's own; lobby.md 2.16.3, contract S1). A request
    // is the game's ranking request (`request_players_range`) at a start in
    // the rooms' range; the server answers every one with ranking rows
    // (`91`) at the start asked, which PlayerRanking.fillPlayers hands to the
    // window first (RoomsWindow.take). A row's nickname carries the answer:
    // `S1;<kind>;...`, its fields split at ";".
    public class RoomsWire
    {
        public static const FIRST:int = 2060000000;
        public static const LIST:int = FIRST;
        public static const STATE:int = FIRST + 1;
        public static const LEAVE:int = FIRST + 2;
        public static const PLAY:int = FIRST + 6;
        public static const UNQUEUE:int = FIRST + 7;
        public static const JOIN_MATCH:int = FIRST + 8;
        // The create window's start: the player's last room made by hand,
        // kept by the server (the owner's of 2026-10-20); asked once as the
        // lobby comes up (RoomsWindow._form).
        public static const SETTINGS:int = FIRST + 9;
        // The room's chat tab is up: its last lines, and its new ones from
        // now on (answered with the state; social.md 9.8).
        public static const CHAT:int = FIRST + 30;
        // The asker's friends who are members of a room (`S1;Y`).
        public static const FRIEND_ROOMS:int = FIRST + 40;
        // A private room's owner starts its match now (answered with the
        // state; the owner's of 2026-10-26: no countdown in a private room).
        public static const START:int = FIRST + 41;
        // The owner of a private room moves a member to the other team:
        // MOVE + place + MEMBERS_MAX * (the room's serial % KICK_CHECKS), as a
        // kick (answered with the state, whose `A;<sides>` row has the teams).
        public static const MOVE:int = FIRST + 20000;
        // The owner of a mission's room chooses its difficulty: LEVEL + its place among the
        // mission's (answered with the state, whose `M;<level>` row has it).
        public static const LEVEL:int = FIRST + 43;
        // Whom we may invite into our mission's room (answered with `S1;H` rows), and the answers to
        // an invitation: ACCEPT or DECLINE + its number (answered with the state).
        public static const INVITEES:int = FIRST + 61;
        public static const ACCEPT:int = FIRST + 30000;
        public static const DECLINE:int = FIRST + 31000;
        public static const QUEUE:int = FIRST + 200000;
        // A vote: VOTE + card, 0 to CARDS_MOST - 1 (FIRST + 3 to + 5 until the fourth card).
        public static const VOTE:int = FIRST + 50;
        public static const POOL:int = FIRST + 10;
        public static const KICK:int = FIRST + 100;
        public static const PIN:int = FIRST + 10000;
        public static const JOIN:int = FIRST + 100000;
        // Who is in a room, for anyone (`S1;G`; a room with a PIN too).
        public static const MEMBERS:int = FIRST + 300000;
        // Whether a join offers a kit preset (`S1;O`; presets.md): + key, 0 for
        // the room Play would take.
        public static const OFFER:int = FIRST + 400000;
        // "Switch and enter": PRESET + (preset - 1) * PRESET_STEP + key (0: Play).
        public static const PRESET:int = FIRST + 500000;
        public static const PRESET_STEP:int = 100000;
        public static const LAST:int = FIRST + 19999999;
        // The rows asked of the list (the server's LIST_ROWS, 31 rooms, and
        // the header) and of a pool page (as many as an answer holds).
        public static const LIST_ASK_ROWS:int = 32;
        public static const POOL_ASK_ROWS:int = 255;
        // A room's most members (two sides of 10) and a max level of "any".
        public static const MEMBERS_MAX:int = 20;
        public static const LEVEL_ANY:int = 0;
        // The form's pool rows (`E;<chunk>;<bits>`) of BITS_PER_CHUNK entries; a create names
        // POOL_BITS entries at most (the server's POOL_BITS). 512: every playable map (333 on
        // 2026-11-22; 256 cut off the maps after the 0.21 ones).
        public static const BITS_PER_CHUNK:int = 16;
        public static const POOL_BITS:int = 512;
        // A PIN's digits (PIN_MAX 9999).
        public static const PIN_DIGITS:int = 4;
        // Public and FFA-only rooms can fill all eight slots. Private rooms use up to four.
        public static const CARDS_MOST:int = 8;
        // A kick: KICK + place + MEMBERS_MAX * (the room's serial % KICK_CHECKS).
        public static const KICK_CHECKS:int = 495;

        // A private room's create in one request (the server's RoomCreate): `S1C;<P or B><PIN>;<pool>`,
        // B with bots (then `;<size>`, each team's players and bots, and `;<version>`, the lobby mode
        // every free-for-all of the room is played in, unless any is drawn; its PIN may be empty:
        // anyone joins), the pool entries `picked` (their indexes) in hex, character k entries 4k to
        // 4k + 3, entry 4k + b by bit b.
        public static function createText(pin:String, bots:Boolean, botSize:int, version:int, picked:Array):String
        {
            var nibbles:Array = [];
            for each (var index:int in picked)
            {
                if (index < 0 || index >= POOL_BITS)
                    continue;
                var k:int = index >> 2;
                while (nibbles.length <= k)
                    nibbles.push(0);
                nibbles[k] |= 1 << (index & 3);
            }
            var pool:String = "";
            for (var n:int = 0; n < nibbles.length; n++)
                pool += int(nibbles[n]).toString(16);
            return "S1C;" + (bots ? "B" : "P") + pin + ";" + pool + (bots ? ";" + botSize + (version != 0 ? ";" + version : "") : "");
        }

        // The missions offered, their words in `language` (answered with `S1;Q` rows).
        public static function missionsText(language:String):String
        {
            return "S1M;L;" + language;
        }

        // A room of the mission on `map`, behind `pin` or open (answered with the state).
        public static function missionRoomText(pin:String, map:int):String
        {
            return "S1M;N" + pin + ";" + map;
        }

        // `account` invited into our mission's room (answered with the invite list).
        public static function inviteText(account:uint):String
        {
            return "S1M;I;" + account;
        }

        // The missions of an `S1;Q` answer's rows after its head, each {map, least, most,
        // minutes, levels, title, about}: its `M` row, then its title in `T` rows and its
        // story in `A` rows, the pieces to be put together as they are.
        public static function missions(rows:Array):Array
        {
            var out:Array = [];
            var last:Object = null;
            for (var k:int = 1; k < rows.length; k++)
            {
                var text:String = rows[k] != null && rows[k].nickname != null ? String(rows[k].nickname) : "";
                var mark:String = text.substr(0, 2);
                if (mark == "M;")
                {
                    var m:Array = text.split(";");
                    last = {"map": int(m[1]), "least": int(m[2]), "most": int(m[3]), "minutes": int(m[4]),
                        "levels": String(m[5]).split(","), "title": "", "about": ""};
                    out.push(last);
                }
                else if (last != null && mark == "T;")
                    last.title += text.substr(2);
                else if (last != null && mark == "A;")
                    last.about += text.substr(2);
            }
            return out;
        }

        // A text goes as the game's player search (`find_players`, sent as it is, the lobby.md
        // 2.16.3 create in one request): the server answers it with rows.
        public static function sendText(text:String):void
        {
            try
            {
                ExternalInterface.call("find_players", text);
            }
            catch (e:Error)
            {
            }
        }

        // The pool's pages, by its first one: `total` entries in all, `rows` of them on page 0 (a
        // whole page unless it is the only one: the server's POOL_PAGE_ROWS).
        public static function poolPages(total:int, rows:int):int
        {
            return rows > 0 ? int(Math.ceil(total / rows)) : 1;
        }

        // Whether pool entry `index` is in by a form's `bits` (chunk n's bits at bits[n]).
        public static function bitIn(bits:Array, index:int):Boolean
        {
            return (uint(bits[int(index / BITS_PER_CHUNK)]) & (1 << (index % BITS_PER_CHUNK))) != 0;
        }

        public static function send(start:int, count:int):void
        {
            try
            {
                ExternalInterface.call("request_players_range", start, count);
            }
            catch (e:Error)
            {
            }
        }

        // Ranking rows of the rooms' range: the window's answers.
        public static function owns(rows:Array):Boolean
        {
            if (rows == null || rows.length == 0 || rows[0] == null)
                return false;
            var place:Number = Number(rows[0].place);
            return !(place < FIRST || place > LAST);
        }

        // A list row's `pin` field: RoomKind's bits as they are, 0 to 5 (bit 0 a PIN, bit 1 bots,
        // bit 2 a mission).
        // Any other is a PIN room's (joining asks for its PIN, as the movie read anything but 0
        // before).
        public static function listKind(field:String):int
        {
            if (/^[0-5]$/.test(field))
                return int(field);
            return RoomKind.PIN;
        }

        // A room state's kind: its head's `pin` field (0: none, any other a PIN) and a `B` row
        // (`S1;R`, rows after the head): bots; an `M` row: a mission.
        public static function stateKind(pin:String, rows:Array):int
        {
            var kind:int = pin == "0" ? RoomKind.OPEN : RoomKind.PIN;
            for (var k:int = 1; k < rows.length; k++)
            {
                var mark:String = fields(rows[k])[0];
                if (mark == "B")
                    return kind | RoomKind.BOTS;
                if (mark == "M")
                    return kind | RoomKind.MISSION;
            }
            return kind;
        }

        // C;<i>;<map>;<votes>;<mine>;<mode>[;<team 0 faction>;<team 1 faction>].
        // Older servers omit the emblems or even the mode (use the map's).
        public static function voteCard(r:Array):Object
        {
            var mode:int = r.length > 5 ? int(r[5]) : 0;
            var factions:Array = null;
            if (mode == GameMode.FACTION_WARS && r.length >= 8)
            {
                var left:int = int(r[6]);
                var right:int = int(r[7]);
                if (left != right && left >= Faction.SCAVENGERS && left <= Faction.BORDER &&
                    right >= Faction.SCAVENGERS && right <= Faction.BORDER)
                    factions = [left, right];
            }
            return {"map": int(r[2]), "votes": int(r[3]), "mine": r[4] == "1",
                "mode": mode, "factions": factions};
        }

        public static function fields(row:Object):Array
        {
            if (row == null || row.nickname == null)
                return [];
            return String(row.nickname).split(";");
        }
    }
}

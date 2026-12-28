package survarium.rooms
{
    import survarium.constants.RoomCode;
    import survarium.data.LocalizationData;

    // The texts the rooms show by a number of the server's (the maps, modes
    // and weathers of the pool, a refused request's code, why a member cannot
    // go into the match), and the room's own chat lines: keys of srp's
    // dictionary texts (client-patches/localization).
    public class RoomsText
    {
        // maps_dict's map_weather_id: 1 day, 2 rain, 3 evening, 4 night, 5 prerain.
        private static const WEATHER:Object = {
            "1": "st_srp_weather_day",
            "2": "st_srp_weather_rain",
            "3": "st_srp_weather_evening",
            "4": "st_srp_weather_night",
            "5": "st_srp_weather_before_rain"
        };
        // A refused request's code (RoomCode); RoomCode.NONE has none.
        private static const CODES:Object = {
            "2": "st_srp_rooms_code_2", "3": "st_srp_rooms_code_3", "4": "st_srp_rooms_code_4",
            "5": "st_srp_rooms_code_5", "6": "st_srp_rooms_code_6", "7": "st_srp_rooms_code_7",
            "8": "st_srp_rooms_code_8", "9": "st_srp_rooms_code_9", "10": "st_srp_rooms_code_10",
            "11": "st_srp_rooms_code_11", "12": "st_srp_rooms_code_12", "13": "st_srp_rooms_code_13",
            "14": "st_srp_rooms_code_14", "16": "st_srp_rooms_code_16", "17": "st_srp_rooms_code_17",
            "18": "st_srp_pvb_at_limit_count", "19": "st_srp_rooms_code_19", "20": "st_srp_rooms_code_20",
            "21": "st_srp_rooms_code_21", "22": "st_srp_rooms_code_22", "23": "st_srp_rooms_code_23"
        };
        // Why a member waiting in its room cannot go into the match now
        // (`J;-1;<why>`, the owner's of 2026-10-20).
        private static const JOIN_WHY:Object = {
            "1": "st_srp_rooms_join_why_1", "2": "st_srp_rooms_join_why_2", "3": "st_srp_rooms_join_why_3",
            "4": "st_srp_rooms_join_why_4", "5": "st_srp_rooms_join_why_5", "6": "st_srp_rooms_join_why_6",
            "7": "st_srp_rooms_join_why_7", "8": "st_srp_rooms_join_why_8", "9": "st_srp_rooms_join_why_9"
        };

        // A level's name's key (the Matches window and the bot match menu
        // too): its configs' `ui.map_name` (Maps, of the game data), null for
        // a level the game has not.
        public static function levelKey(level:int):String
        {
            var row:Object = MapPictures.map(level, 0);
            return row != null ? row.name : null;
        }

        public static function levelName(level:int):String
        {
            var key:String = levelKey(level);
            return key != null ? LocalizationData.getName(key) : LocalizationData.getName("st_srp_rooms_level") + " " + level;
        }

        public static function weatherName(weather:int):String
        {
            var key:String = WEATHER[String(weather)] as String;
            return key != null ? LocalizationData.getName(key) : "";
        }

        public static function modeName(mode:int):String
        {
            var row:Object = modeRow(mode);
            return row != null ? LocalizationData.getName(row.name) : "";
        }

        // Two teams of `size` each ("8 vs 8").
        public static function teamSize(size:int):String
        {
            return LocalizationData.format("st_srp_pvb_team_size", size, size);
        }

        // Who plays against whom in a lobby mode (Modes.tsv's `sides`, the server's maps::Sides):
        // two teams, or each player on its own. A number srp has not is a team mode, as every mode
        // was before.
        public static const TEAMS:String = "teams";
        public static const OWN:String = "own";

        public static function sides(mode:int):String
        {
            var row:Object = modeRow(mode);
            return row != null && row.sides == OWN ? OWN : TEAMS;
        }

        // Modes' row of a lobby mode (tables/survarium/rooms/Modes.tsv), null for a number srp has not.
        public static function modeRow(mode:int):Object
        {
            for each (var row:Object in Modes.MODES)
            {
                if (row.mode == mode)
                    return row;
            }
            return null;
        }

        // "" for a code without a text; `a` and `b` the numbers told with it.
        public static function codeText(code:int, a:int = 0, b:int = 0):String
        {
            var key:String = CODES[String(code)] as String;
            if (key == null)
                return "";
            return code == RoomCode.BOTS_PAUSE ? LocalizationData.format(key, clock(a)) : LocalizationData.format(key, a, b);
        }

        // "" for no reason (or one without a text).
        public static function joinWhyText(why:int):String
        {
            var key:String = JOIN_WHY[String(why)] as String;
            return key != null ? LocalizationData.getName(key) : "";
        }

        public static function clock(secs:int):String
        {
            if (secs < 0)
                secs = 0;
            var s:int = secs % 60;
            return int(secs / 60) + ":" + (s < 10 ? "0" : "") + s;
        }
    }
}

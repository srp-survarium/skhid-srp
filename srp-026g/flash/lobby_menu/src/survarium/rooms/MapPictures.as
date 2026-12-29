package survarium.rooms
{
    import flash.utils.getDefinitionByName;

    // The maps' pictures: a loading screen's (`ui.loading_screen_id`, LoadingPictures) and the one the
    // rooms draw a map with, its configs' loading screen (Maps, of the game data the movie ships with:
    // movie.json `derived`), cut small (<picture>Tile).
    public class MapPictures
    {
        // The library class of a loading screen's picture, null for a number without one.
        public static function loading(id:int):Class
        {
            var name:String = loadingName(id);
            return name != null ? getDefinitionByName(name) as Class : null;
        }

        // The full-resolution loading picture class of a level in a weather; null if missing.
        public static function picture(level:int, weather:int):Class
        {
            var row:Object = map(level, weather);
            return row != null ? loading(int(row.loading)) : null;
        }

        // The tile of a level's picture in a weather (its configs' loading screen); throws for a map
        // the game data has not.
        public static function tile(level:int, weather:int):Class
        {
            var row:Object = map(level, weather);
            var name:String = row != null ? loadingName(int(row.loading)) : null;
            if (name == null)
                throw new Error("no picture of level " + level + " weather " + weather);
            return getDefinitionByName(name + "Tile") as Class;
        }

        // Maps' row of a level in a weather, any weather's for weather 0; null for none.
        public static function map(level:int, weather:int):Object
        {
            for each (var row:Object in Maps.maps)
            {
                if (row.level == level && (weather == 0 || row.weather == weather))
                    return row;
            }
            return null;
        }

        private static function loadingName(id:int):String
        {
            for each (var row:Object in LoadingPictures.PICTURES)
            {
                if (row.id == id)
                    return row.name;
            }
            return null;
        }
    }
}

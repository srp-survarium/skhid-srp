package
{
    import flash.display.*;
    import flash.events.*;
    import flash.net.URLRequest;
    import flash.system.*;

    // The shooting range's pictures and name in the built movies (check.sh): with -Pmovie=hud.swf its
    // minimap (Minimap.as `shooting_range`: the bitmap bound, the donor's frame centre and the player's
    // point where 0.69d draws them); with -Pmovie=lobby_menu.swf its loading picture 37 and rooms tile
    // and st_level_21_name in every language. Ends with "RANGE RESULT pass" or "... fail: ...".
    public class RangeHarness extends Sprite
    {
        private var loader:Loader = new Loader();

        public function RangeHarness()
        {
            loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,
                function(e:UncaughtErrorEvent):void { e.preventDefault(); });
            loader.contentLoaderInfo.addEventListener(Event.INIT, loaded);
            loader.load(new URLRequest(loaderInfo.parameters.movie),
                new LoaderContext(false, new ApplicationDomain()));
        }

        private function check(ok:Boolean, message:String):void
        {
            if (!ok) throw new Error(message);
            trace("RANGE PASS " + message);
        }

        private function near(actual:Number, expected:Number):Boolean
        {
            return Math.abs(actual - expected) < 0.06;
        }

        private function loaded(e:Event):void
        {
            try
            {
                var d:ApplicationDomain = loader.contentLoaderInfo.applicationDomain;
                if (loaderInfo.parameters.movie == "hud.swf")
                {
                    var map:* = new (d.getDefinition("SrvMinimap") as Class)();
                    addChild(map);
                    map.centerPlayer = false;
                    var props:Object = {map:"shooting_range"};
                    map.setProps(props);
                    check(props.map == "shooting_range" && map.hasMap, "the range's own minimap, not the fallback");
                    check(map.getMapSize().x == 512 && map.getMapSize().y == 512, "its bitmap is bound");
                    map.updatePlayerPos(-38, -4, 0, 0);
                    check(near(map.minimap.player.x, 256) && near(map.minimap.player.y, 256), "the frame's centre at the picture's centre");
                    map.updatePlayerPos(-37.412, -0.437, 0, 0);
                    check(near(map.minimap.player.x, 257.50528) && near(map.minimap.player.y, 265.12128), "the player's point: scale and z's sign");
                }
                else
                {
                    var locale:* = d.getDefinition("survarium.data.LocalizationData");
                    for (var language:String in HarnessText.DATA)
                    {
                        locale.setData(HarnessText.DATA[language]);
                        var name:String = locale.getName("st_level_21_name");
                        check(name != null && name.length > 0 && name.indexOf("st_") != 0, "the range's name in " + language + ": " + name);
                    }
                    var pictures:* = d.getDefinition("survarium.rooms.MapPictures");
                    var Loading:Class = pictures.loading(37);
                    check(Loading != null, "loading screen 37 has a picture");
                    // A loading picture is a class of its own movie (flash_tree.py picture_classes), not a bitmap.
                    check(Loading["WIDTH"] == 1920 && Loading["HEIGHT"] == 798 && String(Loading["MOVIE"]).length > 0,
                        "the loading picture is the donor's, 1920 x 798");
                    var tile:BitmapData = new (d.getDefinition("Level_shooting_rangeTile") as Class)();
                    check(tile.width == 640 && tile.height == 266, "its rooms tile, 640 x 266");
                }
                trace("RANGE RESULT pass");
            }
            catch (error:Error) { trace("RANGE RESULT fail: " + error.message); }
        }
    }
}

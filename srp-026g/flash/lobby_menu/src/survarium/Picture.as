package survarium
{
    import flash.display.Loader;
    import flash.utils.ByteArray;

    // A picture of the tree's pictures/: its class's MOVIE is a movie of its own that shows it, base64
    // (flash_tree.py picture_classes), its WIDTH and HEIGHT its size. A bitmap of the lobby movie is
    // decoded when the movie loads and stays so for the whole game (the maps' 39 loading pictures were
    // 216 MB); a picture only while it is shown.
    public final class Picture
    {
        private static const BASE64:String = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        // '='
        private static const PAD:int = 61;
        private static var digits:Array;

        // The picture of `Picture`, decoding: it shows once decoded, until let go (unloadAndStop).
        public static function shown(Picture:Class):Loader
        {
            var loader:Loader = new Loader();
            loader.loadBytes(movie(Object(Picture).MOVIE));
            return loader;
        }

        // The bytes of base64 `text` (a picture's MOVIE). Written into a ByteArray first (natively) and
        // read from it: a String's characters are slow to index in Scaleform.
        private static function movie(text:String):ByteArray
        {
            if (digits == null)
            {
                digits = [];
                for (var d:int = 0; d < BASE64.length; d++)
                {
                    digits[BASE64.charCodeAt(d)] = d;
                }
            }
            var from:ByteArray = new ByteArray();
            from.writeUTFBytes(text);
            var to:ByteArray = new ByteArray();
            var end:int = from.length;
            while (end > 0 && from[end - 1] == PAD)
            {
                end--;
            }
            var bits:int = 0;
            var held:int = 0;
            for (var i:int = 0; i < end; i++)
            {
                bits = bits << 6 | digits[from[i]];
                held += 6;
                if (held >= 8)
                {
                    held -= 8;
                    to.writeByte(bits >> held);
                    bits &= (1 << held) - 1;
                }
            }
            return to;
        }
    }
}

package
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.MovieClip;
   import flash.utils.getDefinitionByName;
   import survarium.constants.GameMode;
   import survarium.rooms.ModeIcons;

   // A match's mode icon on the loading screen (LobbyGameLoad.setMode: frame `ui.icon` + 1). The
   // movie's own three frames (1 the protective device, 2 a transmitter mast, 3 Team Deathmatch's
   // skull), then srp's (tables/survarium/rooms/ModeIcons.tsv: each frame's bitmap, drawn where the
   // protective device's 61 x 55 lies, in its place (frame 1's art hidden under it), and the lobby
   // mode it is).
   public dynamic class SrvGameModeIcons extends MovieClip
   {
      // srp's frames' bitmaps, made at their first showing; the one shown, if any.
      private const own:Object = {};

      private var shown:Bitmap;

      public function SrvGameModeIcons()
      {
         super();
      }

      // ModeIcons' row of a frame, or of a lobby mode's frame; null for none.
      private static function icon(frame:int, mode:int) : Object
      {
         for each(var row:Object in ModeIcons.ICONS)
         {
            if(row.frame == frame || row.mode == mode)
            {
               return row;
            }
         }
         return null;
      }

      private static function art(frame:int) : BitmapData
      {
         var row:Object = icon(frame,-1);
         return row != null ? new (getDefinitionByName(row.art) as Class)() as BitmapData : null;
      }

      // The `ui.icon` the loading screen shows for a config's `icon` while the match (a room's, or
      // Player vs Bots') plays the lobby mode `twist` (its number, Modes.tsv; 0 none known): a
      // twist's own for Free for All's, else the config's.
      public static function forTwist(icon:uint, twist:int) : uint
      {
         var ffa:Object = SrvGameModeIcons.icon(-1,GameMode.FREE_FOR_ALL);
         var twisted:Object = SrvGameModeIcons.icon(-1,twist);
         return ffa != null && twisted != null && icon + 1 == ffa.frame ? uint(twisted.frame - 1) : icon;
      }

      override public function gotoAndStop(frame:Object, scene:String = null) : void
      {
         var number:int = int(frame);
         var bitmap:Bitmap = this.own[number] as Bitmap;
         if(bitmap == null)
         {
            var data:BitmapData = art(number);
            if(data != null)
            {
               bitmap = new Bitmap(data,"auto",true);
               this.own[number] = bitmap;
            }
         }
         super.gotoAndStop(bitmap != null ? 1 : frame,scene);
         if(this.shown != null && this.shown != bitmap)
         {
            removeChild(this.shown);
         }
         this.shown = bitmap;
         if(bitmap != null && bitmap.parent != this)
         {
            addChild(bitmap);
         }
         for(var i:int = 0; i < numChildren; i++)
         {
            var child:* = getChildAt(i);
            if(child != bitmap)
            {
               child.visible = bitmap == null;
            }
         }
      }
   }
}

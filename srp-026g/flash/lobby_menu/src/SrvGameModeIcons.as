package
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.MovieClip;
   import flash.utils.getDefinitionByName;
   import survarium.data.LobbyModes;

   // A match's mode icon on the loading screen (LobbyGameLoad.setMode: frame `ui.icon` + 1). The
   // movie's own three frames (1 the protective device, 2 a transmitter mast, 3 Team Deathmatch's
   // skull), then srp's, each the `art` of the lobby modes' row whose `icon` it is
   // (scripts/content-edit/lobby-modes.tsv): Artifact Hunt's, Freeze Tag's, Free for All's, and a
   // free-for-all's twists', which have no config of their own (docs/notes/ffa.md, "Twists"), shown
   // for the icon of the mode a twist plays by the twist the room's match plays (forTwist); each
   // where the protective device's 61 x 55 lies, in its place (frame 1's art hidden under it). The
   // owner picked the first five pictures (2026-11-22).
   public dynamic class SrvGameModeIcons extends MovieClip
   {
      // srp's frames' bitmaps, made at their first showing; the one shown, if any.
      private const own:Object = {};

      private var shown:Bitmap;

      public function SrvGameModeIcons()
      {
         super();
      }

      // The art of frame `frame`, if a lobby mode's row has it: none for the movie's own frames.
      private static function art(frame:int) : BitmapData
      {
         for each(var mode:String in LobbyModes.KEYS)
         {
            if(LobbyModes.art[mode] != "" && int(LobbyModes.icon[mode]) + 1 == frame)
            {
               return new (getDefinitionByName(LobbyModes.art[mode]) as Class)() as BitmapData;
            }
         }
         return null;
      }

      // The `ui.icon` the loading screen shows for a config's `icon` while the room's match plays the
      // lobby mode `twist` (its number; 0 none known): the twist's own when the config's icon is the
      // mode's the twist plays (its row's `plays`), else the config's.
      public static function forTwist(icon:uint, twist:int) : uint
      {
         var plays:String = LobbyModes.plays[String(twist)];
         if(plays == null || plays == "" || uint(LobbyModes.icon[plays]) != icon)
         {
            return icon;
         }
         return uint(LobbyModes.icon[String(twist)]);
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

package
{
   import flash.display.BitmapData;

   // Catch the Battery's mode icon (SrvGameModeIcons' frame 12): the game's battery as the kill feed
   // draws it (the mesh in three-quarter view, its cuts and cell wells), in its own texture with a navy
   // outline; drawn by scripts/kill-feed-icons/make_battery_icon.py --mode-icon.
   public dynamic class GameModeIconCatchTheBattery extends BitmapData
   {
      public function GameModeIconCatchTheBattery(w:int = 61, h:int = 56)
      {
         super(w,h);
      }
   }
}

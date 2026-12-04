package
{
   import flash.display.BitmapData;

   // Arms Race's mode icon (SrvGameModeIcons' frame 13): 0.69d's own loading-screen mode icon frame 5,
   // which no 0.69d config uses (a soldier raising a weapon over a blue-grey disc; the owner's pick,
   // 2026-12-03), fitted into the 61 x 56 by scripts/kill-feed-icons/make_arms_race_icon.py.
   public dynamic class GameModeIconArmsRace extends BitmapData
   {
      public function GameModeIconArmsRace(w:int = 61, h:int = 56)
      {
         super(w,h);
      }
   }
}

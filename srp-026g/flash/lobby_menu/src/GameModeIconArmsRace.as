package
{
   import flash.display.BitmapData;

   // Arms Race's mode icon (SrvGameModeIcons' frame 13): the lobby's own pictures of the PKP
   // Pecheneg, the MP5A1 and the TT-33 as steps, the guns smaller going up, under a double chevron,
   // in Racket's steel with the other mode icons' navy outline; drawn by
   // scripts/kill-feed-icons/make_arms_race_icon.py (variant 1).
   public dynamic class GameModeIconArmsRace extends BitmapData
   {
      public function GameModeIconArmsRace(w:int = 61, h:int = 56)
      {
         super(w,h);
      }
   }
}

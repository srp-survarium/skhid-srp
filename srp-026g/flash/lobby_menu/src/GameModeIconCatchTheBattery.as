package
{
   import flash.display.BitmapData;

   // Catch the Artifact's mode icon (SrvGameModeIcons' frame 12; the class keeps the mode's first
   // name): the game's artefact, "Glow of the Forest" (artefact_shining_forest, Artifact Hunt's), drawn
   // from its mesh in its own texture, in its forest glow, with the other mode icons' navy outline and
   // no badge (Artifact Hunt's is the artefact on a round badge); drawn by
   // scripts/kill-feed-icons/make_artefact_icon.py.
   public dynamic class GameModeIconCatchTheBattery extends BitmapData
   {
      public function GameModeIconCatchTheBattery(w:int = 61, h:int = 56)
      {
         super(w,h);
      }
   }
}

package
{
   import flash.display.BitmapData;

   // The box of a task of Tab's page that is not done (survarium.mission.MissionTaskColumn): the game's own
   // empty box, as the lobby movie has it (bitmaps/, which the build adds).
   public dynamic class MissionBoxOpen extends BitmapData
   {
      public function MissionBoxOpen(w:int = 21, h:int = 21)
      {
         super(w,h);
      }
   }
}

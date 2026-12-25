package
{
   import flash.display.BitmapData;

   // The box of a done task of Tab's page (survarium.mission.MissionTaskColumn): the game's own ticked box,
   // as the lobby movie has it (bitmaps/, which the build adds).
   public dynamic class MissionBoxDone extends BitmapData
   {
      public function MissionBoxDone(w:int = 21, h:int = 21)
      {
         super(w,h);
      }
   }
}

package
{
   import flash.display.BitmapData;

   // The ground of a talk (survarium.mission.MissionTalkSheet), the Tab list's own hatching: one repeat of it
   // (bitmaps/, which the build adds).
   public dynamic class MissionTalkBody extends BitmapData
   {
      public function MissionTalkBody(w:int = 1408, h:int = 16)
      {
         super(w,h);
      }
   }
}

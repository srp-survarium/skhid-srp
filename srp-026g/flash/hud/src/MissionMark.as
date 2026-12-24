package
{
   import flash.display.BitmapData;

   // The mark on an answer (survarium.mission.MissionTalkSheet), in white: the mark of the chosen kit
   // (bitmaps/, which the build adds).
   public dynamic class MissionMark extends BitmapData
   {
      public function MissionMark(w:int = 854, h:int = 64)
      {
         super(w,h);
      }
   }
}

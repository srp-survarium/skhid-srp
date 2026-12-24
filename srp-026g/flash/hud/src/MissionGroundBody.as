package
{
   import flash.display.BitmapData;

   // The mission panel's dark ground (survarium.mission.MissionGround), the Tab list's own hatching: one repeat of it
   // (bitmaps/, which the build adds).
   public dynamic class MissionGroundBody extends BitmapData
   {
      public function MissionGroundBody(w:int = 1408, h:int = 16)
      {
         super(w,h);
      }
   }
}

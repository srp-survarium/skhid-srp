package
{
   import flash.display.BitmapData;

   // The mission panel's soft ground (survarium.mission.MissionShade): its middle, one repeat of its scan lines
   // (bitmaps/, which the build adds).
   public dynamic class MissionShadeMiddle extends BitmapData
   {
      public function MissionShadeMiddle(w:int = 1460, h:int = 4)
      {
         super(w,h);
      }
   }
}

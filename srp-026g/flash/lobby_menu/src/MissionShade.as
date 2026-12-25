package
{
   import flash.display.BitmapData;

   // The painted shade over the left of a mission's map on its results screen (bitmaps/): noise in one
   // colour, made for the screen.
   public dynamic class MissionShade extends BitmapData
   {

      public function MissionShade(w:int = 550, h:int = 540)
      {
         super(w,h);
      }
   }
}

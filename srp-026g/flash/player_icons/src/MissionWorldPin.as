package
{
   import flash.display.BitmapData;

   // The hud movie's Base, the minimaps' pin, in the yellow of a mission's goal, four times as large as
   // MissionMarker shows it.
   public dynamic class MissionWorldPin extends BitmapData
   {
      public function MissionWorldPin(w:int = 124, h:int = 123)
      {
         super(w,h);
      }
   }
}

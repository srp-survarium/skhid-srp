package
{
   import flash.display.BitmapData;

   // Catch the Battery's battery in a lying battery's circle (CatchBatteryRow): the website's map marker
   // (the kill feed's battery, no burst) at twice its size, cut to what it draws (bitmaps/, which the
   // build adds; scripts/kill-feed-icons/make_battery_icon.py --hud-marker).
   public dynamic class CatchBatteryIcon extends BitmapData
   {
      public function CatchBatteryIcon(w:int = 44, h:int = 36)
      {
         super(w,h);
      }
   }
}

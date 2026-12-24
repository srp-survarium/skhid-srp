package survarium.mission
{
   import survarium.controls.ShortMessage;

   // A text's time on the screen (the hud's clock, ms): full until its end, then fading as the game's
   // own short messages do.
   public class MissionSpan
   {
      public static const OVER:MissionSpan = new MissionSpan(Number.NEGATIVE_INFINITY);

      private var _end:Number;

      public function MissionSpan(end:Number)
      {
         _end = end;
      }

      // 1 full to 0 gone.
      public function strength(now:Number) : Number
      {
         return Math.max(0,Math.min(1,1 - (now - _end) / ShortMessage.FADE_MS));
      }
   }
}

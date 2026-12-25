package survarium.mission
{
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.geom.ColorTransform;
   import flash.utils.getTimer;
   import survarium.controls.MinimapObjectBasix;

   // A pin on the minimaps at a thing at which a man works: the game's base pin in red, larger, and it
   // pulses.
   public class MissionMapWorkedPin extends MinimapObjectBasix
   {
      private static const LARGER:Number = 1.3;
      // The pulse: so much larger at its widest, once in so many milliseconds.
      private static const SWELL:Number = 0.25;
      private static const PERIOD_MS:Number = 800;

      private var _holder:Sprite = new Sprite();

      public function MissionMapWorkedPin()
      {
         var pin:Base = MissionMapPin.picture();
         pin.transform.colorTransform = new ColorTransform(1,0.38,0.42);
         _holder.addChild(pin);
         addChild(_holder);
         pulse();
         addEventListener(Event.ADDED_TO_STAGE,beat);
         addEventListener(Event.REMOVED_FROM_STAGE,rest);
      }

      private function beat(event:Event) : void
      {
         addEventListener(Event.ENTER_FRAME,pulse);
      }

      private function rest(event:Event) : void
      {
         removeEventListener(Event.ENTER_FRAME,pulse);
      }

      private function pulse(event:Event = null) : void
      {
         var wave:Number = 0.5 - 0.5 * Math.cos(getTimer() / PERIOD_MS * 2 * Math.PI);
         _holder.scaleX = _holder.scaleY = LARGER * (1 + SWELL * wave);
      }
   }
}

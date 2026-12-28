package survarium.mission
{
   import flash.geom.ColorTransform;
   import survarium.controls.MinimapObjectBasix;

   // The goal's pin on the minimaps: the game's base pin in the yellow of the player's own arrow; at the
   // corner minimap's edge while its place is out of it.
   public class MissionMapPin extends MinimapObjectBasix
   {
      private static const SIZE:Number = 1.15;

      public function MissionMapPin()
      {
         var pin:Base = picture();
         pin.transform.colorTransform = new ColorTransform(1,0.86,0.2,1,20,10,0,0);
         addChild(pin);
      }

      // The base pin in the game's own white, as a mission's pins stand on the maps.
      internal static function picture() : Base
      {
         var pin:Base = new Base();
         pin.scaleX = pin.scaleY = SIZE;
         // its foot, not its middle, at the place
         pin.y = -2 * SIZE;
         return pin;
      }
   }
}

package survarium.modes
{
   import flash.geom.ColorTransform;

   // The places shown in a colour of their own, a bit each, and that colour: the players frozen in Freeze
   // Tag (FrozenPlaces) or fallen in a mission. The Tab list and both maps ask the same one.
   public class MarkedPlaces
   {
      public static const NONE:MarkedPlaces = new MarkedPlaces(0,0);

      private var _mask:uint;
      private var _colour:uint;

      public function MarkedPlaces(mask:uint, colour:uint)
      {
         super();
         this._mask = mask;
         this._colour = colour;
      }

      public function get mask() : uint
      {
         return this._mask;
      }

      public function get colour() : uint
      {
         return this._colour;
      }

      public function has(place:int) : Boolean
      {
         return place >= 0 && place < 32 && (this._mask & (1 << place)) != 0;
      }

      // A shape in the colour, its alpha its own (as the squad's dots are green).
      public static function tint(colour:uint) : ColorTransform
      {
         var tint:ColorTransform = new ColorTransform();
         tint.color = colour;
         return tint;
      }
   }
}

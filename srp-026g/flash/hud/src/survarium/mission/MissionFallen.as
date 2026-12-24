package survarium.mission
{
   import survarium.modes.MarkedPlaces;

   // The squad's other players who lie fallen, as the game tells each (by place): the colour they are shown in
   // and which of them are fallen.
   public class MissionFallen
   {
      // A fallen mate's name, dart and map mark: a colour nothing else has.
      public static const COLOUR:uint = 0xFF9A3C;

      private var _places:uint = 0;
      // The same while the places are, so that the list and the maps draw only on a change.
      private var _marked:MarkedPlaces = MarkedPlaces.NONE;

      // The player at `place` lies with `ms` left, below 0 no longer; whether he has just fallen.
      public function tell(place:int, ms:int) : Boolean
      {
         if(place < 0 || place >= 32)
         {
            return false;
         }
         var bit:uint = 1 << place;
         var lay:Boolean = (_places & bit) != 0;
         mark(ms < 0 ? _places & ~bit : _places | bit);
         return !lay && ms >= 0;
      }

      // The places to show in the colour.
      public function get marked() : MarkedPlaces
      {
         return _marked;
      }

      public function clear() : void
      {
         mark(0);
      }

      private function mark(places:uint) : void
      {
         if(places != _places)
         {
            _places = places;
            _marked = places == 0 ? MarkedPlaces.NONE : new MarkedPlaces(places,COLOUR,true);
         }
      }
   }
}

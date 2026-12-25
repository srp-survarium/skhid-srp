package survarium.mission
{
   // A player as a vote names him: by his place in the match, and whether it is this one.
   public class MissionVoter
   {
      private var _place:int;
      private var _isSelf:Boolean;

      public function MissionVoter(place:int, isSelf:Boolean)
      {
         _place = place;
         _isSelf = isSelf;
      }

      public function get place() : int
      {
         return _place;
      }

      public function get isSelf() : Boolean
      {
         return _isSelf;
      }
   }
}

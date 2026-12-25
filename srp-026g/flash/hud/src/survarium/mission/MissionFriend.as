package survarium.mission
{
   // A friend who waits, or comes, by a player's word, as a W line of the server tells him.
   public class MissionFriend
   {
      private var _comes:Boolean;
      private var _name:String;
      private var _by:int;
      private var _place:int;
      private var _canCall:Boolean;

      // `by`: the place of the player whose word it was, -1 this one's own; `place`: the friend's in the match;
      // `canCall`: this player can call him.
      public function MissionFriend(comes:Boolean, name:String, by:int, place:int, canCall:Boolean)
      {
         super();
         _comes = comes;
         _name = name;
         _by = by;
         _place = place;
         _canCall = canCall;
      }

      public function get comes() : Boolean
      {
         return _comes;
      }

      public function get name() : String
      {
         return _name;
      }

      public function get by() : int
      {
         return _by;
      }

      public function get place() : int
      {
         return _place;
      }

      public function get canCall() : Boolean
      {
         return _canCall;
      }
   }
}

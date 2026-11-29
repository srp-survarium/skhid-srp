package survarium.constants
{
   // What a room is (the server's RoomKind, rooms.rs): the list's `pin` field, read once by
   // RoomsWire.listKind and RoomsWire.stateKind.
   public class RoomKind
   {
      
      public static const OPEN:int = 0;
      
      // A PIN, its members alone: its matches pay nothing.
      public static const PRIVATE:int = 1;
      
      // A PIN, its teams filled with the server's bots: paid as Play vs Bots.
      public static const WITH_BOTS:int = 2;
      
      public function RoomKind()
      {
         super();
      }
      
      // Joining asks for its PIN.
      public static function hasPin(kind:int) : Boolean
      {
         switch(kind)
         {
            case PRIVATE:
            case WITH_BOTS:
               return true;
            default:
               return false;
         }
      }
      
      // Its match's results screen takes a drop card (drop_cards.md): all but a private room's.
      public static function takesDropCard(kind:int) : Boolean
      {
         switch(kind)
         {
            case PRIVATE:
               return false;
            default:
               return true;
         }
      }
   }
}

package survarium.constants
{
   // What a room is (the server's RoomKind, rooms.rs): two facts, one bit each, the list's `pin`
   // field as it is (RoomsWire.listKind) and a room state's head `pin` and `B` row
   // (RoomsWire.stateKind). Since 2026-12-07 a room with bots has a PIN or none (the owner's:
   // "allow with bots rooms without pins").
   public class RoomKind
   {

      public static const OPEN:int = 0;

      // Joining asks for its PIN.
      public static const PIN:int = 1;

      // Its teams filled with the server's bots: paid as Play vs Bots.
      public static const BOTS:int = 2;

      // A mission's room (rooms.md, "Mission rooms"): one team, its owner's to start.
      public static const MISSION:int = 4;

      public function RoomKind()
      {
         super();
      }

      // Joining asks for its PIN.
      public static function hasPin(kind:int) : Boolean
      {
         return (kind & PIN) != 0;
      }

      // Its matches have the server's bots.
      public static function hasBots(kind:int) : Boolean
      {
         return (kind & BOTS) != 0;
      }

      public static function hasMission(kind:int) : Boolean
      {
         return (kind & MISSION) != 0;
      }

      // A private room: its owner starts it (and arranges its teams where it has two), any
      // equipment, no team size or max level of its own (a PIN, bots, or a mission).
      public static function isPrivate(kind:int) : Boolean
      {
         return hasPin(kind) || hasBots(kind) || hasMission(kind);
      }

      // Its match's results screen takes a drop card (drop_cards.md): all but a PIN room of
      // players alone's, and a mission's.
      public static function takesDropCard(kind:int) : Boolean
      {
         return !hasMission(kind) && (hasBots(kind) || !hasPin(kind));
      }

      // Its marks before its name in the list and on its info line: "BOT", "PIN", or both.
      public static function marks(kind:int) : Array
      {
         var out:Array = [];
         if (hasBots(kind))
            out.push("BOT");
         if (hasPin(kind))
            out.push("PIN");
         return out;
      }
   }
}

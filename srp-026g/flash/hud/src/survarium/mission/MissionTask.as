package survarium.mission
{
   // One task of the mission as the match server's K line tells it (docs/notes/mission_panel.md).
   public class MissionTask
   {
      public static const OPEN:int = 0;
      public static const DONE:int = 1;
      public static const FAILED:int = 2;

      private static const OPTIONAL:int = 1;
      private static const LOST:int = 2;

      private var _number:int;
      private var _state:int;
      private var _flags:int;
      private var _done:int;
      private var _of:int;
      private var _title:String;
      private var _asks:String;

      // `number`: its place in the mission's order, as the goal's line names it. `of` 0: it is not counted.
      public function MissionTask(number:int, state:int, flags:int, done:int, of:int, title:String, asks:String)
      {
         _number = number;
         _state = state;
         _flags = flags;
         _done = done;
         _of = of;
         _title = title;
         _asks = asks;
      }

      // Whether a line's state and flags are ones this movie knows.
      public static function isKnown(state:Number, flags:Number) : Boolean
      {
         return state >= OPEN && state <= FAILED && flags <= (OPTIONAL | LOST);
      }

      public function get number() : int
      {
         return _number;
      }

      public function get optional() : Boolean
      {
         return (_flags & OPTIONAL) != 0;
      }

      // Done well: the box is ticked.
      public function get done() : Boolean
      {
         return _state == DONE && !failed;
      }

      // Failed, or what the mission was lost by: the box is crossed.
      public function get failed() : Boolean
      {
         return _state == FAILED || (_flags & LOST) != 0;
      }

      public function get open() : Boolean
      {
         return !done && !failed;
      }

      // "1 / 3" of a counted task, "" for another.
      public function get count() : String
      {
         return _of > 0 ? _done + " / " + _of : "";
      }

      public function get title() : String
      {
         return _title;
      }

      // What it asks, the longer text under the name; "" where the mission writes none.
      public function get asks() : String
      {
         return _asks;
      }
   }
}

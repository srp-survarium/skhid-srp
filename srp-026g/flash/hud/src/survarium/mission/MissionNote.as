package survarium.mission
{
   // A note that the squad has found, as the server's D line tells it.
   public class MissionNote
   {
      private var _number:int;
      private var _done:Boolean;
      private var _title:String;
      private var _words:String;

      public function MissionNote(number:int, done:Boolean, title:String, words:String)
      {
         _number = number;
         _done = done;
         _title = title;
         _words = words;
      }

      public function get number() : int
      {
         return _number;
      }

      // Its task is done.
      public function get done() : Boolean
      {
         return _done;
      }

      public function get title() : String
      {
         return _title;
      }

      public function get words() : String
      {
         return _words;
      }
   }
}

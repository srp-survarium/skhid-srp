package survarium.mission
{
   // One row of a talk's list: what the player can answer or ask.
   public class MissionAnswer
   {
      // Takes the job on, or starts or moves the mission.
      private static const GO:String = "y";
      // A question, or any other answer.
      private static const PLAIN:String = "w";
      // A question asked already.
      private static const ASKED:String = "g";
      // Cannot be given now; the reason stands beside it.
      public static const CLOSED:String = "d";
      // Not the server's: the vote without those who are not near, apart under the answers.
      public static const APART:String = "v";

      public static const KINDS:Array = [GO,PLAIN,ASKED,CLOSED];

      private static const YELLOW:uint = 0xF1E545;
      private static const YELLOW_UNMARKED:uint = 0xD9CF58;
      private static const WHITE_UNMARKED:uint = 0xC6CCC9;
      private static const ASKED_MARKED:uint = 0xE4E8E6;
      private static const ASKED_UNMARKED:uint = 0x8B9390;
      private static const DARK:uint = 0x7F8784;

      private var _kind:String;
      private var _label:String;
      private var _reason:String;
      private var _marksStart:Boolean;

      // `kind`: one of KINDS. `reason`: why it is closed, "" for one that can be given. `marksStart`:
      // the mark begins at this one.
      public function MissionAnswer(kind:String, label:String, reason:String, marksStart:Boolean)
      {
         _kind = kind;
         _label = label;
         _reason = reason;
         _marksStart = marksStart;
      }

      public function get label() : String
      {
         return _label;
      }

      public function get reason() : String
      {
         return _reason;
      }

      public function get marksStart() : Boolean
      {
         return _marksStart;
      }

      public function get open() : Boolean
      {
         return _kind != CLOSED;
      }

      public function get apart() : Boolean
      {
         return _kind == APART;
      }

      public function get goes() : Boolean
      {
         return _kind == GO;
      }

      public function colour(marked:Boolean) : uint
      {
         switch(_kind)
         {
            case GO:
               return marked ? YELLOW : YELLOW_UNMARKED;
            case ASKED:
               return marked ? ASKED_MARKED : ASKED_UNMARKED;
            case CLOSED:
               return DARK;
            default:
               return marked ? MissionLetters.WHITE : WHITE_UNMARKED;
         }
      }
   }
}

package survarium.mission
{
   // An open talk with somebody of the mission: what he says, what one can answer, and the mark on one
   // answer. It lasts as long as the talk; the next talk is another one.
   public class MissionTalk
   {
      private var _emblem:String;
      private var _name:String;
      private var _changed:Function;
      // The question told last, for the words that answer it.
      private var _question:String = "";
      private var _words:MissionWords = MissionWords.NONE;
      private var _answers:MissionRows = new MissionRows();
      private var _mark:int = 0;

      // `changed`: called when what it shows has changed.
      public function MissionTalk(emblem:String, name:String, changed:Function)
      {
         _emblem = emblem;
         _name = name;
         _changed = changed;
      }

      public function get emblem() : String
      {
         return _emblem;
      }

      public function get name() : String
      {
         return _name;
      }

      public function get words() : MissionWords
      {
         return _words;
      }

      // The rows under his words; none while he has more to say.
      public function get answers() : Array
      {
         return _words.isLast ? _answers.whole : [];
      }

      // The marked answer's place among them, from 0.
      public function get mark() : int
      {
         return _mark;
      }

      public function ask(question:String) : void
      {
         _question = question;
      }

      // New words: the answers to those before them are gone.
      public function say(text:String, page:int, pages:int) : void
      {
         _words = new MissionWords(text,_question,page,pages);
         _answers.clear();
         if(_words.isLast)
         {
            _question = "";
         }
         _changed();
      }

      public function answer(number:int, count:int, row:MissionAnswer) : void
      {
         _answers.take(number,count,row);
         _mark = start(_answers.whole);
         _changed();
      }

      // Where the mark begins: the row the server says, else the first.
      private static function start(rows:Array) : int
      {
         for(var i:int = 0; i < rows.length; i++)
         {
            if(rows[i].marksStart)
            {
               return i;
            }
         }
         return 0;
      }
   }
}

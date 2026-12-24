package survarium.mission
{
   // A talk with somebody of the mission: what he says, what one can answer, and the mark on one answer.
   public class MissionTalk
   {
      private var _open:Boolean = false;
      private var _emblem:String = "";
      private var _name:String = "";
      // The question told last, for the words that answer it.
      private var _question:String = "";
      private var _words:MissionWords = MissionWords.NONE;
      private var _answers:MissionRows = new MissionRows();
      private var _markToBe:int = 0;
      private var _mark:int = 0;

      public function get isOpen() : Boolean
      {
         return _open;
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

      public function begin(emblem:String, name:String) : void
      {
         _open = true;
         _emblem = emblem;
         _name = name;
         _question = "";
         _words = MissionWords.NONE;
         _answers.clear();
         _mark = _markToBe = 0;
      }

      public function end() : void
      {
         _open = false;
      }

      public function ask(question:String) : void
      {
         _question = question;
      }

      public function say(text:String, page:int, pages:int) : void
      {
         _words = new MissionWords(text,_question,page,pages);
         if(_words.isLast)
         {
            _question = "";
         }
      }

      public function answer(number:int, count:int, row:MissionAnswer, marked:Boolean) : void
      {
         if(marked)
         {
            _markToBe = number - 1;
         }
         if(_answers.take(number,count,row))
         {
            _mark = _markToBe;
            _markToBe = 0;
         }
      }
   }
}

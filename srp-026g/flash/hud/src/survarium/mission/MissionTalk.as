package survarium.mission
{
   import flash.utils.getTimer;

   // An open talk with somebody of the mission: what he says, what one can answer, and the mark on one
   // answer. It lasts as long as the talk; the next talk is another one. The player's keys move the mark and
   // pick; what a pick does is the match server's.
   public class MissionTalk
   {
      // No key picks for so long after something new has come: a key pressed twice does not answer what the
      // player has not seen.
      private static const NEW_MS:int = 300;
      // What the use key tells while there are words to read on: no answer, only "go on".
      private static const GO_ON:int = 0;

      private var _number:int;
      private var _emblem:String;
      private var _name:String;
      private var _tell:Function;
      private var _changed:Function;
      // The question told last, for the words that answer it.
      private var _question:String = "";
      private var _words:MissionWords = MissionWords.NONE;
      private var _brief:MissionRows = new MissionRows();
      private var _answers:MissionRows = new MissionRows();
      private var _mark:int = 0;
      // No key picks before this time (getTimer); after a pick none at all until something new comes.
      private var _mayPick:Number = 0;

      // `tell`: called with the talk's number and the row picked. `changed`: called when what it shows has
      // changed.
      public function MissionTalk(number:int, emblem:String, name:String, tell:Function, changed:Function)
      {
         _number = number;
         _emblem = emblem;
         _name = name;
         _tell = tell;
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

      // The rows between his words and the answers.
      public function get briefRows() : Array
      {
         return _words.isLast ? _brief.whole : [];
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

      // New words: the brief and the answers to those before them are gone.
      public function say(text:String, page:int, pages:int) : void
      {
         _words = new MissionWords(text,_question,page,pages);
         _brief.clear();
         _answers.clear();
         if(_words.isLast)
         {
            _question = "";
         }
         showNew();
      }

      public function brief(number:int, count:int, row:MissionBriefRow) : void
      {
         _brief.take(number,count,row);
         showNew();
      }

      public function answer(number:int, count:int, row:MissionAnswer) : void
      {
         _answers.take(number,count,row);
         _mark = start(_answers.whole);
         showNew();
      }

      private function showNew() : void
      {
         _mayPick = getTimer() + NEW_MS;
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

      // The wheel: the mark goes on by so many rows, round the list's ends, past the closed ones.
      public function turn(steps:int) : void
      {
         var rows:Array = this.answers;
         var way:int = steps < 0 ? -1 : 1;
         for(var left:int = Math.abs(steps); left > 0 && rows.length > 0; left--)
         {
            for(var tried:int = 0; tried < rows.length; tried++)
            {
               _mark = (_mark + way + rows.length) % rows.length;
               if(rows[_mark].open)
               {
                  break;
               }
            }
         }
         _changed();
      }

      // The keys 1 to 6: row `number` (from 1) at once.
      public function pick(number:int) : void
      {
         var rows:Array = this.answers;
         if(mayPick() && number >= 1 && number <= rows.length && rows[number - 1].open)
         {
            _mark = number - 1;
            tell(number);
            _changed();
         }
      }

      // The use key: the marked answer, or on to his next words.
      public function take() : void
      {
         if(_words.isLast)
         {
            pick(_mark + 1);
         }
         else if(mayPick())
         {
            tell(GO_ON);
         }
      }

      private function mayPick() : Boolean
      {
         return getTimer() >= _mayPick;
      }

      private function tell(row:int) : void
      {
         _mayPick = Number.POSITIVE_INFINITY;
         _tell(_number,row);
      }
   }
}

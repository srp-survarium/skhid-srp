package survarium.mission
{
   import flash.geom.Point;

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
      private var _nameOf:Function;
      // The squad's vote under it; null while none is told.
      private var _vote:MissionVote = null;
      // The question told last, for the words that answer it.
      private var _question:String = "";
      private var _words:MissionWords = MissionWords.NONE;
      private var _brief:MissionRows = new MissionRows();
      // The place of the brief's small map, in metres; null: it has none.
      private var _lens:Point = null;
      private var _answers:MissionRows = new MissionRows();
      private var _mark:int = 0;
      // No key picks before this time (MissionNow); after a pick none at all until something new comes.
      private var _mayPick:Number = 0;

      // `tell`: called with the talk's number and the row picked. `changed`: called when what it shows has
      // changed. `nameOf`: a player's name by his place.
      public function MissionTalk(number:int, emblem:String, name:String, tell:Function, changed:Function,
         nameOf:Function)
      {
         _number = number;
         _emblem = emblem;
         _name = name;
         _tell = tell;
         _changed = changed;
         _nameOf = nameOf;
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

      // The rows under his words; none while he has more to say. Who may start the vote without the absent
      // has that as one more row.
      public function get answers() : Array
      {
         var rows:Array = _words.isLast ? _answers.whole : [];
         if(rows.length == 0 || _vote == null || _vote.without.length == 0)
         {
            return rows;
         }
         return rows.concat(new MissionAnswer(MissionAnswer.APART,_vote.without,false));
      }

      // Whether the list stands with a row that can be picked: the arrows and Enter are then the talk's. A pick
      // leaves it so until new words come.
      public function get takesChoices() : Boolean
      {
         return this.answers.some(function(row:MissionAnswer, index:int, all:Array) : Boolean
         {
            return row.picks;
         });
      }

      public function get vote() : MissionVote
      {
         return _vote;
      }

      // The rows between his words and the answers.
      public function get briefRows() : Array
      {
         return _words.isLast ? _brief.whole : [];
      }

      // The marked answer's place among them, from 0.
      public function get lens() : Point
      {
         return _words.isLast ? _lens : null;
      }

      public function set lens(place:Point) : void
      {
         _lens = place;
         showNew();
      }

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
         _vote = null;
         _brief.clear();
         _lens = null;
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

      // The vote for a V line to tell, begun by the first one.
      public function tellVote() : MissionVote
      {
         if(_vote == null)
         {
            _vote = new MissionVote(_nameOf);
         }
         return _vote;
      }

      // Where the vote stands has been told: its rows may be others.
      public function voteChanged() : void
      {
         _mark = Math.max(0,Math.min(_mark,this.answers.length - 1));
         showNew();
      }

      // Who picked what has been told: no row has changed, and the keys go on picking.
      public function picksChanged() : void
      {
         _changed();
      }

      public function voteEnds() : void
      {
         if(_vote != null)
         {
            _vote = null;
            voteChanged();
         }
      }

      private function showNew() : void
      {
         _mayPick = MissionNow.ms() + NEW_MS;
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

      // The wheel and the arrows: the mark goes on by so many rows, round the list's ends.
      public function turn(steps:int) : void
      {
         var count:int = this.answers.length;
         if(count > 0)
         {
            _mark = ((_mark + steps) % count + count) % count;
         }
         _changed();
      }

      // The keys 1 to 6: row `number` (from 1) at once.
      public function pick(number:int) : void
      {
         var rows:Array = this.answers;
         if(mayPick() && number >= 1 && number <= rows.length && rows[number - 1].picks)
         {
            _mark = number - 1;
            tell(number);
            _changed();
         }
      }

      // Enter: the marked answer, never "go on".
      public function confirm() : void
      {
         if(this.answers.length > 0)
         {
            pick(_mark + 1);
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
         return MissionNow.ms() >= _mayPick;
      }

      // In a vote a pick can be changed; else nothing is picked until something new comes.
      private function tell(row:int) : void
      {
         // A scene's list of questions has no words: who has said "done" in it may still ask.
         if(_vote == null && _words != MissionWords.NONE)
         {
            _mayPick = Number.POSITIVE_INFINITY;
         }
         _tell(_number,row);
      }
   }
}

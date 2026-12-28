package survarium.mission
{
   import survarium.data.LocalizationData;

   // The squad's vote under an open talk, as the server's V lines tell it: the words at the talk's foot, the
   // bar that runs down while it is open, who picked what, the answer that won, and for who may the answer
   // that starts it without those who are not near. It lasts until the server says there is none.
   public class MissionVote
   {
      // Gives a player's name by his place.
      private var _nameOf:Function;
      private var _foot:String = "";
      private var _without:String = "";
      // How long the vote is open in all (0 while none runs), and when that is over (MissionNow).
      private var _whole:int = 0;
      private var _ends:Number = 0;
      // What the bar had left when the vote was over; NaN until then.
      private var _left:Number = NaN;
      private var _winner:int = 0;
      // By answer, from 1: who picked it, in the order of picking.
      private var _picked:Object = {};

      public function MissionVote(nameOf:Function)
      {
         _nameOf = nameOf;
      }

      public function get foot() : String
      {
         return _foot;
      }

      // The answer that starts the vote without those who are not near, "" where this player may not.
      public function get without() : String
      {
         return _without;
      }

      // The answer that won, from 1; 0 while the vote is not over.
      public function get winner() : int
      {
         return _winner;
      }

      public function picked(answer:int) : Array
      {
         return _picked[answer] == undefined ? [] : _picked[answer];
      }

      // How much of the bar is left, 0 to 1; NaN where no bar stands.
      public function part(now:Number) : Number
      {
         if(_whole == 0)
         {
            return NaN;
         }
         return (isNaN(_left) ? Math.max(0,_ends - now) : _left) / _whole;
      }

      public function runs(now:Number) : Boolean
      {
         return _whole > 0 && isNaN(_left) && now < _ends;
      }

      // Not everybody is near: `here` of `of` are.
      public function waiting(here:int, of:int) : void
      {
         _foot = MissionLetters.filledBoth(word("waiting"),String(here),String(of));
         _without = "";
         _whole = 0;
      }

      // The room's owner may now start without the players at the places `away`: to him an answer, to the
      // others a sentence about him.
      public function ownerMay(owner:MissionVoter, away:Array) : void
      {
         if(owner.isSelf)
         {
            _without = MissionLetters.filled(word("without"),names(away));
         }
         else
         {
            _foot += " " + MissionLetters.filledBoth(word("may"),_nameOf(owner.place),names(away));
         }
      }

      // The owner is one of the players at the places `away`: any of those near may start without them.
      public function anyNearMay(away:Array) : void
      {
         _foot += " " + MissionLetters.filled(word("may_you"),names(away));
         _without = MissionLetters.filled(word("without"),names(away));
      }

      // The vote runs, `left` of `whole` tenths of a second to go. Of two players one decides; of more the
      // most votes win, and he a tie.
      public function open(left:int, whole:int, decides:MissionVoter, voters:int, now:Number) : void
      {
         var rule:String = (voters > 2 ? "majority" : "decides") + (decides.isSelf ? "_you" : "");
         _foot = MissionLetters.filled(word(rule),_nameOf(decides.place));
         _without = "";
         _whole = whole * 100;
         _ends = now + left * 100;
         _left = NaN;
      }

      // It is over: the bar stands, and `answer` stays lit.
      public function win(answer:int, now:Number) : void
      {
         _winner = answer;
         _left = Math.max(0,_ends - now);
      }

      public function pick(answer:int, voters:Array) : void
      {
         _picked[answer] = voters;
      }

      private function names(places:Array) : String
      {
         return places.map(function(place:int, index:int, all:Array) : String
         {
            return _nameOf(place);
         }).join(", ");
      }

      private static function word(name:String) : String
      {
         return LocalizationData.getName("st_srp_hud_vote_" + name);
      }
   }
}

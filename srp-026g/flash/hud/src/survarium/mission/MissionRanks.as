package survarium.mission
{
   import survarium.controls.ShortMessage;

   // Which of the things that happen stand in the line with the dart (MissionEnemy): one table of ranks, and its
   // rules (docs/notes/mission_panel.md). Times are milliseconds of the panel's clock. No pictures here.
   //
   // A higher rank takes the line at once, a lower one never cuts a higher one short. Of one rank the newer takes it
   // once the first has been up long enough to be read, a grenade at once. A mate's fall and what stands (a man
   // breaking a thing, one calling for help) come, or come back, while they are true; an alarm waits a little; where an
   // enemy is or what he is about is never told late. A second row has one use: what is being broken, while a mate's
   // fall is told.
   public class MissionRanks
   {
      // The highest first.
      public static const TABLE:Array = [["grenade"],["down"],["breaking"],["calling","calling-help"],["alarm"],
         ["attacking","falling-back","holding"],["noticed","searching","calmed"]];
      private static const GRENADE:int = 1;
      private static const DOWN:int = 2;
      private static const BREAKING:int = 3;
      private static const ALARM:int = 5;
      // From this rank on the news is of the moment: told at once or not at all.
      private static const OF_THE_MOMENT:int = 6;

      public static const READ_MS:Number = 1500;
      public static const ALARM_WAITS_MS:Number = 3000;
      public static const LARGE_MS:Number = 3600;
      public static const SMALL_MS:Number = 2600;

      // Told of once: each is read for its time.
      private var _told:Array = [];
      // What stands for as long as it goes on, by kind.
      private var _standing:Object = {};
      // The claim that has the lower row, or null.
      private var _main:MissionClaim = null;

      public static function rank(kind:String) : int
      {
         for(var i:int = 0; i < TABLE.length; i++)
         {
            if(TABLE[i].indexOf(kind) >= 0)
            {
               return i + 1;
            }
         }
         return TABLE.length + 1;
      }

      // Whether its letters and dart are the large ones.
      public static function large(kind:String) : Boolean
      {
         return rank(kind) <= ALARM || kind == "attacking";
      }

      // Something has happened. News of the moment is taken only if it can show at once.
      public function tell(claim:MissionClaim, now:Number) : void
      {
         var level:int = rank(claim.kind);
         claim.came = now;
         if(level >= OF_THE_MOMENT)
         {
            var above:MissionClaim = best(now);
            if(above != null && (rank(above.kind) < level || rank(above.kind) == level && now - above.shown < READ_MS))
            {
               return;
            }
         }
         // of one rank only the newest waits
         _told = _told.filter(function(one:MissionClaim, i:int, all:Array) : Boolean
         {
            return rank(one.kind) != level || level != GRENADE && !isNaN(one.shown) && now - one.shown < READ_MS;
         });
         _told.push(claim);
      }

      // A mate fell: one who falls while a fall waits or is told joins it.
      public function down(claim:MissionClaim, now:Number) : void
      {
         for each(var one:MissionClaim in _told)
         {
            if(one.kind == "down" && !over(one,now))
            {
               one.who = one.who.concat(claim.who);
               one.at = claim.at;
               one.until = NaN;
               one.shown = NaN;
               return;
            }
         }
         claim.came = now;
         _told.push(claim);
      }

      // The mate at this place is up, dead or gone.
      public function up(place:int) : void
      {
         for each(var one:MissionClaim in _told)
         {
            if(one.kind == "down")
            {
               one.who = one.who.filter(function(mate:Object, i:int, all:Array) : Boolean { return mate.place != place; });
            }
         }
         _told = _told.filter(function(claim:MissionClaim, i:int, all:Array) : Boolean { return claim.who.length > 0; });
      }

      // It goes on from now, or goes on differently; null: it goes on no more.
      public function stand(kind:String, claim:MissionClaim) : void
      {
         var before:MissionClaim = _standing[kind];
         if(claim == null)
         {
            delete _standing[kind];
         }
         else
         {
            claim.shown = before != null ? before.shown : NaN;
            _standing[kind] = claim;
         }
         // The short line of the same call says nothing that the standing one does not, and would outlive it.
         if(kind == "calling")
         {
            _told = _told.filter(function(one:MissionClaim, i:int, all:Array) : Boolean { return one.kind != "calling-help"; });
         }
      }

      // What an enemy does is forgotten; a mate's fall stays.
      public function clearEnemy() : void
      {
         _told = _told.filter(function(one:MissionClaim, i:int, all:Array) : Boolean { return one.kind == "down"; });
      }

      public function clear() : void
      {
         _told = [];
         _standing = {};
         _main = null;
      }

      // The claims that show at `now`, the lower row first; none, one or two. While the player talks, only a fall.
      public function rows(now:Number, talking:Boolean = false) : Array
      {
         var top:MissionClaim = best(now,talking);
         // one that was cut off before it could be read is to be read again
         if(_main != null && _main != top && now - _main.shown < READ_MS)
         {
            _main.until = NaN;
         }
         else if(_main != null && _main != top && rank(_main.kind) == ALARM && _told.indexOf(_main) >= 0)
         {
            // one that was read is not told again
            _told.splice(_told.indexOf(_main),1);
         }
         if(_main != null && _main != top)
         {
            _main.shown = NaN;
         }
         _main = top;
         _told = _told.filter(function(one:MissionClaim, i:int, all:Array) : Boolean
         {
            return !over(one,now) && (rank(one.kind) < OF_THE_MOMENT || one == top);
         });
         if(top == null)
         {
            return [];
         }
         if(isNaN(top.shown))
         {
            top.shown = now;
         }
         if(isNaN(top.until))
         {
            top.until = now + (large(top.kind) ? LARGE_MS : SMALL_MS);
         }
         var breaking:MissionClaim = _standing["breaking"];
         return rank(top.kind) == DOWN && breaking != null && !talking ? [top,breaking] : [top];
      }

      // How strongly a claim of rows() shows at `now`, 1 full to 0 gone.
      public function strength(claim:MissionClaim, now:Number) : Number
      {
         return _standing[claim.kind] == claim ? 1 : new MissionSpan(claim.until).strength(now);
      }

      private function over(claim:MissionClaim, now:Number) : Boolean
      {
         if(!isNaN(claim.until))
         {
            return now >= claim.until + ShortMessage.FADE_MS;
         }
         return claim.kind == "alarm" && now - claim.came > ALARM_WAITS_MS;
      }

      // The claim of the highest rank that is to show at `now`; of one rank the one that has the line, until it has
      // been read, and then the newest.
      private function best(now:Number, talking:Boolean = false) : MissionClaim
      {
         var found:MissionClaim = null;
         var claims:Array = _told.concat();
         for each(var standing:MissionClaim in _standing)
         {
            claims.push(standing);
         }
         for each(var one:MissionClaim in claims)
         {
            var stands:Boolean = _standing[one.kind] == one;
            if(talking && one.kind != "down" || !stands && over(one,now))
            {
               continue;
            }
            if(found == null || goesBefore(one,found,now))
            {
               found = one;
            }
         }
         return found;
      }

      private function goesBefore(one:MissionClaim, other:MissionClaim, now:Number) : Boolean
      {
         var level:int = rank(one.kind);
         var against:int = rank(other.kind);
         if(level != against)
         {
            return level < against;
         }
         // of one rank: what stands says more than the short line
         if(_standing[one.kind] == one || _standing[other.kind] == other)
         {
            return _standing[one.kind] == one;
         }
         var first:MissionClaim = one.came < other.came ? one : other;
         var newer:MissionClaim = first == one ? other : one;
         var keeps:Boolean = level != GRENADE && !isNaN(first.shown) && now - first.shown < READ_MS;
         return one == (keeps ? first : newer);
      }
   }
}

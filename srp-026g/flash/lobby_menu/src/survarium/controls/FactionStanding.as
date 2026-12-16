package survarium.controls
{
   import survarium.Util;

   // The final threshold completes a circuit. The shop and the quest rules
   // still use lifetime unlocks, independently of this display rank.
   public final class FactionStanding
   {
      public var prestige:String = "";
      public var rank:uint;
      public var points:uint;
      public var next:uint;
      public var earned:uint;
      public var required:uint;

      public function FactionStanding(levels:Array, total:uint, unlocked:uint)
      {
         var last:uint = levels.length - 1;
         var cycle:uint = levels[last];
         points = total;
         rank = unlocked;
         if(cycle > 0 && total >= cycle)
         {
            var count:uint = Math.floor(total / cycle);
            // The game's Roman table ends at MMMCMXCIX.
            prestige = count < 4000 ? Util.getRomanNumeral(count) : String(count);
            points = total % cycle;
            rank = 0;
            while(rank < last && levels[rank + 1] <= points) ++rank;
         }
         var start:uint = levels[rank];
         next = rank < last ? levels[rank + 1] : start;
         earned = Math.max(0,points - start);
         required = Math.max(0,next - start);
      }

      public function title(name:String) : String
      {
         return prestige ? prestige + "  " + name : name;
      }
   }
}

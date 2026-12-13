package survarium.char
{
   // Another player's skill ranks (player_gear.md): srp sends them as ranking rows right before
   // each `93` of a player's kits, which names nobody, so they are that `93`'s. Header `G1;<n>` at
   // PLACE, then `<skill>.<points>,...` at the next places; read here once into
   // [{id, value}], or nothing when any row is not that.
   public final class PlayerSkills
   {
      public static const PLACE:Number = 2097600000;

      // The ranks of the rows taken last, for the next `93`; null: none came since the last one.
      private static var _pending:Array = null;

      // PlayerRanking.fillPlayers, first: rows at PLACE are the next player's skills (true: taken).
      public static function take(rows:Array) : Boolean
      {
         if(rows == null || rows.length == 0 || rows[0] == null || Number(rows[0].place) != PLACE)
         {
            return false;
         }
         _pending = parse(rows);
         return true;
      }

      // fill_victory_screen_player, first: the ranks sent with this `93` (null: none, a bot of a
      // results screen or an older server: its window has no skills).
      public static function claim() : Array
      {
         var ranks:Array = _pending;
         _pending = null;
         return ranks;
      }

      private static function parse(rows:Array) : Array
      {
         var head:Array = String(rows[0].nickname).split(";");
         if(head.length != 2 || head[0] != "G1" || !whole(head[1]))
         {
            return null;
         }
         var ranks:Array = [];
         var seen:Object = {};
         for(var i:int = 1; i < rows.length; i++)
         {
            if(rows[i] == null || Number(rows[i].place) != PLACE + i)
            {
               return null;
            }
            for each(var entry:String in String(rows[i].nickname).split(","))
            {
               var pair:Array = entry.split(".");
               if(pair.length != 2 || !whole(pair[0]) || !whole(pair[1]))
               {
                  return null;
               }
               var id:uint = uint(pair[0]);
               var points:uint = uint(pair[1]);
               if(points == 0 || points > 255 || id > 65535 || seen[id])
               {
                  return null;
               }
               seen[id] = true;
               ranks.push({
                  id:id,
                  value:points
               });
            }
         }
         return ranks.length == uint(head[1]) ? ranks : null;
      }

      private static function whole(text:String) : Boolean
      {
         return /^[0-9]{1,6}$/.test(text);
      }
   }
}

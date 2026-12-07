package survarium.char
{
   // Another player's skill ranks (player_gear.md): srp sends them as ranking rows right before
   // each `93` of a player's kits, which names nobody, so they are that `93`'s. Header
   // `G2;<n>;<build>;<icon>` at PLACE (the build in effect, 1 to 5, and the skill whose icon names
   // it, 0 none), then `<skill>.<points>,...` at the next places; read here once into
   // {ranks: [{id, value}], build, icon}, or nothing when any row is not that.
   public final class PlayerSkills
   {
      public static const PLACE:Number = 2097600000;

      // The ranks of the rows taken last, for the next `93`; null: none came since the last one.
      private static var _pending:Object = null;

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
      public static function claim() : Object
      {
         var skills:Object = _pending;
         _pending = null;
         return skills;
      }

      private static function parse(rows:Array) : Object
      {
         var head:Array = String(rows[0].nickname).split(";");
         if(head.length != 4 || head[0] != "G2" || !whole(head[1]) || !whole(head[2]) || !whole(head[3]))
         {
            return null;
         }
         var build:int = int(head[2]);
         if(build < 1 || build > 5 || uint(head[3]) > 65535)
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
         return ranks.length == uint(head[1]) ? {
            ranks:ranks,
            build:build,
            icon:int(head[3])
         } : null;
      }

      private static function whole(text:String) : Boolean
      {
         return /^[0-9]{1,6}$/.test(text);
      }
   }
}

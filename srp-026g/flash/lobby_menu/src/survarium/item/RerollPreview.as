package survarium.item
{
   import survarium.data.ItemRolls;
   import survarium.data.RollRows;
   import survarium.player.LocalPlayerProfile;

   public class RerollPreview
   {
      public static const START:int = 2097500001;
      private static var items:Object = {};
      public static var replyItem:uint;

      public static function clear() : void { items = {}; replyItem = 0; }

      public static function take(rows:Array) : Boolean
      {
         if(!rows || !rows.length || Number(rows[0].place) != START) return false;
         for each(var row:Object in rows)
         {
            var line:String = String(row.nickname);
            if(Number(row.place) != START || !/^[SW]2[0-9a-f]{24}[01]$/.test(line)) continue;
            var id:uint = parseInt(line.substr(2,8),16);
            if(line.charAt(0) == "W") replyItem = id;
            var state:Object = items[id];
            if(!state) items[id] = state = {pending:0};
            state.server = {seed:uint(parseInt(line.substr(10,8),16)),cost:uint(parseInt(line.substr(18,8),16)),paid:line.charAt(26) == "1"};
            if(!state.pending) state.local = copy(state.server);
         }
         return true;
      }

      private static function copy(s:Object) : Object { return {seed:s.seed,cost:s.cost,paid:s.paid}; }
      public static function state(item:uint) : Object { return items[item] ? items[item].local : null; }
      public static function waiting(item:uint) : Boolean { return items[item] && items[item].pending > 0; }

      public static function sent(item:uint, cost:uint, donor:uint = 0, modifier:Object = null) : void
      {
         items[item].pending++;
         LocalPlayerProfile.rerollSent(cost,item,donor,modifier);
      }

      public static function confirmed(item:uint) : void
      {
         var s:Object = items[item];
         if(!s || !s.pending || --s.pending) return;
         s.local = copy(s.server);
         var redraw:Function = s.redraw;
         s.redraw = null;
         if(redraw != null) redraw();
      }

      // Each native reply supersedes the earlier one. Draw the final confirmed state
      // after the last ordered mark, even when a refusal restored an older cursor.
      public static function defer(item:uint, redraw:Function) : Boolean
      {
         if(!waiting(item)) return false;
         items[item].redraw = redraw;
         return true;
      }

      private static function next(seed:uint) : uint
      {
         return uint(Number(seed) * 1664525 + 1013904223);
      }

      // RollRows is in the server's modification-ID order and contains its integer weights.
      public static function upgrade(item:Object) : Array
      {
         return draw(item,0,1);
      }

      public static function reroll(item:Object, replaced:uint) : Array
      {
         if(!replaced) return null;
         return draw(item,replaced,3);
      }

      private static function draw(item:Object, replaced:uint, count:uint) : Array
      {
         var s:Object = state(item.itemId);
         if(!s || s.paid) return null;
         var mask:String = ItemRolls.kinds[String(item.dictId)];
         if(!mask) return null;
         var allowed:Object = {};
         for each(var kind:String in mask.split(" ")) allowed[kind] = true;
         var held:Object = {};
         for each(var mod:Object in item.modifiers)
            if(!mod.isDefault && !mod.state && mod.id != replaced) held[mod.id] = true;
         for each(var row:Object in RollRows.rows)
            if(held[row.id]) delete allowed[row.kind];
         var pool:Array = [];
         for each(row in RollRows.rows)
            if(allowed[row.kind] && row.weight > 0 && row.id != replaced) pool.push(row);
         var result:Array = [];
         var kinds:Object = {};
         var seed:uint = s.seed ^ 0xa511e9b3;
         while(pool.length && result.length < count)
         {
            var fresh:Array = [];
            for each(row in pool) if(!kinds[row.kind]) fresh.push(row);
            var from:Array = fresh.length ? fresh : pool;
            var total:uint = 0;
            for each(row in from) total += row.weight;
            seed = next(seed);
            var ticket:uint = seed % total;
            for each(row in from)
            {
               if(ticket < row.weight) break;
               ticket -= row.weight;
            }
            result.push({id:row.id,icon:row.icon,state:0,props:[{prop_id:row.prop,prop_value:Number(row.value)}]});
            kinds[row.kind] = true;
            pool.splice(pool.indexOf(row),1);
         }
         if(!result.length) return null;
         s.seed = next(s.seed);
         s.paid = replaced != 0;
         return result;
      }
   }
}

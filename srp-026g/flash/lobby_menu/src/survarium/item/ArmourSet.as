package survarium.item
{
   import survarium.data.ArmourSets;
   import survarium.data.SetBonusLines;
   import survarium.data.Sets;

   // An armour set (docs/notes/set-bonuses.md): its pieces worn and, for a set with a bonus, the
   // bonus, which a kit that wears every piece has in its own player modifiers (the server puts it
   // there). The sets, their pieces (a copy or another form of a piece counts as the piece, in the
   // piece's slot) and their bonus lines are tables of the game data the movie ships with
   // (ArmourSets, Sets, SetBonusLines: srp-lobby-tables, movie.json `derived`); nothing of a set is
   // kept here.
   public final class ArmourSet
   {

      private var _key:String;

      public function ArmourSet(key:String)
      {
         super();
         _key = key;
      }

      // The set an item counts for as a piece, or null.
      public static function of(dictId:uint) : ArmourSet
      {
         var key:String = ArmourSets.set[String(dictId)];
         return key == null ? null : new ArmourSet(key);
      }

      // The set a kit wears whole (`worn`: its items' dictionary ids), or null.
      public static function whole(worn:Array) : ArmourSet
      {
         for each(var dictId:* in worn)
         {
            var set:ArmourSet = of(uint(dictId));
            if(set != null && set.missing(worn).length == 0)
            {
               return set;
            }
         }
         return null;
      }

      public function get key() : String
      {
         return _key;
      }

      // Its pieces' dictionary ids, in the table's order.
      public function get pieces() : Array
      {
         var ids:Array = [];
         for each(var id:String in String(Sets.pieces[_key]).split(" "))
         {
            ids.push(uint(id));
         }
         return ids;
      }

      // Its pieces a kit lacks (`worn`: the kit's items' dictionary ids), in the table's order: a
      // piece's slot holds no item of the set (one of a set's pieces a slot).
      public function missing(worn:Array) : Array
      {
         var has:Object = {};
         for each(var dictId:* in worn)
         {
            if(ArmourSets.set[String(dictId)] == _key)
            {
               has[ArmourSets.slot[String(dictId)]] = true;
            }
         }
         var lacks:Array = [];
         for each(var piece:uint in this.pieces)
         {
            if(!has[ArmourSets.slot[String(piece)]])
            {
               lacks.push(piece);
            }
         }
         return lacks;
      }

      // Its bonus lines, {icon, prop, value, index, add}: the modification's card line (its icon,
      // property and printed value) and what it adds to the kit's player modifier `index`.
      public function get lines() : Array
      {
         var lines:Array = [];
         for each(var row:Object in SetBonusLines.rows)
         {
            if(row.set == _key)
            {
               lines.push({icon:row.icon,prop:row.prop,value:ModificationRolls.value({prop_value:row.value}),index:row.index,add:Number(row.add)});
            }
         }
         return lines;
      }
   }
}

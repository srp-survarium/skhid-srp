package survarium.item
{
   import survarium.data.ArmourSets;
   import survarium.data.SetBonusLines;
   import survarium.data.Sets;

   // An armour set (docs/notes/set-bonuses.md): its pieces worn and, for a set with a bonus, the
   // bonus, which a kit that wears every piece has in its own player modifiers (the server puts it
   // there). A piece's slot covered by a worn piece of the set counts as worn (the Keeper's closed
   // helmet, a form of its helmet, covers the mask's: ArmourSets' `covers`). The sets, their pieces (a copy or another form of a piece counts as the piece, in the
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

      // Each item has one slot. A shared torso belongs to more than one two-piece
      // suit. Preserve the table's order for previews when no helmet is worn.
      public static function keys(dictId:uint) : Array
      {
         var names:String = ArmourSets.set[String(dictId)];
         return names == null || names == "" ? [] : names.split(" ");
      }

      public static function of(dictId:uint) : ArmourSet
      {
         var names:Array = keys(dictId);
         return names.length == 0 ? null : new ArmourSet(names[0]);
      }

      public static function shares(dictId:uint, choices:Array) : Boolean
      {
         for each(var key:String in keys(dictId))
         {
            if(choices.indexOf(key) != -1) return true;
         }
         return false;
      }

      // The set a kit wears whole (`worn`: its items' dictionary ids), or null.
      public static function whole(worn:Array) : ArmourSet
      {
         for each(var dictId:* in worn)
         {
            for each(var name:String in keys(uint(dictId)))
            {
               var set:ArmourSet = new ArmourSet(name);
               if(set.missing(worn).length == 0) return set;
            }
         }
         return null;
      }

      // The slots of a set the item `dictId` covers besides its own (its additional_model_slots):
      // none for most, the mask's for the Keeper's closed helmet.
      public static function covers(dictId:uint) : Array
      {
         var cells:* = ArmourSets.covers[String(dictId)];
         var slots:Array = [];
         for each(var slot:String in cells == null || cells == "" ? [] : String(cells).split(" "))
         {
            slots.push(int(slot));
         }
         return slots;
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
      // piece's slot holds no item of the set (one of a set's pieces a slot) and no worn piece of
      // the set covers it.
      public function missing(worn:Array) : Array
      {
         var has:Object = {};
         for each(var dictId:* in worn)
         {
            if(keys(uint(dictId)).indexOf(_key) != -1)
            {
               has[ArmourSets.slot[String(dictId)]] = true;
               for each(var covered:int in covers(uint(dictId)))
               {
                  has[String(covered)] = true;
               }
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

      // The text of each tree's skill points, the set card's line ("Technical skill points"): srp's
      // own, as the movie has srp's texts and not the skills tabs' names (the exe hands the tabs
      // theirs). srp's copy: armour_sets.rs `SKILL_POINTS_TEXTS`.
      private static const POINTS_TEXTS:Object = {
         3:"st_srp_skill_points_survival",
         4:"st_srp_skill_points_technical",
         5:"st_srp_skill_points_anomalies"
      };

      // The skill points the whole set gives (set-skill-points.md), {tree, points, text}: `tree` its
      // skills' branch, 3 to 5 (their line shows its tab's emblem, TreeEmblem), `text` their line's
      // key; null for a set that gives none.
      public function get skillPoints() : Object
      {
         var points:int = int(Sets.points[_key]);
         var tree:int = int(Sets.tree[_key]);
         return points > 0 ? {tree:tree,points:points,text:POINTS_TEXTS[tree]} : null;
      }

      // Whether the whole set gives anything: bonus lines, skill points or both.
      public function get hasBonus() : Boolean
      {
         return this.lines.length > 0 || this.skillPoints != null;
      }

      // Its bonus lines, {icon, prop, value, valueText, index, add}: the modification's card line (its icon,
      // property and printed value) and what it adds to the kit's player modifier `index`.
      public function get lines() : Array
      {
         var lines:Array = [];
         for each(var row:Object in SetBonusLines.rows)
         {
            if(row.set == _key)
            {
               lines.push({icon:row.icon,prop:row.prop,value:ModificationRolls.value({prop_value:row.value}),
                  valueText:row.valueText,index:row.index,add:Number(row.add)});
            }
         }
         return lines;
      }
   }
}

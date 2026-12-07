package survarium.item
{
   import survarium.Util;
   import survarium.controls.PlayerProfileBase;
   import survarium.data.IconContainer;
   import survarium.data.ItemDescriptor;
   import survarium.data.LocalizationData;
   import survarium.data.PropertiesDescriptor;
   import survarium.data.ArmourSets;
   import survarium.data.SetBonusLines;
   import survarium.data.Sets;
   import survarium.player.LocalPlayerProfile;

   // An armour set (docs/notes/set-bonuses.md): what the cards and the kit panel say of it, its
   // pieces worn and, for a set with a bonus, the bonus, which a kit that wears every piece has in
   // its own player modifiers (the server puts it there). The sets, their pieces (a copy or another
   // form of a piece counts as the piece, in the piece's slot) and their bonus lines are tables of
   // the game data the movie ships with (ArmourSets, Sets, SetBonusLines: srp-lobby-tables,
   // movie.json `derived`); nothing of a set is kept here.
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

      // The dictionary ids of what the kit an item belongs to wears: the kit of the profile shown
      // that wears it (the player's own, another player's window), else the player's own kit (an
      // item in the inventory or the shop).
      public static function kitOf(item:Object) : Array
      {
         for each(var profile:PlayerProfileBase in PlayerProfileBase.shown)
         {
            if(Boolean(item.itemId) && profile.wears(uint(item.itemId)))
            {
               return profile.wornDicts();
            }
         }
         return LocalPlayerProfile.me != null ? LocalPlayerProfile.me.wornDicts() : [];
      }

      public function get key() : String
      {
         return _key;
      }

      public function get name() : String
      {
         return LocalizationData.getName(Sets.name[_key]);
      }

      // "Set: Zubr UM-4": the set as a card's heading, the kit panel's line and a tooltip's source
      // name it.
      public function get label() : String
      {
         return LocalizationData.format("st_srp_armour_set",this.name);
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

      // A bonus line's text as an item's own line reads: "Weight limit: +3 kg", its value in the
      // line's colour (green a gain, red a loss; never the best roll's gold: a set's line rolls
      // nothing), or all of it grey for a set the kit does not wear whole.
      private static function lineText(line:Object, live:Boolean) : String
      {
         var description:Object = PropertiesDescriptor.getPropertiesDescriptor("properties").getPropertyDescription(line.prop);
         if(description == null)
         {
            return null;
         }
         var value:String = ModificationRolls.format(description,line.value);
         if(!live)
         {
            return Util.styledChar(description.prop_name + ": " + value,"gray");
         }
         return description.prop_name + ": " + Util.styledChar(value,ModificationRolls.plainStyle(description,line.value));
      }

      // The rows a piece's card shows under the item's own lines ({icon, label}, the card's
      // modifier rows): "Set: Zubr UM-4  4/5", then its bonus lines, if any, with their icons, grey
      // (dim) until the kit wears the whole set; `expanded` (Shift), the pieces the kit lacks, one a row.
      public function cardRows(worn:Array, expanded:Boolean) : Array
      {
         var pieces:Array = this.pieces;
         var lacks:Array = this.missing(worn);
         var live:Boolean = lacks.length == 0;
         var icons:IconContainer = IconContainer.getInstance("modifiers");
         var count:String = String(pieces.length - lacks.length) + "/" + String(pieces.length);
         var rows:Array = [{icon:null,heading:true,label:this.label + "  " + Util.styledChar(count,live ? "green" : "white")}];
         for each(var line:Object in this.lines)
         {
            var text:String = lineText(line,live);
            if(text != null)
            {
               rows.push({icon:icons.getIcon(line.icon),dim:!live,label:text});
            }
         }
         if(expanded)
         {
            var items:ItemDescriptor = ItemDescriptor.getItemDescriptor("InventoryItems");
            for each(var piece:uint in lacks)
            {
               var description:Object = items.getItemDescription(piece);
               if(Boolean(description.name))
               {
                  rows.push({icon:null,label:Util.styledChar(LocalizationData.format("st_srp_armour_set_missing",description.name),"gray")});
               }
            }
         }
         return rows;
      }

      // The kit panel's line for a kit that wears the set whole: "Set: Zubr UM-4 (Weight limit
      // +3 kg, Slow from bullets -10%)"; a set of no bonus, its name alone.
      public function get summary() : String
      {
         var properties:PropertiesDescriptor = PropertiesDescriptor.getPropertiesDescriptor("properties");
         var parts:Array = [];
         for each(var line:Object in this.lines)
         {
            var description:Object = properties.getPropertyDescription(line.prop);
            if(description != null)
            {
               parts.push(description.prop_name + " " + ModificationRolls.format(description,line.value));
            }
         }
         return parts.length == 0 ? this.label : this.label + " (" + parts.join(", ") + ")";
      }
   }
}

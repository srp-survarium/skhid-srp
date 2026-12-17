package survarium.item
{
   import survarium.constants.ItemRank;
   import survarium.data.ItemData;
   import survarium.data.ItemDescriptor;
   import survarium.data.PartMods;
   import survarium.data.PartSlots;

   // The lobby's modifier objects include the source modification ID (item_roll).
   // Decode the gun's part rows before cards, crafting and rerolls see its bonuses.
   public final class WeaponParts
   {
      private static var guns:Object;
      private static var slots:Object;
      private var stock:Array;
      private var worn:Object = {};

      public function WeaponParts(properties:Array)
      {
         stock = properties;
      }

      private static function readTables() : void
      {
         if(guns) return;
         guns = {};
         slots = {};
         var row:Object;
         for each(row in PartSlots.slots)
         {
            if(!guns[row.set]) guns[row.set] = {labels:{},mods:{}};
            guns[row.set].labels[row.slot] = row.label;
            for each(var part:String in row.parts.split(",")) slots[part] = row.slot;
         }
         for each(row in PartMods.mods) guns[row.gun].mods[row.modification] = row;
      }

      public static function hasSlots(gun:int) : Boolean
      {
         readTables();
         return gun in guns;
      }

      public static function label(gun:int, slot:int) : String
      {
         return hasSlots(gun) ? guns[gun].labels[slot] : null;
      }

      public static function slotOf(part:int) : int
      {
         readTables();
         return int(slots[part]);
      }

      // Dictionary ID or zero for an empty slot.
      public function inSlot(slot:int) : int
      {
         return int(worn[slot]);
      }

      // Reroll replies also carry the item's current set of modification rows.
      public static function rolls(gun:int, rows:Array) : Array
      {
         if(!rows || !hasSlots(gun)) return rows;
         var kept:Array = [];
         for each(var row:Object in rows)
            if(row.state || !guns[gun].mods[row.id]) kept.push(row);
         return kept;
      }

      // Both the whole inventory and a single-item update can replace the set
      // on the same instance. Restore its original card before fitting a new one.
      public static function update(item:ItemData, value:Object) : void
      {
         if(value.rarity_level != undefined) item.rank = value.rarity_level;
         var rows:Array = value.modifiers as Array;
         if(!rows) return;
         if(item.parts)
         {
            item.properties = item.parts.stock;
            item.parts = null;
         }
         var bonuses:Array = rolls(item.dictId,rows);
         item.modifiers = bonuses.concat(item.modifiersDefault);
         if(bonuses.length == rows.length) return;

         // The native rank already saturates at three. Rebuild it from the
         // base rarity and actual rolls, including when a gun has five parts.
         var base:Object = ItemDescriptor.getItemDescriptor("InventoryItems").getItemDescription(item.dictId);
         var rank:int = int(base.rarity_level);
         item.parts = new WeaponParts(item.properties);
         for each(var modifier:Object in rows)
         {
            if(modifier.state) continue;
            var part:Object = guns[item.dictId].mods[modifier.id];
            if(!part)
            {
               rank++;
               continue;
            }
            item.parts.worn[slotOf(part.part)] = part.part;
            if(part.capacity > 0) item.properties = item.parts.magazine(part);
         }
         item.rank = Math.min(rank,ItemRank.MAX);
      }

      // Property 162 carries empty/tactical clip duration (WeaponDetails).
      // Leave both the dictionary and other copies of this gun untouched.
      private function magazine(part:Object) : Array
      {
         var card:Array = [];
         for each(var prop:Object in stock)
         {
            if(prop.prop_id == 134) card.push({prop_id:134,prop_value:part.capacity});
            else if(prop.prop_id == 138 && part.reload_ms > 0)
               card.push({prop_id:138,prop_value:part.reload_ms / 1000});
            else if(prop.prop_id == 162 && part.reload_ms > 0 && part.reload_empty_ms > 0)
               card.push({prop_id:162,prop_value:part.reload_empty_ms / part.reload_ms});
            else card.push(prop);
         }
         return card;
      }
   }
}

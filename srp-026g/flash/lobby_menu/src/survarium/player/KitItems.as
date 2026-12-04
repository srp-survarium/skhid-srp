package survarium.player
{
   // What each of the kit's items adds, one entry an item that changes it
   // ({name, value}; the profile's, from the item's modifications: built-in,
   // rolled and defects): movement speed (prop 105: the armour's and the
   // pockets', and the first weapon's own movement parameter) and carry limit
   // (prop 106, kg: the armour's and the pockets'), health and stamina
   // regeneration (props 103 and 104). The totals are summed
   // from these lists. Each entry also has its item's category (items_dict's
   // item_category), for its row's group icon.
   public final class KitItems
   {
      // {name, value, category} of the armour and the pockets.
      public var speed:Array = [];
      // {name, value, category, killIcon} of the first weapon (the one in hand), or null;
      // killIcon its ui_desc/combat_log_icon (-1 if none).
      public var weapon:Object = null;
      public var limit:Array = [];
      // {name, value, category}: the armour's and the pockets' energy costs (prop 116 on index 19, prop 189 on index 67).
      public var stamina:Array = [];
      // {name, value, category}: the armour's and the pockets' health regeneration (prop 103)
      // and stamina regeneration (prop 104).
      public var regeneration:Array = [];
      public var staminaRegeneration:Array = [];
      // {name, value, category}: the seconds they add to the delay after a hit before health
      // regenerates (prop 171: the Rations' -1) and the share of the maximum they add to the limit
      // it stops at (prop 172).
      public var regenerationDelay:Array = [];
      public var regenerationLimit:Array = [];
   }
}

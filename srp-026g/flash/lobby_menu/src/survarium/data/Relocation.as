package survarium.data
{
   import survarium.constants.ItemPlace;

   // A move for the exe (`46 00`: relocate_item 0x288D60, apply_profile_items 0x2A5850;
   // lobby_requests.md). The exe reads each field's raw bits whatever the value's type (the count:
   // `movzx edi, word [esp+0x90]` at 0x289234), so a Number, such as an expression `a ? b : c` put
   // in a field, arrives as 0. Every field goes through a typed parameter here
   // (one-pocket-a-type.md, "Revision 28's bug").
   public class Relocation
   {
      public static function move(profile:uint, id:uint, dictId:uint, sourceSlot:uint, targetSlot:uint, count:uint) : Object
      {
         return {
            profile:profile,
            id:id,
            dict_id:dictId,
            sourceSlot:sourceSlot,
            targetSlot:targetSlot,
            count:count
         };
      }

      // The kit `kit` (fill_player_profile_items' {profileId, items: [{itemId, slotId,
      // condition_or_stack}], ...}) after `move` of an item that is no stack, as the server makes
      // it (the session rules' relocate; lobby-prediction.md): the item leaves every slot it was
      // in, and a slot it goes into is emptied first (its item back to the inventory). The same
      // move again changes nothing, so a guess can be made again over a server's kit that already
      // has it. A new object (the kit given is not changed), or null for a move of another kit, or
      // one from or to a place that is no kit's slot nor the inventory (the shop).
      public static function placed(kit:Object, move:Object) : Object
      {
         if(kit == null || uint(move.profile) != uint(kit.profileId))
         {
            return null;
         }
         var source:uint = uint(move.sourceSlot);
         var target:uint = uint(move.targetSlot);
         if(source > ItemPlace.INVENTORY || target > ItemPlace.INVENTORY)
         {
            return null;
         }
         var id:uint = uint(move.id);
         var items:Array = [];
         for each(var item:Object in kit.items)
         {
            if(uint(item.itemId) != id && (target == ItemPlace.INVENTORY || uint(item.slotId) != target))
            {
               items.push(item);
            }
         }
         if(target != ItemPlace.INVENTORY)
         {
            items.push({
               itemId:id,
               slotId:target,
               condition_or_stack:1
            });
         }
         var copy:Object = {};
         for(var key:String in kit)
         {
            copy[key] = kit[key];
         }
         copy.items = items;
         return copy;
      }

      // Which items a kit wears where: the same for the same items in the same slots, whatever
      // their order. A count is not in it: a guess moves no stack (placed), so two kits made from
      // the same server's kit have the same counts.
      public static function signature(kit:Object) : String
      {
         if(kit == null)
         {
            return "";
         }
         var worn:Array = [];
         for each(var item:Object in kit.items)
         {
            worn.push(uint(item.itemId) + "@" + uint(item.slotId));
         }
         worn.sort();
         return uint(kit.profileId) + ":" + worn.join(",");
      }
   }
}

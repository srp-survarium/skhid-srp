package survarium.range
{
   import flash.events.Event;
   import survarium.upgrade.UpgradeWindow;

   // The inventory menu's "Go to shooting range" (InventoryList.showContextMenu) on a weapon that is
   // no stack, owned or not (an inventory row, a kit's, a shop entry, locked or not): handed on as
   // this event, dispatched by the inventory list with the item's data. The lobby opens the
   // workshop's sandbox for it (LobbyMenu.openRangeSandbox, UpgradeWindow.openSandbox); its Go
   // starts the launch (RangeLaunch).
   public class RangeEntry extends Event
   {
      public static const CHOSEN:String = "rangeChosen";

      // The item the menu was opened on (survarium.data.ItemData): an owned weapon's inventory item,
      // or a shop entry (its itemId 0).
      public var item:Object;

      public function RangeEntry(type:String, item:Object)
      {
         super(type);
         this.item = item;
      }

      // Whether the range is offered for this item now: a weapon that is no stack, while the
      // player can go (RangeLaunch.canGo) or is at the shooting range's desk (DeskMode, the entry's
      // "Change weapon"). The one gate of the inventory's entry (InventoryList.offersRange) and of
      // the owned workshop's button (UpgradeWindow.rangeOffered).
      public static function offered(item:Object) : Boolean
      {
         return item != null && !item.isStack && UpgradeWindow.isWeaponCategory(int(item.category)) && (DeskMode.on || RangeLaunch.canGo());
      }

      override public function clone() : Event
      {
         return new RangeEntry(type,this.item);
      }
   }
}

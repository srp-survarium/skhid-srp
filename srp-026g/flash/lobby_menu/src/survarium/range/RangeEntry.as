package survarium.range
{
   import flash.events.Event;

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

      override public function clone() : Event
      {
         return new RangeEntry(type,this.item);
      }
   }
}

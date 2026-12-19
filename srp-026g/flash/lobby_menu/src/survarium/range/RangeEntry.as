package survarium.range
{
   import flash.events.Event;

   // The inventory menu's "Go to shooting range" (InventoryList.showContextMenu) on a weapon that is
   // no stack: an owned weapon (an inventory row, a kit's) goes at once as it is
   // (RangeLaunch.ownedText); any other (a shop entry, locked or not) is handed on as this event,
   // dispatched by the inventory list with the item's data: the workshop's sandbox takes it.
   public class RangeEntry extends Event
   {
      public static const UNOWNED:String = "rangeUnowned";

      // Whether the menu offers the range for weapons the account does not own: off until the
      // sandbox listens for UNOWNED (the one switch it turns on).
      public static var sandbox:Boolean = false;

      // The item the menu was opened on (survarium.data.ItemData): its dictId; itemId is 0 for a
      // shop entry.
      public var item:Object;

      public function RangeEntry(type:String, item:Object)
      {
         super(type);
         this.item = item;
      }

      // Whether the entry is offered for a weapon, owned or not.
      public static function offered(owned:Boolean) : Boolean
      {
         return owned || sandbox;
      }

      override public function clone() : Event
      {
         return new RangeEntry(type,this.item);
      }
   }
}

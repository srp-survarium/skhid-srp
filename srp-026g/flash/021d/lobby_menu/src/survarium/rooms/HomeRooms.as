package survarium.rooms
{
   import survarium.player.LocalPlayerProfile;

   public class HomeRooms
   {
      public static function available(win:RoomsWindow) : Boolean
      {
         return win != null && !win.inRoom && win._queueKey == 0 && win._steps.length == 0 && !win._busyAt && win._offer == null
            && win._offerAsk == null && LocalPlayerProfile.mayCreate();
      }

      public static function create(win:RoomsWindow) : void
      {
         if(available(win))
         {
            if(win.shown && win._view == "create" && win.createView.openedFromBots)
            {
               win.show(false);
               return;
            }
            win.show(true);
            win.createView.openFromBots();
         }
      }
   }
}

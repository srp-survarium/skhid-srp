package survarium.controls
{
   import flash.display.Sprite;
   import flash.events.Event;
   import survarium.data.LocalizationData;

   // The lobby plays offline (exe patch 389, docs/notes/offline-mode.md): the game signed in to
   // the server on the player's own computer, where only bot matches and private rooms are played.
   // Said first of the top bar's notices under the player panel (the server's maintenance and admin
   // notices follow it), on 0.21's maintenance label (LabelMaintence, as they are): OFFLINE in red,
   // that line after it. It stays for as long as the lobby lives; it takes no press. Its height
   // changes with its texts: CHANGE.
   public class OfflineNotice extends Sprite
   {
      private static const RED:String = "#E0533F";

      private static const WIDTH:Number = 389;

      private static const HEIGHT:Number = 33;

      private var _plate:SrvLabel;

      public function OfflineNotice()
      {
         super();
         mouseEnabled = false;
         mouseChildren = false;
         this._plate = new LabelMaintence();
         this._plate.setSize(WIDTH,HEIGHT);
         addChild(this._plate);
         LocalizationData.addCallback(this.texts,"st_srp_offline_badge");
      }

      // The texts, in the game's language (again when it gives them again).
      private function texts(value:* = null) : void
      {
         this._plate.htmlText = "<font color=\"" + RED + "\">" + LocalizationData.getName("st_srp_offline_badge")
            + "</font>  " + LocalizationData.getName("st_srp_offline_note");
         dispatchEvent(new Event(Event.CHANGE));
      }

      // Its height on the bar (the notices under it are laid out from it).
      public function get plateHeight() : Number
      {
         return HEIGHT;
      }
   }
}

package survarium.mission
{
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.text.TextField;
   import flash.utils.getTimer;
   import survarium.chat.HiddenLine;
   import survarium.constants.ChatChannel;
   import survarium.data.LocalizationData;

   // What a mission tells a player on the match screen (docs/notes/mission_panel.md). It knows no
   // mission: it shows what the match server's hidden lines say (MissionLines), and it is empty in a
   // match that is none.
   public class MissionPanel extends Sprite
   {
      private var _caption:MissionCaption;
      // Tells the hud that this match is a mission.
      private var _begun:Function;
      private var _send:Function = null;
      private var _running:Boolean = false;

      public function MissionPanel(letters:TextField, begun:Function)
      {
         mouseEnabled = mouseChildren = false;
         _caption = new MissionCaption(new MissionLetters(letters));
         _begun = begun;
         addChild(_caption);
      }

      // Takes every chat line of a mission, so that none shows in the chat, and does what the server's
      // say; false for any other line.
      public function receive(value:Object, send:Function) : Boolean
      {
         if(!HiddenLine.begins(value,MissionLines.PREFIX))
         {
            return false;
         }
         if(HiddenLine.isServers(value))
         {
            _send = send;
            MissionLines.tell(value.text,this);
         }
         return true;
      }

      // Whether this match has told the panel that it is a mission.
      public function get running() : Boolean
      {
         return _running;
      }

      // The server speaks first, writes in the language it is told, and then tells everything the player
      // should see. It speaks again and again; the panel answers once a match.
      public function begin() : void
      {
         // before the chat is up there is no way to answer
         if(_running || _send == null)
         {
            return;
         }
         _running = true;
         _begun();
         _send({text:MissionLines.PREFIX + "L " + LocalizationData.getName("st_srp_hud_language")},ChatChannel.ROOM);
      }

      public function say(name:String, words:String, seconds:int) : void
      {
         _caption.say(name,words,seconds * 1000,getTimer());
         follow();
      }

      public function set chatOpen(value:Boolean) : void
      {
         _caption.overChat = value;
      }

      public function place(screenWidth:Number, screenHeight:Number) : void
      {
         _caption.place(screenWidth,screenHeight);
      }

      // A new match.
      public function reset() : void
      {
         _running = false;
         _caption.clear();
         follow();
      }

      // Each frame while something of the panel runs out; none otherwise.
      private function follow(event:Event = null) : void
      {
         if(_caption.draw(getTimer()))
         {
            addEventListener(Event.ENTER_FRAME,this.follow);
         }
         else
         {
            removeEventListener(Event.ENTER_FRAME,this.follow);
         }
      }
   }
}

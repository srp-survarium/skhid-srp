package survarium.mission
{
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import flash.utils.getTimer;
   import survarium.data.LocalizationData;

   // What a mission tells a player on the match screen (docs/notes/mission_panel.md). It knows no
   // mission: it shows what the match server's lines say (MissionLines), and it is empty in a match that
   // is none.
   public class MissionPanel extends Sprite
   {
      // The game's calls (a harness puts its own).
      public var call:Function = ExternalInterface.call;

      private var _caption:MissionCaption;
      // Tells the hud that this match is a mission.
      private var _begun:Function;
      private var _running:Boolean = false;

      public function MissionPanel(letters:TextField, begun:Function)
      {
         mouseEnabled = mouseChildren = false;
         _caption = new MissionCaption(new MissionLetters(letters));
         _begun = begun;
         addChild(_caption);
      }

      // A line of the match server.
      public function hear(line:String) : void
      {
         MissionLines.tell(line,this);
      }

      // A line to the match server.
      private function tell(line:String) : void
      {
         call("srp_mission_line",line);
      }

      // Whether this match has told the panel that it is a mission.
      public function get running() : Boolean
      {
         return _running;
      }

      // The server speaks first; it writes in the language it is told, and then tells everything the
      // player should see.
      public function begin() : void
      {
         _running = true;
         _begun();
         tell("L " + LocalizationData.getName("st_srp_hud_language"));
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

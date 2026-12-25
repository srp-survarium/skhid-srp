package survarium.chat
{
   // The room's last lines at a match's start (the server's room_chat.rs): asked once the match chat
   // is up, with a token its retries share; the server sends the lines once a match, then
   // "<request>:done", which ends the asking. Lines are taken only while asking, so a late or repeated
   // answer never shows them twice.
   public class RoomHistory
   {
      public static const PREFIX:String = "#room-chat:";
      public static const CHANNEL:uint = 10;
      private static const RETRY_MS:int = 2000;
      private static const TRIES:int = 3;
      private var _state:Object = {kind:"waiting"};
      private var _show:Function;

      public function RoomHistory(show:Function)
      {
         this._show = show;
      }

      // A new match: asked again once its chat is up.
      public function reset() : void
      {
         this._state = {kind:"waiting"};
      }

      // Waiting for the chat, or a try still to send: the hud calls update each frame until not.
      public function get pending() : Boolean
      {
         return this._state.kind == "waiting" || this._state.kind == "asking" && this._state.tries < TRIES;
      }

      public function update(now:int, ready:Boolean, send:Function) : void
      {
         if(!ready || send == null)
            return;
         if(this._state.kind == "waiting")
         {
            // Plain digits: the server takes them, and the game's filter of bad words has no letters to star. (Not
            // from the date in hex: the game writes so large a number as a 32-bit one, half the time with a minus.)
            var nonce:String = String(now) + String(int(Math.random() * 1000000000));
            this._state = {kind:"asking", request:PREFIX + nonce, next:now, tries:0};
         }
         if(this._state.kind == "asking" && this._state.tries < TRIES && int(now - this._state.next) >= 0)
         {
            this._state.next = now + RETRY_MS;
            this._state.tries++;
            send({text:this._state.request},CHANNEL);
         }
      }

      // Every line of the room's channel in a match: the ask's own local echo (also one the game's filter has
      // put stars into) and the server's answers are consumed, a room line shown while asking, any other dropped.
      public function receive(value:Object) : Boolean
      {
         if(value.type != CHANNEL)
            return false;
         if(this._state.kind != "asking" || value.name != "System" && String(value.text).indexOf(PREFIX) == 0)
            return true;
         // The server's answers (this ask's, or another hud request's).
         if(value.name == "System" && String(value.text).charAt(0) == "#")
         {
            if(value.text == this._state.request + ":done")
               this._state = {kind:"done"};
            return true;
         }
         this._show(value);
         return true;
      }
   }
}

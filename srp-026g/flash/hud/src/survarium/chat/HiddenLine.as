package survarium.chat
{
   import survarium.constants.ChatChannel;

   // The lines of the room's channel that are no chat: what the hud asks and what the match server tells
   // it. Each begins with "#" and a word for whose it is.
   public class HiddenLine
   {
      // Whether `value` begins with `prefix`, whoever wrote it: the server, or the hud itself, whose own
      // lines the game gives back under the player's name.
      public static function begins(value:Object, prefix:String) : Boolean
      {
         return value.type == ChatChannel.ROOM && String(value.text).indexOf(prefix) == 0;
      }

      public static function isServers(value:Object) : Boolean
      {
         return value.name == "System";
      }
   }
}

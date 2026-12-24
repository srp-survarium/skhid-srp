package survarium.mission
{
   // The match server's hidden lines of a mission (docs/notes/mission_panel.md):
   // "#m:<kind> <field> <field>...|<text>". Each is told to the panel as a call with its values; a line
   // of an unknown kind, or with a field out of its domain, tells nothing.
   public class MissionLines
   {
      public static const PREFIX:String = "#m:";

      // No number of a line has more digits.
      private static const DIGITS:int = 6;

      // `line` begins with PREFIX.
      public static function tell(line:String, panel:MissionPanel) : void
      {
         var bar:int = line.indexOf("|");
         if(bar < 0)
         {
            return;
         }
         var fields:Array = line.substring(PREFIX.length,bar).split(" ");
         var text:String = line.substr(bar + 1);
         switch(fields[0])
         {
            case "M":
               panel.begin();
               break;
            case "S":
               tellSpeech(fields,text,panel);
         }
      }

      // S <seconds> <emblem>|<the speaker's name>|<his words>
      private static function tellSpeech(fields:Array, text:String, panel:MissionPanel) : void
      {
         var seconds:Number = whole(fields[1]);
         var bar:int = text.indexOf("|");
         var words:String = text.substr(bar + 1);
         if(!isNaN(seconds) && bar >= 0 && words.length > 0)
         {
            panel.say(text.substring(0,bar),words,seconds);
         }
      }

      // The whole number a field writes with at most DIGITS digits and nothing else, NaN for any other field.
      private static function whole(field:String) : Number
      {
         if(field == null || field.length == 0 || field.length > DIGITS)
         {
            return NaN;
         }
         for(var i:int = 0; i < field.length; i++)
         {
            if(field.charAt(i) < "0" || field.charAt(i) > "9")
            {
               return NaN;
            }
         }
         return Number(field);
      }
   }
}

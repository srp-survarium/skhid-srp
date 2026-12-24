package survarium.mission
{
   // The match server's lines of a mission (docs/notes/mission_panel.md):
   // "<kind> <field> <field>...|<text>". Each is told to the panel as a call with its values; a line of
   // an unknown kind, or with a field out of its domain, tells nothing.
   public class MissionLines
   {
      // No number of a line has more digits.
      private static const DIGITS:int = 6;

      public static function tell(line:String, panel:MissionPanel) : void
      {
         var bar:int = line.indexOf("|");
         if(bar < 0)
         {
            return;
         }
         var fields:Array = line.substring(0,bar).split(" ");
         var text:String = line.substr(bar + 1);
         switch(fields[0])
         {
            case "M":
               panel.begin();
               break;
            case "G":
               tellGoal(fields,text,panel);
               break;
            case "H":
               tellHint(fields,text,panel);
               break;
            case "S":
               tellSpeech(fields,text,panel);
               break;
            case "T":
               tellTalk(fields,text,panel);
               break;
            case "Q":
               panel.talk.ask(text);
               break;
            case "A":
               tellAnswer(fields,text,panel);
         }
      }

      // G <task> <seconds left or -> <pin>|<the goal's line>
      private static function tellGoal(fields:Array, text:String, panel:MissionPanel) : void
      {
         var task:Number = whole(fields[1]);
         var timed:Boolean = fields[2] != "-";
         var seconds:Number = timed ? whole(fields[2]) : 0;
         var goalPin:MissionPin = fields.length == 4 ? pin(fields[3]) : null;
         if(isNaN(task) || isNaN(seconds) || goalPin == null)
         {
            return;
         }
         panel.setGoal(task,text,goalPin);
         if(timed)
         {
            panel.runClock(seconds);
         }
         else
         {
            panel.stopClock();
         }
      }

      // H <seconds>|<the hint>
      private static function tellHint(fields:Array, text:String, panel:MissionPanel) : void
      {
         var seconds:Number = whole(fields[1]);
         if(!isNaN(seconds) && text.length > 0)
         {
            panel.hint(text,seconds);
         }
      }

      // S <seconds> <emblem> <how>|<the speaker's name>|<his words>: a caption
      // S - <emblem> <page> <pages>|<the speaker's name>|<his words>: in the open talk
      private static function tellSpeech(fields:Array, text:String, panel:MissionPanel) : void
      {
         var bar:int = text.indexOf("|");
         var words:String = text.substr(bar + 1);
         if(bar < 0 || words.length == 0)
         {
            return;
         }
         if(fields[1] == "-")
         {
            tellTalkWords(fields,words,panel);
            return;
         }
         var seconds:Number = whole(fields[1]);
         if(!isNaN(seconds))
         {
            panel.say(text.substring(0,bar),words,seconds);
         }
      }

      private static function tellTalkWords(fields:Array, words:String, panel:MissionPanel) : void
      {
         var page:Number = whole(fields[3]);
         var pages:Number = whole(fields[4]);
         if(page >= 1 && page <= pages)
         {
            panel.talk.say(words,page,pages);
         }
      }

      // T <talk> <emblem>|<the speaker's name>, or T -| at its end
      private static function tellTalk(fields:Array, text:String, panel:MissionPanel) : void
      {
         var number:Number = whole(fields[1]);
         if(fields[1] == "-")
         {
            panel.talk.end();
         }
         else if(!isNaN(number) && fields.length == 3)
         {
            panel.talk.begin(fields[2],text);
         }
      }

      // A <row> <kind> <rows> [*]|<the answer>, for a closed one <the answer>|<the reason>; "*": the mark
      // begins there
      private static function tellAnswer(fields:Array, text:String, panel:MissionPanel) : void
      {
         var row:Number = whole(fields[1]);
         var rows:Number = whole(fields[3]);
         var kind:String = fields[2];
         if(isNaN(row) || isNaN(rows) || MissionAnswer.KINDS.indexOf(kind) < 0)
         {
            return;
         }
         var bar:int = kind == MissionAnswer.CLOSED ? text.indexOf("|") : -1;
         var label:String = bar < 0 ? text : text.substring(0,bar);
         var reason:String = bar < 0 ? "" : text.substr(bar + 1);
         panel.talk.answer(row,rows,new MissionAnswer(kind,label,reason),fields[4] == "*");
      }

      // "-", "<x>,<y>,<z>" in centimetres of the map, or "@<place>" with a person's place in the match;
      // null for any other field.
      private static function pin(field:String) : MissionPin
      {
         if(field == "-")
         {
            return MissionPin.NONE;
         }
         if(field.charAt(0) == "@")
         {
            var place:Number = whole(field.substr(1));
            return isNaN(place) ? null : MissionPin.on(place);
         }
         var point:Array = field.split(",").map(centimetres);
         return point.length != 3 || point.some(isNotNumber) ? null : MissionPin.at(point[0] / 100,point[2] / 100);
      }

      private static function centimetres(value:String, index:int, all:Array) : Number
      {
         return value.charAt(0) == "-" ? -whole(value.substr(1)) : whole(value);
      }

      private static function isNotNumber(value:Number, index:int, all:Array) : Boolean
      {
         return isNaN(value);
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

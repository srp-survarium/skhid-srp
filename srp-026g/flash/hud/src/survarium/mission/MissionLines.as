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
            case "U":
               tellPrompt(fields,text,panel);
               break;
            case "N":
               tellTime(fields,panel);
               break;
            case "S":
               if(fields[1] == "-")
               {
                  tellInTalk(fields,text,panel.talk);
               }
               else
               {
                  tellCaption(fields,text,panel);
               }
               break;
            case "T":
               tellTalk(fields,text,panel);
               break;
            case "Q":
            case "A":
            case "B":
               tellInTalk(fields,text,panel.talk);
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

      // U <kind> <seconds the key is held, or ->|<the mission's words>; U - -| for no prompt
      private static function tellPrompt(fields:Array, text:String, panel:MissionPanel) : void
      {
         var seconds:Number = fields[2] == "-" ? 0 : whole(fields[2]);
         if(fields[1] == "-")
         {
            panel.setPrompt(MissionPrompt.NONE);
         }
         else if(MissionPrompt.isKind(fields[1]) && !isNaN(seconds))
         {
            panel.setPrompt(new MissionPrompt(fields[1],text,seconds * 1000));
         }
      }

      // N <seconds left> <r: it runs, s: it stands>|
      private static function tellTime(fields:Array, panel:MissionPanel) : void
      {
         var seconds:Number = whole(fields[1]);
         var runs:Boolean = fields[2] == MissionTime.RUNS;
         if(!isNaN(seconds) && (runs || fields[2] == MissionTime.STANDS))
         {
            panel.tellTime(seconds,runs);
         }
      }

      // S <seconds> <emblem> <how>|<the speaker's name>|<his words>
      private static function tellCaption(fields:Array, text:String, panel:MissionPanel) : void
      {
         var seconds:Number = whole(fields[1]);
         var way:String = fields[3];
         var words:String = afterBar(text);
         if(!isNaN(seconds) && MissionSpeaker.WAYS.indexOf(way) >= 0 && words.length > 0)
         {
            panel.say(text.substring(0,text.indexOf("|")),way,words,seconds);
         }
      }

      // T <talk> <emblem>|<the speaker's name>, or T -| at its end
      private static function tellTalk(fields:Array, text:String, panel:MissionPanel) : void
      {
         var number:Number = whole(fields[1]);
         if(fields[1] == "-")
         {
            panel.endTalk();
         }
         else if(!isNaN(number) && fields.length == 3)
         {
            panel.beginTalk(number,fields[2],text);
         }
      }

      // The lines of the open talk; they say nothing while none is open (null).
      private static function tellInTalk(fields:Array, text:String, talk:MissionTalk) : void
      {
         if(talk == null)
         {
            return;
         }
         switch(fields[0])
         {
            case "S":
               tellWords(fields,text,talk);
               break;
            case "Q":
               talk.ask(text);
               break;
            case "A":
               tellAnswer(fields,text,talk);
               break;
            case "B":
               tellBrief(fields,text,talk);
         }
      }

      // S - <emblem> <page> <pages>|<the speaker's name>|<his words>
      private static function tellWords(fields:Array, text:String, talk:MissionTalk) : void
      {
         var page:Number = whole(fields[3]);
         var pages:Number = whole(fields[4]);
         var words:String = afterBar(text);
         if(page >= 1 && page <= pages && words.length > 0)
         {
            talk.say(words,page,pages);
         }
      }

      // A <row> <kind> <rows> [*]|<the answer>, for a closed one <the answer>|<the reason>; "*": the mark
      // begins there
      private static function tellAnswer(fields:Array, text:String, talk:MissionTalk) : void
      {
         var row:Number = whole(fields[1]);
         var kind:String = fields[2];
         var rows:Number = whole(fields[3]);
         if(isNaN(row) || isNaN(rows) || MissionAnswer.KINDS.indexOf(kind) < 0)
         {
            return;
         }
         var closed:Boolean = kind == MissionAnswer.CLOSED && text.indexOf("|") >= 0;
         var label:String = closed ? text.substring(0,text.indexOf("|")) : text;
         talk.answer(row,rows,new MissionAnswer(kind,label,closed ? afterBar(text) : "",fields[4] == "*"));
      }

      // B <row> <rows> <word>|<the row>; of a time and a pay the server may tell the number alone (minutes,
      // silver)
      private static function tellBrief(fields:Array, text:String, talk:MissionTalk) : void
      {
         var number:Number = whole(fields[1]);
         var rows:Number = whole(fields[2]);
         var word:String = fields[3];
         if(isNaN(number) || isNaN(rows) || !MissionBriefRow.isWord(word))
         {
            return;
         }
         var count:Number = MissionBriefRow.isCounted(word) ? whole(text) : NaN;
         talk.brief(number,rows,isNaN(count) ? new MissionBriefRow(word,text) : MissionBriefRow.counted(word,count));
      }

      // What stands behind the first bar of a text, "" where there is none.
      private static function afterBar(text:String) : String
      {
         var bar:int = text.indexOf("|");
         return bar < 0 ? "" : text.substr(bar + 1);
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
         return point.length != 3 || point.some(isNotNumber) ? null : MissionPin.at(point[0] / 100,point[1] / 100,point[2] / 100);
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

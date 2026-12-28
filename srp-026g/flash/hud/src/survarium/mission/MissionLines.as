package survarium.mission
{
   import flash.geom.Point;

   // The match server's lines of a mission (docs/notes/mission_panel.md):
   // "<kind> <field> <field>...|<text>". Each is told to the panel as a call with its values; a line of
   // an unknown kind, or with a field out of its domain, tells nothing. Each reader says whether it told.
   public class MissionLines
   {
      // No number of a line has more digits.
      private static const DIGITS:int = 6;
      // The places of a match.
      private static const PLACES:int = 20;

      public static function tell(line:String, panel:MissionPanel) : Boolean
      {
         var bar:int = line.indexOf("|");
         if(bar < 0)
         {
            return false;
         }
         var fields:Array = line.substring(0,bar).split(" ");
         var text:String = line.substr(bar + 1);
         switch(fields[0])
         {
            case "M":
               panel.begin();
               return true;
            case "G":
               return tellGoal(fields,text,panel);
            case "J":
               return tellReady(fields,text,panel);
            case "H":
               return tellHint(fields,text,panel);
            case "I":
               return tellPins(fields,text,panel);
            case "O":
               return tellCircles(fields,text,panel);
            case "K":
               return tellTask(fields,text,panel);
            case "D":
               return tellNote(fields,text,panel);
            case "R":
               return tellNoteFound(fields,panel);
            case "Y":
               return tellKeys(fields,text,panel);
            case "E":
               return tellEnemy(fields,text,panel);
            case "U":
               return tellPrompt(fields,text,panel);
            case "W":
               return tellFriend(fields,text,panel);
            case "F":
               return tellNamed(fields,text,panel);
            case "X":
               return tellScene(fields,panel);
            case "N":
               return tellTime(fields,panel);
            case "L":
               return tellThing(fields,text,panel);
            case "S":
               return fields[1] == "-" ? tellInTalk(fields,text,panel.talk) : tellCaption(fields,text,panel);
            case "T":
               return tellTalk(fields,text,panel);
            case "V":
               return tellVote(fields,panel);
            case "C":
               return tellAsked(fields,text,panel);
            case "Q":
            case "A":
            case "B":
            case "Z":
               return tellInTalk(fields,text,panel.talk);
            default:
               return false;
         }
      }

      // The words under a goal whose thing no pin shows, by the mark of its line.
      private static const SEARCH_WORDS:Object = {
         "c":"st_srp_hud_goal_in_circle",
         "h":"st_srp_hud_goal_hint"
      };

      // G <task> <seconds left or -> <pin>|<the goal's line>
      // G <task> =<seconds left> <pin>|<the goal's line>|<why the clock stands>: it does not run down
      private static function tellGoal(fields:Array, text:String, panel:MissionPanel) : Boolean
      {
         var task:Number = whole(fields[1]);
         var timed:Boolean = fields[2] != "-";
         var stands:Boolean = fields.length > 2 && fields[2].charAt(0) == "=";
         var seconds:Number = timed ? whole(stands ? fields[2].substr(1) : fields[2]) : 0;
         var why:String = "";
         if(stands)
         {
            var bar:int = text.indexOf("|");
            why = text.substr(bar + 1);
            text = text.substring(0,bar);
         }
         var goalPin:MissionPin = fields.length == 4 || fields.length == 5 ? pin(fields[3]) : null;
         // c: the goal's thing is somewhere in a circle on the map; h: its task's page tells a hint
         var search:String = fields.length < 5 ? "" : SEARCH_WORDS[fields[4]];
         if(isNaN(task) || isNaN(seconds) || goalPin == null || search == null)
         {
            return false;
         }
         panel.setGoal(task,text,goalPin,search);
         if(stands)
         {
            panel.holdClock(seconds,why);
         }
         else if(timed)
         {
            panel.runClock(seconds);
         }
         else
         {
            panel.stopClock();
         }
         return true;
      }

      // I <pin> <pin>...|<label>|<label>...: the pins beside the goal's, all of them; I -| for none
      private static function tellPins(fields:Array, text:String, panel:MissionPanel) : Boolean
      {
         var places:Array = fields.slice(1);
         if(places.length == 1 && places[0] == "-")
         {
            panel.setSidePins([]);
            return true;
         }
         var labels:Array = text.split("|");
         if(places.length == 0 || places.length > MissionPanel.MOST_SIDE_PINS || labels.length != places.length)
         {
            return false;
         }
         var marks:Array = [];
         for(var i:int = 0; i < places.length; i++)
         {
            var inWorld:Boolean = String(places[i]).charAt(0) == "^";
            var at:MissionPin = pin(inWorld ? String(places[i]).substr(1) : places[i]);
            // A thing's pin has no name.
            if(at == null || at == MissionPin.NONE)
            {
               return false;
            }
            marks.push(new MissionSidePin(at,labels[i],inWorld));
         }
         panel.setSidePins(marks);
         return true;
      }

      // O <x>,<z>,<radius>[,<y>] ...|<label>|<label>... in centimetres, or O -|
      private static function tellCircles(fields:Array, text:String, panel:MissionPanel) : Boolean
      {
         var places:Array = fields.slice(1);
         if(places.length == 1 && places[0] == "-")
         {
            panel.setCircles([]);
            return true;
         }
         if(places.length == 0 || places.length > MissionPanel.MOST_SIDE_PINS)
         {
            return false;
         }
         var labels:Array = text.length == 0 ? [] : text.split("|");
         if(labels.length > 0 && labels.length != places.length)
         {
            return false;
         }
         var circles:Array = [];
         for(var i:int = 0; i < places.length; i++)
         {
            var numbers:Array = String(places[i]).split(",").map(centimetres);
            if((numbers.length != 3 && numbers.length != 4) || numbers.some(isNotNumber) || numbers[2] <= 0)
            {
               return false;
            }
            var label:String = i < labels.length ? labels[i] : "";
            var y:Number = numbers.length == 4 ? numbers[3] / 100 : 0;
            circles.push(new MissionCircle(numbers[0] / 100,numbers[1] / 100,numbers[2] / 100,label,y));
         }
         panel.setCircles(circles);
         return true;
      }

      // K <task> <state> <flags> <done> <of>|<its name>|<what it asks>
      private static function tellTask(fields:Array, text:String, panel:MissionPanel) : Boolean
      {
         var numbers:Array = fields.slice(1).map(function(field:String, index:int, all:Array) : Number
         {
            return whole(field);
         });
         var bar:int = text.indexOf("|");
         if(numbers.length != 5 || numbers.some(isNotNumber) || !MissionTask.isKnown(numbers[1],numbers[2])
            || numbers[3] > numbers[4] || bar <= 0 || afterBar(text).indexOf("|") >= 0)
         {
            return false;
         }
         panel.task(new MissionTask(numbers[0],numbers[1],numbers[2],numbers[3],numbers[4],text.substring(0,bar),
            afterBar(text)));
         return true;
      }

      // D <number> <0 | 1: its task is done>|<its name>|<its words>; D <number> -| takes it back
      private static function tellNote(fields:Array, text:String, panel:MissionPanel) : Boolean
      {
         var number:Number = whole(fields[1]);
         if(fields.length != 3 || isNaN(number))
         {
            return false;
         }
         if(fields[2] == "-")
         {
            panel.noNote(number);
            return true;
         }
         var bar:int = text.indexOf("|");
         if(fields[2] != "0" && fields[2] != "1" || bar <= 0 || afterBar(text).length == 0)
         {
            return false;
         }
         panel.note(new MissionNote(number,fields[2] == "1",text.substring(0,bar),afterBar(text)));
         return true;
      }

      // R <number> <own | mate>|: the note was just found, by this player or by another
      private static function tellNoteFound(fields:Array, panel:MissionPanel) : Boolean
      {
         var number:Number = whole(fields[1]);
         if(fields.length != 3 || isNaN(number) || fields[2] != "own" && fields[2] != "mate")
         {
            return false;
         }
         panel.noteFound(number,fields[2] == "own");
         return true;
      }

      // Y |<a key's name>|<another's>: what the squad holds that something needs; Y | for none
      private static function tellKeys(fields:Array, text:String, panel:MissionPanel) : Boolean
      {
         if(fields.length != 2 || fields[1] != "")
         {
            return false;
         }
         panel.keys(text.length == 0 ? [] : text.split("|"));
         return true;
      }

      // J r <row> <rows> <word>|<the row>: of the card that asks whether the squad is ready, before the line
      // that shows it. J w <who is ready or -> <of>|<the step's name>; J c <who> <of> <tenths left>|<name>
      // while the count runs; J -|: no card. A player is named as in a vote.
      private static function tellReady(fields:Array, text:String, panel:MissionPanel) : Boolean
      {
         if(fields[1] == "-")
         {
            panel.noReadiness();
            return true;
         }
         if(fields[1] == "r")
         {
            var row:Number = whole(fields[2]);
            var rows:Number = whole(fields[3]);
            var word:String = fields[4];
            if(isNaN(row) || isNaN(rows) || !MissionBriefRow.isWord(word))
            {
               return false;
            }
            var count:Number = MissionBriefRow.isCounted(word) ? whole(text) : NaN;
            panel.readyRow(row,rows,isNaN(count) ? new MissionBriefRow(word,text) : MissionBriefRow.counted(word,count));
            return true;
         }
         var counting:Boolean = fields[1] == "c";
         if(!counting && fields[1] != "w" || fields.length != (counting ? 5 : 4) || text.length == 0)
         {
            return false;
         }
         var ready:Array = fields[2] == "-" ? [] : String(fields[2]).split(",").map(listedVoter);
         var of:Number = whole(fields[3]);
         var left:Number = counting ? whole(fields[4]) * 100 : NaN;
         if(ready.indexOf(null) >= 0 || !(of > 0) || counting && isNaN(left))
         {
            return false;
         }
         panel.readiness(ready,of,text,left);
         return true;
      }

      // H <seconds>|<the hint>
      private static function tellHint(fields:Array, text:String, panel:MissionPanel) : Boolean
      {
         var seconds:Number = whole(fields[1]);
         if(isNaN(seconds) || text.length == 0)
         {
            return false;
         }
         panel.hint(text,seconds);
         return true;
      }

      // E <kind> <x>,<y>,<z>|<his name>: what an enemy does, where he was (whole centimetres)
      private static function tellEnemy(fields:Array, name:String, panel:MissionPanel) : Boolean
      {
         if(fields[1] == "breaking" || fields[1] == "calling")
         {
            return tellDeed(fields,name,panel);
         }
         var point:Array = fields.length == 3 ? String(fields[2]).split(",").map(centimetres) : [];
         if(MissionEnemy.words(fields[1]) == null || point.length != 3 || point.some(isNotNumber) || name.length == 0)
         {
            return false;
         }
         panel.enemy(fields[1],name,point[0] / 100,point[2] / 100);
         return true;
      }

      // E <breaking | calling> <x>,<y>,<z> <u | d | ->|<name>|<the mission's words>; E <kind> -| once it stands no more
      private static function tellDeed(fields:Array, text:String, panel:MissionPanel) : Boolean
      {
         if(fields.length == 3 && fields[2] == "-")
         {
            panel.standsNoMore(fields[1]);
            return true;
         }
         var point:Array = String(fields[2]).split(",").map(centimetres);
         var said:Array = text.split("|");
         var height:int = ["d","-","u"].indexOf(fields[3]) - 1;
         if(fields.length != 4 || height < -1 || point.length != 3 || point.some(isNotNumber) || said.length != 2
            || said[0].length == 0)
         {
            return false;
         }
         panel.standing(fields[1],said[0],said[1],point[0] / 100,point[2] / 100,height);
         return true;
      }

      // U <kind> <seconds the key is held, or ->|<the mission's words>; U - -| for no prompt
      private static function tellPrompt(fields:Array, text:String, panel:MissionPanel) : Boolean
      {
         var seconds:Number = fields[2] == "-" ? 0 : whole(fields[2]);
         if(fields[1] == "-")
         {
            panel.setPrompt(MissionPrompt.NONE);
            return true;
         }
         if(!MissionPrompt.isKind(fields[1]) || isNaN(seconds))
         {
            return false;
         }
         panel.setPrompt(new MissionPrompt(fields[1],text,seconds * 1000));
         return true;
      }

      // W <waits | comes> <friend's place> <who told him: a place, or you> <call | ->|<his name>; W - - - -| for none.
      private static function tellFriend(fields:Array, name:String, panel:MissionPanel) : Boolean
      {
         if(fields[1] == "-")
         {
            panel.noFriend();
            return true;
         }
         var comes:Boolean = fields[1] == "comes";
         var by:Number = fields[3] == "you" ? -1 : whole(fields[3]);
         if(fields.length != 5 || !comes && fields[1] != "waits" || isNaN(whole(fields[2])) || isNaN(by)
            || fields[4] != "call" && fields[4] != "-" || name.length == 0)
         {
            return false;
         }
         panel.friend(comes,name,by,whole(fields[2]),fields[4] == "call");
         return true;
      }

      // F <the named friends' places, by commas, or -> <the named neutrals' places, the same way>|
      private static function tellNamed(fields:Array, text:String, panel:MissionPanel) : Boolean
      {
         if(fields.length != 5 || text != "")
         {
            return false;
         }
         var bits:Array = fields.slice(1).map(function(list:String, i:int, all:Array) : Number { return places(list); });
         if(bits.some(isNotNumber))
         {
            return false;
         }
         panel.namedPeople(bits[0],bits[1],bits[2],bits[3]);
         return true;
      }

      // A bit for each place of a list by commas, - for none; NaN for anything else.
      private static function places(list:String) : Number
      {
         var bits:uint = 0;
         for each(var field:String in list == "-" ? [] : list.split(","))
         {
            var place:Number = whole(field);
            if(!(place < PLACES))
            {
               return NaN;
            }
            bits |= 1 << place;
         }
         return bits;
      }

      // N <seconds left> <r: it runs, s: it stands>|
      private static function tellTime(fields:Array, panel:MissionPanel) : Boolean
      {
         var seconds:Number = whole(fields[1]);
         var runs:Boolean = fields[2] == MissionTime.RUNS;
         if(isNaN(seconds) || !runs && fields[2] != MissionTime.STANDS)
         {
            return false;
         }
         panel.tellTime(seconds,runs);
         return true;
      }

      // L <w: a man works at it | c: what is left of it>|<the line>; L -| for none.
      private static function tellThing(fields:Array, text:String, panel:MissionPanel) : Boolean
      {
         var none:Boolean = fields[1] == "-";
         if(fields.length != 2 || !none && fields[1] != "w" && fields[1] != "c" || (text.length == 0) != none)
         {
            return false;
         }
         panel.thing(text,fields[1] == "w");
         return true;
      }

      // X <wanted> <of> <mine>|, or X -| when there is nothing to skip any more
      private static function tellScene(fields:Array, panel:MissionPanel) : Boolean
      {
         if(fields[1] == "-")
         {
            panel.notSkippable();
            return true;
         }
         var wanted:Number = whole(fields[1]);
         var of:Number = whole(fields[2]);
         var mine:Number = whole(fields[3]);
         if(isNaN(wanted) || isNaN(of) || of < 1 || wanted > of || mine != 0 && mine != 1)
         {
            return false;
         }
         panel.skippable(wanted,of,mine == 1);
         return true;
      }

      // S <seconds> <emblem> <how>|<the speaker's name>|<his words>
      private static function tellCaption(fields:Array, text:String, panel:MissionPanel) : Boolean
      {
         var seconds:Number = whole(fields[1]);
         var way:String = fields[3];
         var words:String = afterBar(text);
         if(isNaN(seconds) || MissionSpeaker.WAYS.indexOf(way) < 0 || words.length == 0)
         {
            return false;
         }
         panel.say(text.substring(0,text.indexOf("|")),way,words,seconds);
         return true;
      }

      // T <talk> <emblem>|<the speaker's name>, or T -| at its end
      private static function tellTalk(fields:Array, text:String, panel:MissionPanel) : Boolean
      {
         var number:Number = whole(fields[1]);
         if(fields[1] == "-")
         {
            panel.endTalk();
            return true;
         }
         if(isNaN(number) || fields.length != 3)
         {
            return false;
         }
         panel.beginTalk(number,fields[2],text);
         return true;
      }

      // The lines of the open talk; they say nothing while none is open (null).
      private static function tellInTalk(fields:Array, text:String, talk:MissionTalk) : Boolean
      {
         if(talk == null)
         {
            return false;
         }
         switch(fields[0])
         {
            case "S":
               return tellWords(fields,text,talk);
            case "Q":
               talk.ask(text);
               return true;
            case "A":
               return tellAnswer(fields,text,talk);
            case "B":
               return tellBrief(fields,text,talk);
            case "Z":
               return tellLens(fields,talk);
            default:
               return false;
         }
      }

      // S - <emblem> <page> <pages>|<the speaker's name>|<his words>
      private static function tellWords(fields:Array, text:String, talk:MissionTalk) : Boolean
      {
         var page:Number = whole(fields[3]);
         var pages:Number = whole(fields[4]);
         var words:String = afterBar(text);
         if(!(page >= 1 && page <= pages) || words.length == 0)
         {
            return false;
         }
         talk.say(words,page,pages);
         return true;
      }

      // A <row> <kind> <rows> [*]|<the answer>; "*": the mark begins there
      private static function tellAnswer(fields:Array, text:String, talk:MissionTalk) : Boolean
      {
         var row:Number = whole(fields[1]);
         var kind:String = fields[2];
         var rows:Number = whole(fields[3]);
         if(isNaN(row) || isNaN(rows) || MissionAnswer.KINDS.indexOf(kind) < 0)
         {
            return false;
         }
         talk.answer(row,rows,new MissionAnswer(kind,text,fields[4] == "*"));
         return true;
      }

      // B <row> <rows> <word>|<the row>; of a time and a pay the server may tell the number alone (minutes,
      // silver)
      private static function tellBrief(fields:Array, text:String, talk:MissionTalk) : Boolean
      {
         var number:Number = whole(fields[1]);
         var rows:Number = whole(fields[2]);
         var word:String = fields[3];
         if(isNaN(number) || isNaN(rows) || !MissionBriefRow.isWord(word))
         {
            return false;
         }
         var count:Number = MissionBriefRow.isCounted(word) ? whole(text) : NaN;
         talk.brief(number,rows,isNaN(count) ? new MissionBriefRow(word,text) : MissionBriefRow.counted(word,count));
         return true;
      }

      // Z <x>,<z> in centimetres: the place that the brief's small map shows
      private static function tellLens(fields:Array, talk:MissionTalk) : Boolean
      {
         var place:Array = fields.length == 2 ? fields[1].split(",").map(centimetres) : [];
         if(place.length != 2 || place.some(isNotNumber))
         {
            return false;
         }
         talk.lens = new Point(place[0] / 100,place[1] / 100);
         return true;
      }

      // V -| (no vote), V a @<place>| (the squad waits for this player), and of an open talk's vote:
      // V w <here> <of> <who may vote without or -> <the places of those away>|, V o <left> <whole> <who
      // decides> <voters>|, V x <the answer that won>|, V p <answer> <who picked it or ->|. A player is his
      // place, with a star after this player's own.
      private static function tellVote(fields:Array, panel:MissionPanel) : Boolean
      {
         if(fields[1] == "-")
         {
            panel.noVote();
            return true;
         }
         if(fields[1] == "a")
         {
            var awaited:MissionPin = fields.length == 3 ? pin(fields[2]) : null;
            if(awaited == null)
            {
               return false;
            }
            panel.awaited(awaited);
            return true;
         }
         var talk:MissionTalk = panel.talk;
         if(talk == null)
         {
            return false;
         }
         var told:Boolean = fields[1] == "p" ? tellPicked(fields,talk) : tellStanding(fields,talk);
         if(told)
         {
            panel.notAwaited();
         }
         return told;
      }

      private static function tellStanding(fields:Array, talk:MissionTalk) : Boolean
      {
         var first:Number = whole(fields[2]);
         var second:Number = whole(fields[3]);
         switch(fields[1])
         {
            case "w":
               if(!tellWaiting(fields,talk,first,second))
               {
                  return false;
               }
               break;
            case "o":
               var decides:MissionVoter = voter(fields[4]);
               var voters:Number = whole(fields[5]);
               if(isNaN(first) || !(second > 0) || decides == null || isNaN(voters))
               {
                  return false;
               }
               talk.tellVote().open(first,second,decides,voters,MissionNow.ms());
               break;
            case "x":
               if(!(first >= 1))
               {
                  return false;
               }
               talk.tellVote().win(first,MissionNow.ms());
               break;
            default:
               return false;
         }
         talk.voteChanged();
         return true;
      }

      // V w <here> <of> <who may start without the others: - nobody, * any of those near, the owner's place> <away>|
      private static function tellWaiting(fields:Array, talk:MissionTalk, here:Number, of:Number) : Boolean
      {
         var owner:MissionVoter = voter(fields[4]);
         var away:Array = String(fields[5]).split(",").map(place);
         if(isNaN(here) || isNaN(of) || (fields[4] != "-" && fields[4] != "*" && owner == null) || away.some(isNotNumber))
         {
            return false;
         }
         talk.tellVote().waiting(here,of);
         if(fields[4] == "*")
         {
            talk.tellVote().anyNearMay(away);
         }
         else if(owner != null)
         {
            talk.tellVote().ownerMay(owner,away);
         }
         return true;
      }

      private static function tellPicked(fields:Array, talk:MissionTalk) : Boolean
      {
         var answer:Number = whole(fields[2]);
         var voters:Array = fields[3] == "-" ? [] : String(fields[3]).split(",").map(listedVoter);
         if(!(answer >= 1) || voters.indexOf(null) >= 0)
         {
            return false;
         }
         talk.tellVote().pick(answer,voters);
         talk.picksChanged();
         return true;
      }

      private static function voter(field:String) : MissionVoter
      {
         var isSelf:Boolean = field != null && field.charAt(field.length - 1) == "*";
         var at:Number = place(isSelf ? field.substr(0,field.length - 1) : field);
         return isNaN(at) ? null : new MissionVoter(at,isSelf);
      }

      private static function listedVoter(field:String, index:int, all:Array) : MissionVoter
      {
         return voter(field);
      }

      // A player's place, NaN for any other field.
      private static function place(field:String, index:int = 0, all:Array = null) : Number
      {
         var at:Number = whole(field);
         return at < PLACES ? at : NaN;
      }

      // Of the questions inside a short scene: C <who>|<the question> (this player asked it, its answer plays),
      // C w <who has not said "done" yet>| (to one who has), C -| (neither)
      private static function tellAsked(fields:Array, text:String, panel:MissionPanel) : Boolean
      {
         if(fields.length == 2 && fields[1] == "-")
         {
            panel.noneAsked();
            return true;
         }
         if(fields.length == 3 && fields[1] == "w")
         {
            var others:Array = fields[2] == "-" ? [] : String(fields[2]).split(",").map(listedVoter);
            if(others.indexOf(null) >= 0)
            {
               return false;
            }
            panel.doneWaitsFor(others);
            return true;
         }
         var asker:MissionVoter = fields.length == 2 ? voter(fields[1]) : null;
         if(asker == null || text.length == 0)
         {
            return false;
         }
         panel.asked(asker,text);
         return true;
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
         // Only a point is worked at.
         var worked:Boolean = field.charAt(0) == "!";
         var point:Array = (worked ? field.substr(1) : field).split(",").map(centimetres);
         if(point.length != 3 || point.some(isNotNumber))
         {
            return null;
         }
         var make:Function = worked ? MissionPin.worked : MissionPin.at;
         return make(point[0] / 100,point[1] / 100,point[2] / 100);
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

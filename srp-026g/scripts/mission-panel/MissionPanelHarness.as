package
{
   import flash.display.*;
   import flash.events.*;
   import flash.net.URLLoader;
   import flash.net.URLRequest;
   import flash.system.*;
   import flash.text.TextField;
   import flash.utils.getQualifiedClassName;
   import flash.utils.getTimer;

   // The hud's mission panel (docs/notes/mission_panel.md) in the hud movie's own root, fed line by
   // line from lines.txt, whose head says what a line of it does. Ends with "MISSION RESULT pass" or
   // "MISSION RESULT fail".
   public class MissionPanelHarness extends Sprite
   {
      private static const ROOM_CHANNEL:int = 10;
      private static const PLAYER:String = "Wanderer";
      private static const FRAMES_A_STEP:int = 2;

      private var _loader:Loader = new Loader();
      private var _hud:*;
      private var _steps:Array;
      private var _sent:Array = [];
      private var _until:int = 0;
      private var _frames:int = 0;
      private var _case:String;
      private var _failures:int = 0;

      public function MissionPanelHarness()
      {
         _loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,
            function(e:UncaughtErrorEvent):void
            {
               e.preventDefault();
               fail("uncaught " + e.error + (e.error is Error ? " " + Error(e.error).getStackTrace() : ""));
            });
         _loader.contentLoaderInfo.addEventListener(Event.INIT,function(e:Event):void { stage.addChild(_loader.content); });
         _loader.load(new URLRequest("hud.swf"),new LoaderContext(false,new ApplicationDomain()));
         var lines:URLLoader = new URLLoader();
         lines.addEventListener(Event.COMPLETE,function(e:Event):void { _steps = String(lines.data).split("\n"); });
         lines.load(new URLRequest("lines.txt"));
         addEventListener(Event.ENTER_FRAME,this.tick);
      }

      private function tick(e:Event) : void
      {
         if(_hud == null)
         {
            if(_steps == null || _loader.content == null || Object(_loader.content).mission == null) return;
            _hud = _loader.content;
         }
         if(getTimer() < _until || ++_frames % FRAMES_A_STEP != 0) return;
         if(_steps.length == 0)
         {
            removeEventListener(Event.ENTER_FRAME,this.tick);
            trace("MISSION RESULT " + (_failures == 0 ? "pass" : "fail: " + _failures));
            return;
         }
         var step:String = _steps.shift();
         try
         {
            take(step);
         }
         catch(error:Error)
         {
            fail(step + ": " + error.getStackTrace());
         }
      }

      private function take(step:String) : void
      {
         var gap:int = step.indexOf(" ");
         var word:String = gap < 0 ? step : step.substring(0,gap);
         var rest:String = gap < 0 ? "" : step.substr(gap + 1);
         if(step.length == 0 || word == ";") return;
         if(step.charAt(0) == "[")
         {
            begin(step);
            return;
         }
         if(step.charAt(0) == "#")
         {
            hear("System",ROOM_CHANNEL,step);
            return;
         }
         switch(word)
         {
            case "from":
               var from:Array = rest.split(" ",2);
               hear(from[0],from[1],rest.substr(from.join(" ").length + 1));
               break;
            case "chat":
               _hud.focus_chat(rest == "open");
               break;
            case "wait":
               _until = getTimer() + int(rest);
               break;
            case "shot":
               trace("MISSION SHOT " + rest);
               _until = getTimer() + 2000;
               break;
            case "=":
               expect(rest);
               break;
            default:
               fail("no such step: " + step);
         }
      }

      // A match's start, as the game tells it: Team Deathmatch's mode, with its bars and its clock.
      private function begin(name:String) : void
      {
         _case = name;
         _sent = [];
         _hud.set_localization_data({st_srp_hud_language:"en"});
         _hud.reset();
         _hud.set_game_type(4);
         _hud.add_tab({id:1,name:"All",channels:[5],channel_to_send:5,closable:false});
         _hud.show_game_info(true);
         _hud.set_match_time("12:10");
         _hud.chat.send_function = function(line:Object, channel:int):void
         {
            if(line.text.indexOf("#m:") == 0) _sent.push(channel + " " + line.text);
            // the game gives a line back to the one who sent it
            hear(PLAYER,channel,line.text);
         };
      }

      private function hear(name:String, channel:int, text:String) : void
      {
         _hud.add_chat_message({type:channel,name:name,text:text});
      }

      private function expect(what:String) : void
      {
         var gap:int = what.indexOf(" ");
         var name:String = gap < 0 ? what : what.substring(0,gap);
         var wanted:String = gap < 0 ? "" : what.substr(gap + 1);
         var got:String = shown(name);
         if(got == wanted)
         {
            trace("MISSION ok " + _case + " " + what);
         }
         else
         {
            fail(name + ": \"" + got + "\", wanted \"" + wanted + "\"");
         }
      }

      private function shown(name:String) : String
      {
         switch(name)
         {
            case "speaker": return words("MissionCaption",0);
            case "words": return words("MissionCaption",1);
            case "words-foot": return String(foot(field("MissionCaption",1)));
            case "match-clock": return _hud.progress_indicator.visible ? "there" : "gone";
            case "sent": return _sent.join(", ");
            case "chat": return chat();
            default: return "no such thing";
         }
      }

      private function part(name:String) : DisplayObjectContainer
      {
         for(var i:int = 0; i < _hud.mission.numChildren; i++)
         {
            var child:DisplayObject = _hud.mission.getChildAt(i);
            if(getQualifiedClassName(child) == "survarium.mission::" + name) return child as DisplayObjectContainer;
         }
         return null;
      }

      // A part's `index`-th text.
      private function field(name:String, index:int) : TextField
      {
         var parent:DisplayObjectContainer = part(name);
         for(var i:int = 0; i < parent.numChildren; i++)
         {
            var found:TextField = parent.getChildAt(i) as TextField;
            if(found != null && index-- == 0) return found;
         }
         return null;
      }

      // What it says, "" while it does not show.
      private function words(name:String, index:int) : String
      {
         var text:TextField = field(name,index);
         return text.parent.visible && text.parent.alpha > 0 && text.visible && text.alpha > 0 ? text.text : "";
      }

      // The lines in the chat's window, each on one line.
      private function chat() : String
      {
         var log:DisplayObjectContainer = _hud.chat.messageContainer;
         var lines:Array = [];
         for(var i:int = 0; i < log.numChildren; i++)
         {
            var line:* = log.getChildAt(i);
            if(line is MovieClip && line.textContainer != null)
               lines.push(line.textContainer.textField.text.replace(/\s+/g," ").replace(/ $/,""));
         }
         return lines.join(", ");
      }

      private static function foot(text:TextField) : int
      {
         return Math.round(text.y + text.height);
      }

      private function fail(what:String) : void
      {
         _failures++;
         trace("MISSION FAIL " + _case + " " + what);
      }
   }
}

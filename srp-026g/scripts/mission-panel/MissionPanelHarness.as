package
{
   import flash.display.*;
   import flash.events.*;
   import flash.net.URLLoader;
   import flash.geom.Matrix;
   import flash.geom.Point;
   import flash.geom.Rectangle;
   import flash.net.URLRequest;
   import flash.system.*;
   import flash.text.TextField;
   import flash.utils.getQualifiedClassName;

   // The hud's mission panel (docs/notes/mission_panel.md) in the hud movie's own root, fed line by
   // line from lines.txt, whose head says what a line of it does. Ends with "MISSION RESULT pass" or
   // "MISSION RESULT fail".
   public class MissionPanelHarness extends Sprite
   {
      // The hud draws a change in its next frame at the latest.
      private static const FRAMES_BEFORE_A_LOOK:int = 2;
      private static const MISSION:int = 200;
      // Texts whose middles are nearer than this stand on one line of a talk.
      private static const LINE_APART:Number = 12;
      private static const TEXTS:Object = {st_srp_hud_language:"en",st_srp_hud_radio:"Radio",
         st_srp_hud_by_radio:"by radio",st_srp_hud_border_faction:"Settlers",
         st_srp_hud_talk_use:"E",st_srp_hud_talk_choose:"choose",st_srp_hud_talk_wheel:"wheel",
         st_srp_hud_talk_move:"move",st_srp_hud_talk_next:"next",st_srp_hud_brief_where:"Where",
         st_srp_hud_brief_who:"Who",st_srp_hud_brief_time:"Time",st_srp_hud_brief_pay:"Pay",
         st_srp_hud_brief_time_value:"up to %1$s minutes",st_srp_hud_brief_pay_value:"%1$s silver",
         st_srp_hud_use_talk:"Talk (E)",st_srp_hud_use_own:"%1$s (E)",st_srp_hud_use_locked:"Locked",
         st_srp_hud_use_needs:"Needs: %1$s",st_srp_hud_use_progress:"Progress: %1$s%",
         st_srp_hud_time_left:"Time left",st_srp_hud_time_left_five_minutes:"5 minutes left",
         st_srp_hud_time_left_one_minute:"1 minute left",st_srp_hud_enemy_alarm:"raised the alarm!",
         st_srp_hud_enemy_grenade:"threw a grenade!",st_srp_hud_enemy_noticed:"noticed something",
         st_srp_hud_enemy_searching:"is looking for you",st_srp_hud_enemy_calmed:"calmed down",
         st_srp_hud_enemy_holding:"is digging in",st_srp_hud_enemy_falling_back:"is falling back",
         st_srp_hud_enemy_attacking:"is going on the attack!",st_srp_hud_enemy_calling_help:"is calling for help!",
         st_srp_hud_down:"You are down: %1$s s",st_srp_hud_down_give_up:"Hold %1$s to give up",
         st_srp_hud_down_give_up_key:"K",st_srp_hud_down_help_stops:"If the help stops, you die.",
         st_srp_hud_down_helping:"%1$s is helping you",st_srp_hud_mate_down:"is down!",
         st_srp_hud_mates_down:"%1$s and %2$s are down!",
         st_srp_hud_use_help:"Help %1$s (E)",st_srp_hud_use_help_own:"Help %1$s (E), your medkit",
         st_srp_hud_use_nokit:"No medkit",st_srp_hud_use_open:"Open (E)",
         st_srp_hud_friend_waits:"%1$s waits.",st_srp_hud_friend_coming:"%1$s is coming.",
         st_srp_hud_friend_told_by:"Told by",st_srp_hud_friend_called_by:"Called by",st_srp_hud_friend_you:"you",
         st_srp_hud_call_hold:"Hold %1$s to call him",st_srp_hud_call_unbound:"Call him: no key, set it in Controls",
         st_srp_hud_call_key:"B",st_srp_hud_key_unbound:"unbound",st_srp_hud_task_optional:"optional",
         st_srp_hud_tasks_done:"%1$s done",st_srp_hud_tasks_more_done:"%1$s more done",
         st_srp_hud_vote_awaited:"Your squad is waiting for you",st_srp_hud_vote_decides:"%1$s decides.",
         st_srp_hud_vote_decides_you:"You decide.",st_srp_hud_vote_majority:"Most votes win. A tie: %1$s decides.",
         st_srp_hud_vote_majority_you:"Most votes win. A tie: you decide.",st_srp_hud_vote_may:"%1$s may vote without %2$s.",
         st_srp_hud_vote_may_you:"You may vote without %1$s.",st_srp_hud_vote_waiting:"Waiting for the others: %1$s of %2$s here.",
         st_srp_hud_vote_without:"Vote without %1$s",st_srp_hud_scene_skip:"Skip %1$s",
         st_srp_hud_scene_skip_vote:"Skip: %1$s of %2$s %3$s",st_srp_hud_scene_skipped:"Skip: %1$s of %2$s",
         st_srp_hud_talk_awaited:"Waiting for %1$s",
         st_srp_hud_note:"Note",st_srp_hud_note_close:"close",
         st_srp_hud_goal_in_circle:"Somewhere in the circle on the map",st_srp_hud_goal_hint:"Hint: hold Tab",
         st_srp_hud_note_found:"Note found",st_srp_hud_note_hold_tab:"Hold Tab to read it",
         st_srp_hud_note_task:"Task",st_srp_hud_note_page:"Page",st_srp_hud_note_have:"You have",
         st_srp_hud_ready_press:"Ready",st_srp_hud_ready_take_back:"Cancel",
         st_srp_hud_ready_waiting:"Waiting for the others",
         st_srp_hud_ready_count:"Ready: %1$s of %2$s",st_srp_hud_ready_starts:"Starting in %1$s s"};

      private var _loader:Loader = new Loader();
      private var _hud:*;
      private var _steps:Array;
      // The lines the match server's telling writes for a whole mission, each after its second.
      private var _server:Array;
      private var _sent:Array = [];
      // What the game was told last of the pin in the world.
      // What the game was told of the world's pins last: the goal's values, and by slot the others'.
      private var _pin:String = "";
      private var _marks:Object = {};
      private var _talking:Array = [];
      private var _listing:Array = [];
      // Where the hud said its words stand.
      private var _kept:Array = [];
      // What the game was told of the mission's friends: the named places' bits, "+" the place of the one who waits.
      private var _friends:Array = [];
      // What the game was told last of the finder's note and of Tab's notes, which give them their keys.
      private var _noteKeys:Object = {card:0,page:0};
      private var _until:int = 0;
      // The movie's clock and the steps' waits run by the frames drawn, not by the machine's time: on a busy
      // machine a frame takes longer, and nothing else changes.
      private static const FRAME_MS:Number = 1000 / 60;
      private static const CLOCK_START_MS:int = 100000;
      private var _ticks:int = 0;
      private var _now:int = CLOCK_START_MS;
      // The faintest and the strongest a player's dot showed on the corner minimap since "watch".
      private var _faintest:Number = 1;
      private var _watching:Boolean = false;
      private var _frames:int = 0;
      private var _case:String = "[before the first match]";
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
         var whole:URLLoader = new URLLoader();
         whole.addEventListener(Event.COMPLETE,function(e:Event):void { _server = String(whole.data).split("\n"); });
         whole.load(new URLRequest("whole.txt"));
         addEventListener(Event.ENTER_FRAME,this.tick);
      }

      private function tick(e:Event) : void
      {
         if(_hud == null)
         {
            if(_steps == null || _server == null || _loader.content == null || Object(_loader.content).mission == null) return;
            _hud = _loader.content;
            _loader.contentLoaderInfo.applicationDomain.getDefinition("survarium.mission::MissionNow").ms = now;
         }
         _now = CLOCK_START_MS + int(++_ticks * FRAME_MS);
         if(_watching) _faintest = Math.min(_faintest,faintestDot(_hud.minimap));
         if(_now < _until || ++_frames % FRAMES_BEFORE_A_LOOK != 0) return;
         if(_steps.length == 0)
         {
            removeEventListener(Event.ENTER_FRAME,this.tick);
            trace("MISSION RESULT " + (_failures == 0 ? "pass" : "fail: " + _failures));
            return;
         }
         // What is done between two looks is done in one frame: a slow machine stretches no time in it.
         var step:String;
         do
         {
            step = _steps.shift();
            try
            {
               take(step);
            }
            catch(error:Error)
            {
               fail(step + ": " + error.getStackTrace());
            }
         }
         while(_steps.length > 0 && _now >= _until && looks(step) == looks(_steps[0]));
      }

      // What the movie reads as its clock.
      private function now() : int
      {
         return _now;
      }

      private static function looks(step:String) : Boolean
      {
         return step.charAt(0) == "=";
      }

      private function take(step:String) : void
      {
         var gap:int = step.indexOf(" ");
         var word:String = gap < 0 ? step : step.substring(0,gap);
         var rest:String = gap < 0 ? "" : step.substr(gap + 1);
         if(step.length == 0 || word == ";") return;
         if(step.charAt(0) == "[")
         {
            begin(step,MISSION);
            return;
         }
         switch(word)
         {
            case "<":
               _hud.mission_line(rest);
               break;
            case "tab":
               _hud.show_player_list(rest == "held");
               break;
            case "alt":
               _hud.show_map_names(rest == "held");
               break;
            case "chat":
               _hud.focus_chat(rest == "open");
               break;
            case "ranks":
               new RanksCheck(_loader.contentLoaderInfo.applicationDomain,fail).run();
               trace("MISSION ok " + _case + " ranks");
               break;
            case "server":
               serverLines();
               break;
            case "refused":
               if(_hud.mission.hear(rest)) fail("taken: " + rest);
               break;
            case "face":
               var pose:Array = rest.split(" ");
               _hud.update_local_player(Number(pose[0]),Number(pose[1]),Number(pose[2]),0);
               break;
            case "say":
               _hud.show_chat(true);
               _hud.add_tab({id:1,name:"All",channels:[5],channel_to_send:5});
               _hud.add_chat_message({type:5,name:rest.split("|")[0],text:rest.split("|")[1]});
               break;
            case "type":
               _hud.chat.text_inpput.text = rest;
               break;
            case "down":
               var lies:Array = rest.split(" ");
               _hud.mission_down(int(lies[0]),lies.length > 1 ? int(lies[1]) : 30000);
               break;
            case "help":
               _hud.mission_help(int(rest.split(" ")[0]),int(rest.split(" ")[1]));
               break;
            case "helping":
               _hud.mission_helping(int(rest.split(" ")[0]),Number(rest.split(" ")[1]));
               break;
            case "giving":
               _hud.mission_giving_up(Number(rest));
               break;
            case "mate":
               _hud.mission_mate(int(rest.split(" ")[0]),int(rest.split(" ")[1]));
               break;
            case "turn":
               _hud.mission_talk_turn(int(rest));
               break;
            case "confirm":
               _hud.mission_talk_confirm();
               break;
            case "player":
               _hud.mission_player(int(rest.split(" ")[0]),rest.indexOf(" ") < 0 ? "" : rest.substr(rest.indexOf(" ") + 1));
               break;
            case "pick":
               _hud.mission_talk_pick(int(rest));
               break;
            case "note-turn":
               _hud.mission_note_turn(int(rest));
               break;
            case "note-pick":
               _hud.mission_note_pick(int(rest));
               break;
            case "hit":
               _hud.on_hit_v(1,0,10);
               break;
            case "fired":
               _hud.mission_shot();
               break;
            case "take":
               _hud.mission_use(true);
               _hud.mission_use(false);
               break;
            case "use":
               _hud.mission_use(rest == "held");
               break;
            case "game":
               _hud.set_context(rest);
               break;
            case "mode":
               begin(_case,int(rest));
               break;
            case "scene":
               _hud.mission_scene(rest == "off" ? 0 : 1,rest == "off" ? 0 : Number(rest));
               break;
            case "interface":
               _hud.hide_interface(rest == "hidden");
               break;
            case "calling":
               _hud.mission_call(int(rest));
               break;
            case "languages":
               languages();
               break;
            case "in":
               _hud.set_localization_data(dictionary(rest));
               break;
            case "unbound":
               var texts:Object = {};
               for(var key:String in TEXTS) texts[key] = TEXTS[key];
               texts.st_srp_hud_call_key = TEXTS.st_srp_hud_key_unbound;
               _hud.set_localization_data(texts);
               break;
            case "map":
               _hud.set_minimap_position(int(rest));
               break;
            case "named":
               _hud.set_game_type(int(rest));
               break;
            case "players":
               _hud.update_players(players(rest));
               break;
            case "list":
               _hud.list_set_players(rest.split(", ").map(listed));
               break;
            case "wait":
               _until = _now + int(rest);
               break;
            case "watch":
               _faintest = 1;
               _watching = true;
               _until = _now + int(rest);
               break;
            case "shot":
               trace("MISSION SHOT " + rest);
               _until = _now + 2000;
               break;
            case "=":
               expect(rest);
               break;
            default:
               fail("no such step: " + step);
         }
      }

      // Every line the server writes tells the panel something.
      private function serverLines() : void
      {
         var told:int = 0;
         for each(var line:String in _server)
         {
            var at:Array = /^\s*[0-9.]+ (.*?)\r?$/.exec(line) as Array;
            if(at == null) continue;
            told++;
            if(!_hud.mission.hear(at[1])) fail("not taken: " + at[1]);
         }
         if(told == 0) fail("no line of the server's");
      }

      // A match's start, as the game tells it.
      private function begin(name:String, mode:int) : void
      {
         _case = name;
         _sent = [];
         _talking = [];
         _listing = [];
         _hud.set_localization_data(TEXTS);
         _hud.reset();
         _hud.set_game_type(mode);
         _hud.show_game_info(true);
         _hud.set_match_time("12:10");
         _hud.set_game_progress(3,1);
         _hud.set_minimap_props({map:"level_01"});
         _hud.update_local_player(0,0,0,0);
         _hud.update_players([]);
         // only what the panel tells from here on: the reset above takes the last case's friends back
         _friends = [];
         _noteKeys = {card:0,page:0};
         _hud.mission.call = function(name:String, ... values):void
         {
            if(name == "srp_mission_pin") pinned(int(values[0]),String(values[1]),values.slice(2));
            else if(name == "srp_mission_keep") _kept = values;
            else if(name == "srp_mission_talk") _talking.push(values[0]);
            else if(name == "srp_mission_list") _listing.push(values[0]);
            else if(name == "srp_mission_friends") _friends.push(values.join("+"));
            else if(name == "srp_mission_card") _noteKeys.card = values[0];
            else if(name == "srp_mission_page") _noteKeys.page = values[0];
            else _sent.push(name == "srp_mission_line" ? values[0] : "no such call: " + name);
         };
      }

      // "<place> <x> <y>, ..." in the minimap's metres.
      private static function players(list:String) : Array
      {
         return list.split(", ").map(function(one:String, i:int, all:Array):Object
         {
            var at:Array = one.split(" ");
            return {player_id:int(at[0]),team:0,type:1,player_pos_x:Number(at[1]),player_pos_y:Number(at[2]),
               player_rotation_in_rad:0,is_local_player:false,is_carrying_item:false,is_squad_player:false};
         });
      }

      // "<name> <ally | enemy>": a row of the Tab list.
      private static function listed(one:String, i:int, all:Array) : Object
      {
         var words:Array = one.split(" ");
         return {id:i,name:words[0],team:words[1] == "ally" ? 1 : 2,squad_id:i,squad_state:0,rank:100 - i};
      }

      // In each of the twelve dictionaries, as the game words them: a mate's fall, two of them, and a waiting
      // friend's row name who they are about, with no mark left unfilled.
      private function languages() : void
      {
         var name:String = _case;
         for each(var language:String in HarnessText.LANGUAGES)
         {
            begin(name + " " + language,MISSION);
            var real:Object = dictionary(language);
            _hud.set_localization_data(real);
            _hud.list_set_players(["Ann ally","Rook ally","Marta ally"].map(listed));
            _hud.mission_mate(1,24000);
            named("enemy",["Rook",String(real.st_srp_hud_mate_down)]);
            _hud.mission_mate(2,24000);
            named("enemy",["Rook","Marta"]);
            _hud.mission_mate(1,-1);
            _hud.mission_mate(2,-1);
            _hud.mission_line("W waits 3 2 -|Hawk");
            named("row",["Hawk","Marta"]);
            for(var i:int = 0; i < 16; i++) _hud.mission_line("K " + i + " 1 0 0 0|Task " + i + "|");
            _hud.mission_line("K 16 0 1 1 3|" + String(real.st_srp_hud_call_unbound) + "|");
            _hud.show_player_list(true);
            named("tab-tasks",[String(real.st_srp_hud_task_optional),"1 / 3"]);
            named("tab-foot",["in"]);
            _hud.show_player_list(false);
         }
      }

      // The harness's words with the game's own of a language over them.
      private static function dictionary(language:String) : Object
      {
         var real:Object = {};
         for(var key:String in TEXTS) real[key] = TEXTS[key];
         for(key in HarnessText.DATA[language]) real[key] = HarnessText.DATA[language][key];
         return real;
      }

      private function named(what:String, words:Array) : void
      {
         var got:String = shown(what);
         if(got.indexOf("%") < 0 && words.every(function(word:String, i:int, all:Array):Boolean { return got.indexOf(word) >= 0; }))
         {
            trace("MISSION ok " + _case + " " + what);
         }
         else
         {
            fail(what + ": \"" + got + "\", wanted " + words.join(", "));
         }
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
            case "goal": return words("MissionGoal",0);
            case "hint": return words("MissionGoal",1);
            case "hint-colour": return words("MissionGoal",1) == "" ? "" : field("MissionGoal",1).textColor.toString(16);
            case "why": return words("MissionGoal",2);
            case "goal-ground": return part("MissionGoal").visible ? "there" : "gone";
            case "speaker": return speaker();
            case "words": return words("MissionCaption",0);
            case "clock": return words("MissionClock",0);
            case "clock-ink": return field("MissionClock",0).textColor.toString(16).toUpperCase();
            case "talk": return sheet();
            case "laid": return laid();
            case "awaited": return inScene(3).parent.visible && inScene(3).visible ? TextField(inScene(3)).text : "";
            case "bar": return barClear();
            case "ready": return readyCard();
            case "talk-ground": return talkGround();
            case "chat-place": return place(_hud.chat);
            case "chat-line": return typedLine();
            case "row": return friendRow();
            case "row-at": return part("MissionWaits").visible ? Math.round(part("MissionWaits").x) + " " + Math.round(part("MissionWaits").y) : "";
            case "enemy": return enemyLine();
            case "dart": return dart() != null ? String(Math.round(dart().rotation)) : "none";
            case "fall-over-talk": return overTalk();
            case "chat-over-line": return chatOverLine();
            case "down": return fallenWords();
            case "down-bar": return secondsBar();
            case "down-place": return fallenPlace();
            case "fallen": return fallenPlaces();
            case "dots": _watching = false; return _faintest < 0.5 ? "blink" : _faintest < 1 ? "faint " + _faintest : "steady";
            case "enemy-over": return foot(field("MissionEnemy",0)) <= Object(part("MissionCaption")).top + 16 ? "clear" : "over the caption";
            case "message": return newestMessage();
            case "typed": return _hud.stage.focus == _hud.chat.text_inpput.textField ? _hud.chat.text_inpput.text : "no focus";
            case "marked": return marked();
            case "gun": return _hud.crosshair.alpha + _hud.playerInfo.alpha + _hud.quick_slots.alpha == 0 ? "away" : "there";
            case "prompt": return _hud.contextInfo.visible && _hud.contextInfo.alpha > 0 ? _hud.contextInfo.contextText.text : "";
            case "prompt-bar": return _hud.contextInfo.currentFrame == 2 ? "there" : "gone";
            case "words-foot": return String(foot(field("MissionCaption",0)));
            case "match-clock": return _hud.progress_indicator.visible ? _hud.progress_indicator.match_time_2_tdm.text : "";
            case "sent": return _sent.join(", ");
            case "match": return (_hud.visible ? "shown" : "hidden") + (_hud.roundFade.stage != null ? "" : " layers-off");
            case "black": return String(Math.round(_hud.mission.scene.getChildAt(0).alpha * 100) / 100);
            case "bars": return inScene(0).visible && _hud.mission.scene.visible && inScene(0).parent.visible ? "there" : "gone";
            case "scene-speaker": return sceneCaption(0);
            case "scene-words": return sceneCaption(1);
            case "skip": return skipLine();
            case "skip-bar": return Shape(Sprite(inScene(2)).getChildAt(1)).width > 0 ? "there" : "gone";
            case "talking": return _talking.join(" ");
            case "listing": return _listing.join(" ");
            case "pins": return pins(_hud.minimap);
            case "tab-pins": return pins(_hud.player_list.minimap);
            case "world-pin": return _pin;
            case "world-marks": return worldMarks();
            case "circles": return circles(_hud.minimap);
            case "lens": return lens(_hud.mission);
            case "marks": return pins(_hud.minimap,"survarium.mission::MissionMapSidePin");
            case "tab-marks": return pins(_hud.player_list.minimap,"survarium.mission::MissionMapSidePin");
            case "worked-marks": return pins(_hud.minimap,"survarium.mission::MissionMapWorkedPin");
            case "friends": return _friends.join(" ");
            case "tab-goal": return _hud.mission.tab.visible ? taskName() : "";
            case "tab-tasks": return _hud.mission.tab.visible ? tasksUnder() : "";
            case "tab-foot": return tasksFoot();
            case "tab-lines": return _hud.mission.tab.visible ? tasksLines() : "";
            case "tab-time": return timeLeft();
            case "card": return card();
            case "note-keys": return _noteKeys.card + " " + _noteKeys.page;
            case "tab-notes": return _hud.mission.tab.visible ? noteList() : "";
            case "tab-have": return _hud.mission.tab.visible ? have() : "";
            case "tab-names": return names(_hud.player_list.players.team1list) + " / " + names(_hud.player_list.players.team2list);
            case "tab-places": return places();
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

      // The texts of the finder's note, "" while it does not show.
      private function card() : String
      {
         var shown:DisplayObjectContainer = part("MissionNoteCard");
         return shown.visible ? texts(Sprite(shown.getChildAt(1))) : "";
      }

      // The list of notes from the top: a row's name, ">" before the open one, "*" behind one not read; then the
      // keys that turn it and the page.
      private function noteList() : String
      {
         var list:DisplayObjectContainer = underTab("MissionNoteList");
         var rows:Array = [];
         var rest:Array = [];
         var dots:Array = [];
         for(var i:int = 0; i < list.numChildren; i++)
         {
            var child:DisplayObject = list.getChildAt(i);
            var text:TextField = child as TextField;
            if(text == null) dots.push(Math.round(child.y));
            else if(text.x == 18) rows.push({at:int((text.y + 1) / 30),text:(uint(text.defaultTextFormat.color) == 0xFFFFFF ? ">" : "") + text.text});
            else if(text.x != 0 || text.y > 200) rest.push(text.text);
         }
         var said:Array = rows.map(function(row:Object, i:int, all:Array):String
         {
            return row.text + (dots.indexOf(row.at * 30 + 15) >= 0 ? "*" : "");
         });
         if(dots.indexOf(8 * 30 + 20) >= 0) rest.push("*");
         return said.concat(rest).join("; ");
      }

      // The rows of the keys that the squad holds.
      private function have() : String
      {
         return texts(underTab("MissionNoteList").parent.getChildAt(underTab("MissionNoteList").parent.getChildIndex(underTab("MissionNoteList")) - 1) as Sprite);
      }

      private static function texts(parent:DisplayObjectContainer) : String
      {
         var said:Array = [];
         for(var i:int = 0; i < parent.numChildren; i++)
            if(parent.getChildAt(i) is TextField) said.push(TextField(parent.getChildAt(i)).text);
         return said.join(" / ");
      }

      private function underTab(name:String) : DisplayObjectContainer
      {
         var tab:DisplayObjectContainer = _hud.mission.tab;
         for(var i:int = 0; i < tab.numChildren; i++)
         {
            var column:DisplayObjectContainer = tab.getChildAt(i) as DisplayObjectContainer;
            for(var j:int = 0; column != null && j < column.numChildren; j++)
               if(getQualifiedClassName(column.getChildAt(j)) == "survarium.mission::" + name)
                  return column.getChildAt(j) as DisplayObjectContainer;
         }
         return null;
      }

      // The row under the list, "" while there is none.
      private function timeLeft() : String
      {
         for(var i:int = 0; i < _hud.mission.tab.numChildren; i++)
         {
            var row:Sprite = _hud.mission.tab.getChildAt(i) as Sprite;
            if(row != null && row.visible && row != tasksColumn()) return textOn(row,0).text + " " + textOn(row,1).text;
         }
         return "";
      }

      // The left column of Tab's page.
      private function tasksColumn() : DisplayObjectContainer
      {
         for(var i:int = 0; i < _hud.mission.tab.numChildren; i++)
         {
            var child:DisplayObject = _hud.mission.tab.getChildAt(i);
            if(getQualifiedClassName(child) == "survarium.mission::MissionTaskColumn") return child as DisplayObjectContainer;
         }
         return null;
      }

      // How much of the fallen player's bar of seconds is filled, "80%": its drawn pixels, the fill opaque over its
      // faint ground. It is the upper of the block's two bars.
      private function secondsBar() : String
      {
         var bars:Shape = part("MissionDown").getChildAt(1) as Shape;
         var area:Rectangle = bars.getBounds(bars);
         if(area.width == 0) return "none";
         var drawn:BitmapData = new BitmapData(Math.ceil(area.width),Math.ceil(area.height),true,0);
         drawn.draw(bars,new Matrix(1,0,0,1,-area.x,-area.y));
         var filled:int = 0;
         for(var x:int = 0; x < drawn.width; x++)
            if((drawn.getPixel32(x,1) >>> 24) > 200) filled++;
         return Math.round(100 * filled / drawn.width) + "%";
      }

      // The present task's name, the text over everything else in the column; "" where the column has none.
      private function taskName() : String
      {
         var column:DisplayObjectContainer = tasksColumn();
         return column.numChildren > 0 && column.getChildAt(0) is TextField ? TextField(column.getChildAt(0)).text : "";
      }

      // What stands under the name, from the top: what the task asks, "--" for the line, then each row as its
      // box ("[x]" done, "[ ]" not, "[-]" crossed), its text and, after "|", what stands at its end.
      private function tasksUnder() : String
      {
         var column:DisplayObjectContainer = tasksColumn();
         var said:Array = [];
         for(var i:int = taskName().length > 0 ? 1 : 0; i < column.numChildren; i++)
         {
            var child:DisplayObject = column.getChildAt(i);
            said.push(child is TextField ? TextField(child).text : child is Shape ? "--" : taskRow(Sprite(child)));
         }
         return said.join("; ");
      }

      private static function taskRow(row:Sprite) : String
      {
         var box:String = "[ ]";
         var words:Array = [];
         for(var i:int = 0; i < row.numChildren; i++)
         {
            var child:DisplayObject = row.getChildAt(i);
            if(child is Bitmap && getQualifiedClassName(Bitmap(child).bitmapData) == "MissionBoxDone") box = "[x]";
            if(child is Shape) box = "[-]";
            // the row's own text is the last of its texts: it comes first here
            if(child is TextField) words.unshift(TextField(child).text);
         }
         return box + " " + words.join(" | ");
      }

      // How many lines each task's row has, from the top.
      private function tasksLines() : String
      {
         var column:DisplayObjectContainer = tasksColumn();
         var said:Array = [];
         for(var i:int = 0; i < column.numChildren; i++)
         {
            var row:Sprite = column.getChildAt(i) as Sprite;
            if(row != null) said.push(rowText(row).numLines);
         }
         return said.join(" ");
      }

      // A row's own text, the last of its texts.
      private static function rowText(row:Sprite) : TextField
      {
         for(var i:int = row.numChildren - 1; i >= 0; i--)
            if(row.getChildAt(i) is TextField) return TextField(row.getChildAt(i));
         return null;
      }

      // Whether the column ends on the page's ground and clear of the corner minimap, no row stands on the next
      // and no row's text reaches what stands at its end.
      private function tasksFoot() : String
      {
         var column:DisplayObjectContainer = tasksColumn();
         // in the page's own measure, whatever the screen's size: the ground ends 282 under its middle
         var foot:Number = column.getBounds(column.parent).bottom;
         if(foot > 278) return "under the ground: " + Math.round(foot);
         if(_hud.minimap.visible && column.getBounds(_hud.stage).intersects(_hud.minimap.compass_border.getBounds(_hud.stage)))
            return "over the minimap";
         var under:Number = 0;
         for(var i:int = 0; i < column.numChildren; i++)
         {
            var row:Sprite = column.getChildAt(i) as Sprite;
            var texts:Array = [];
            for(var j:int = 0; row != null && j < row.numChildren; j++)
               if(row.getChildAt(j) is TextField) texts.push(row.getChildAt(j));
            var own:TextField = texts.length > 0 ? texts.pop() : null;
            // a text field has 2 pixels of its own over and under its letters
            if(own != null && row.y + 2 < under) return "on the row above: " + own.text;
            if(own != null) under = row.y + own.height - 2;
            for each(var end:TextField in texts)
               if(own.x + own.textWidth + 4 > end.x) return "over a row's end: " + own.text;
         }
         return "in";
      }

      // Who stands in a column of the Tab list, "-" for nobody.
      private static function names(column:*) : String
      {
         var rows:Array = [];
         for(var i:int = 0; i < column.dataProvider.length; i++) rows.push(column.dataProvider[i].name);
         return rows.length > 0 ? rows.join(", ") : "-";
      }

      // Of the Tab list itself, its right column, and the last number of the first row there.
      private function places() : String
      {
         var column:* = _hud.player_list.players.team2list;
         return [place(_hud.player_list),place(column),place(column.getRendererAt(0).ui_deaths)].join(", ");
      }

      // Where it stands on the hud's screen of 1920 by 1080.
      private function place(what:DisplayObject) : String
      {
         var at:Point = _hud.globalToLocal(what.localToGlobal(new Point()));
         return Math.round(at.x) + " " + Math.round(at.y);
      }

      private function field(name:String, index:int) : TextField
      {
         return textOn(name == "MissionEnemy" ? enemyRow() : part(name),index);
      }

      // The `index`-th text on `parent`.
      private static function textOn(parent:DisplayObjectContainer, index:int) : TextField
      {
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

      // What stands in the short scene's bars: 0 the bars, 1 the caption, 2 the line to skip.
      private function inScene(index:int) : DisplayObject
      {
         return Sprite(_hud.mission.scene.getChildAt(1)).getChildAt(index);
      }

      // The scene's caption, 0 its speaker's name and 1 his words, "" while it does not show.
      private function sceneCaption(index:int) : String
      {
         var caption:Sprite = inScene(1) as Sprite;
         if(!caption.parent.visible || !caption.visible) return "";
         var speaker:DisplayObjectContainer = caption.getChildAt(1) as DisplayObjectContainer;
         return index == 0 ? textOn(speaker,0).text : textOn(caption,0).text;
      }

      // Whether what stands in the middle of a scene's lower bar (the speaker's name, his words, who is awaited)
      // keeps clear of the key hints at its left and the line to skip at its right, inside the bar.
      private function barClear() : String
      {
         var on:DisplayObject = _hud.mission.scene;
         var wide:Number = _hud.stage.stageWidth / _hud.scaleX;
         var high:Number = _hud.stage.stageHeight / _hud.scaleX;
         var foot:Rectangle = new Rectangle(0,high - Math.round(high * 0.14),wide,Math.round(high * 0.14));
         var middle:Array = [];
         var caption:Sprite = inScene(1) as Sprite;
         if(caption.visible)
         {
            middle.push(textOn(caption.getChildAt(1) as DisplayObjectContainer,0),textOn(caption,0));
         }
         if(inScene(3).visible && TextField(inScene(3)).text.length > 0) middle.push(inScene(3));
         var sides:Array = [];
         var line:Sprite = Sprite(inScene(2)).getChildAt(0) as Sprite;
         for(var s:int = 0; line.parent.visible && s < line.numChildren; s++) sides.push(line.getChildAt(s));
         var list:Sprite = Sprite(_hud.mission.scene.getChildAt(2));
         var sheet:DisplayObjectContainer = list.numChildren > 0 ? list.getChildAt(0) as DisplayObjectContainer : null;
         for(var k:int = 0; sheet != null && sheet.visible && k < sheet.numChildren; k++)
         {
            if(sheet.getChildAt(k).getBounds(on).top >= foot.y) sides.push(sheet.getChildAt(k));
         }
         var faults:Array = [];
         for each(var one:TextField in middle)
         {
            var at:Rectangle = one.getBounds(on);
            // a field's margins and the empty ends of a wrapped field are no ink
            var ink:Rectangle = new Rectangle(at.x + (at.width - one.textWidth) / 2,at.y + 2,one.textWidth,at.height - 4);
            if(!foot.containsRect(ink)) faults.push("out of the bar: " + one.text + " " + ink);
            for each(var side:DisplayObject in sides)
            {
               if(side.getBounds(on).intersects(ink)) faults.push(one.text + " meets " + side.getBounds(on));
            }
         }
         return faults.length == 0 ? "clear" : faults.join("; ");
      }

      // The words and the key of the line to skip, from the left.
      private function skipLine() : String
      {
         var line:Sprite = Sprite(inScene(2)).getChildAt(0) as Sprite;
         var texts:Array = [];
         for(var i:int = 0; line.parent.visible && line.parent.parent.visible && i < line.numChildren; i++)
            if(line.getChildAt(i) is TextField) texts.push(TextField(line.getChildAt(i)));
         texts.sortOn("x",Array.NUMERIC);
         return texts.map(function(text:TextField, i:int, all:Array):String { return text.text; }).join(" ");
      }

      // The row of the friend who waits or comes: its texts from the left, a name in the squad's green with a "*".
      private function friendRow() : String
      {
         var row:DisplayObjectContainer = part("MissionWaits");
         var texts:Array = [];
         for(var i:int = 0; row.visible && i < row.numChildren; i++)
         {
            var text:TextField = row.getChildAt(i) as TextField;
            if(text != null) texts.push(text.text + (uint(text.defaultTextFormat.color) == 0x8FDC4A ? "*" : ""));
         }
         return texts.join(" ");
      }

      // The texts of the line about an enemy or a fall, from the left; the lower row, then " / " and the other.
      private function enemyLine() : String
      {
         var line:DisplayObjectContainer = part("MissionEnemy");
         var said:Array = [];
         for(var row:int = 0; line.visible && row < line.numChildren; row++)
         {
            var one:DisplayObjectContainer = line.getChildAt(row) as DisplayObjectContainer;
            var texts:Array = [];
            for(var i:int = 0; one.visible && i < one.numChildren; i++)
               if(one.getChildAt(i) is TextField) texts.push(TextField(one.getChildAt(i)).text);
            if(one.visible) said.push(texts.join(" "));
         }
         return said.join(" / ");
      }

      // The lower row of that line.
      private function enemyRow() : DisplayObjectContainer
      {
         return part("MissionEnemy").getChildAt(0) as DisplayObjectContainer;
      }

      // Whether the line stands above every word of the open talk.
      private function overTalk() : String
      {
         var foot:Number = textOn(enemyRow(),0).getBounds(_hud.stage).bottom;
         var talk:DisplayObjectContainer = part("MissionTalkSheet");
         for(var i:int = 0; i < talk.numChildren; i++)
         {
            var text:TextField = talk.getChildAt(i) as TextField;
            if(text != null && text.getBounds(_hud.stage).top < foot) return "over \"" + text.text + "\"";
         }
         return talk.visible ? "clear" : "no talk";
      }

      // Whether the newest message of the chat ends above the line.
      private function chatOverLine() : String
      {
         var rows:DisplayObjectContainer = _hud.chat.messageContainer;
         var message:TextField = Object(rows.getChildAt(rows.numChildren - 1)).textContainer.textField;
         var foot:Number = message.localToGlobal(new Point(0,message.textHeight)).y;
         var line:Number = textOn(enemyRow(),0).getBounds(_hud.stage).top;
         return foot <= line ? "clear" : "under the line by " + Math.round(foot - line);
      }

      // The fallen player's own words from the top: who helps, his seconds, the key to give up.
      private function fallenWords() : String
      {
         var block:DisplayObjectContainer = part("MissionDown");
         if(!block.visible) return "";
         var texts:Array = [];
         if(textOn(block,1).visible) texts.push(textOn(block,1).text);
         if(textOn(block,0).visible) texts.push(textOn(block,0).text);
         if(textOn(block,2).visible) texts.push(textOn(block,2).text + textOn(block,3).text + textOn(block,4).text);
         return texts.join(" / ");
      }

      // Where the fallen player's words stand on the screen, by their soft ground (the block's first child).
      private function fallenPlace() : String
      {
         var block:Rectangle = part("MissionDown").getChildAt(0).getBounds(_hud.stage);
         var centred:Boolean = Math.abs(block.x + block.width / 2 - _hud.stage.stageWidth / 2) <= 2;
         var low:Boolean = block.bottom < _hud.stage.stageHeight && block.y > _hud.stage.stageHeight / 2;
         return (centred ? "centred" : "off centre " + block) + (low ? ", above the screen's foot" : ", at " + block);
      }

      // The faintest a player's dot shows now under `parent`.
      private static function faintestDot(parent:DisplayObjectContainer) : Number
      {
         var faintest:Number = 1;
         for(var i:int = 0; i < parent.numChildren; i++)
         {
            var child:DisplayObject = parent.getChildAt(i);
            // its class is one of the movie's own symbols over MinimapObjectPlayer
            if("glyphAlpha" in child) faintest = Math.min(faintest,Object(child).glyphAlpha);
            else if(child is DisplayObjectContainer) faintest = Math.min(faintest,faintestDot(child as DisplayObjectContainer));
         }
         return faintest;
      }

      // The places whose Tab rows are in a fallen player's colour.
      private function fallenPlaces() : String
      {
         var marked:Array = [];
         for(var place:int = 0; place < 4; place++)
         {
            if(_hud.player_list.players.markOf(place) == 0xFF9A3C) marked.push(place);
         }
         return marked.join(" ");
      }

      private function marked() : String
      {
         var talk:* = _hud.mission.talk;
         return talk != null && talk.answers.length > 0 ? talk.answers[talk.mark].label : "";
      }

      // Who speaks in the caption, with a "~" for the sign of waves; "" while there is none.
      private function speaker() : String
      {
         var caption:DisplayObjectContainer = part("MissionCaption");
         var row:DisplayObjectContainer;
         var shown:Array = [];
         for(var i:int = 0; caption.visible && i < caption.numChildren; i++)
         {
            if(getQualifiedClassName(caption.getChildAt(i)) == "survarium.mission::MissionSpeaker")
               row = caption.getChildAt(i) as DisplayObjectContainer;
         }
         for(i = 0; row != null && i < row.numChildren; i++)
         {
            var child:DisplayObject = row.getChildAt(i);
            if(child.visible) shown.push({text:child is TextField ? TextField(child).text : "~",x:child.x});
         }
         shown.sortOn("x",Array.NUMERIC);
         return shown.map(function(one:Object, at:int, all:Array):String { return one.text; }).join(" ");
      }

      // How wide the newest message's lines may get, "lost" when the chat has put it away.
      private function newestMessage() : String
      {
         var rows:DisplayObjectContainer = _hud.chat.messageContainer;
         var row:DisplayObject = rows.getChildAt(rows.numChildren - 1);
         if(!("textContainer" in row)) return "lost";
         var text:Object = Object(row).textContainer;
         return row.alpha > 0 && text.alpha > 0 && text.textField.text.length > 0 ? String(Math.round(text.textField.width)) : "lost";
      }

      private function dart() : DisplayObject
      {
         return part("MissionEnemy").visible ? enemyRow().getChildByName("dart") : null;
      }

      // Whether the newest message ends above the line being typed.
      private function typedLine() : String
      {
         var rows:DisplayObjectContainer = _hud.chat.messageContainer;
         var message:TextField = Object(rows.getChildAt(rows.numChildren - 1)).textContainer.textField;
         var foot:Number = _hud.globalToLocal(message.localToGlobal(new Point(0,message.textHeight))).y;
         var typed:TextField = _hud.chat.text_inpput.textField;
         var head:Number = _hud.globalToLocal(typed.localToGlobal(new Point())).y;
         return foot <= head ? "clear" : "under the typed line by " + Math.round(foot - head);
      }

      // The soft shade under a talk is full from here on, inward from its sides and down from its upper edge.
      private static const SHADE_SIDE:Number = 200;
      private static const SHADE_TOP:Number = 40;

      // Which ground the talk stands on, and whether every word of it is where that ground is dark.
      private function talkGround() : String
      {
         var on:DisplayObjectContainer = part("MissionTalkSheet");
         var shade:DisplayObject = on.getChildAt(0);
         if(getQualifiedClassName(shade) != "survarium.mission::MissionShade") return "another ground";
         var dark:Rectangle = shade.getBounds(on);
         dark.left += SHADE_SIDE;
         dark.right -= SHADE_SIDE;
         dark.top += SHADE_TOP;
         for(var i:int = 0; i < on.numChildren; i++)
         {
            var text:TextField = on.getChildAt(i) as TextField;
            if(text != null && !dark.containsRect(text.getBounds(on))) return "\"" + text.text + "\" stands outside";
         }
         return "soft, under every word";
      }

      // Every text of the card that asks whether the squad is ready, as of a talk; "" while it does not show.
      private function readyCard() : String
      {
         return textsOf(part("MissionReadyCard"));
      }

      // Where a short scene's sheet stands: "aside" while its texts and rules are at the left of the picture
      // between the bars and clear over the lower one, its keys inside that bar, and its ground ends before the
      // bar and the man. Else what is not so.
      private function laid() : String
      {
         var sheet:DisplayObjectContainer = Sprite(_hud.mission.scene.getChildAt(2)).getChildAt(0) as DisplayObjectContainer;
         var wide:Number = _hud.stage.stageWidth / _hud.scaleX;
         var high:Number = _hud.stage.stageHeight / _hud.scaleX;
         var bar:Number = Math.round(high * 0.14);
         var keys:int = 0;
         var faults:Array = [];
         for(var i:int = 0; i < sheet.numChildren; i++)
         {
            var child:DisplayObject = sheet.getChildAt(i);
            if(child is Bitmap) continue;
            var at:Rectangle = child.getBounds(sheet);
            if(getQualifiedClassName(child) == "survarium.mission::MissionShade")
            {
               if(at.bottom > high - bar || at.right > 0.55 * wide) faults.push("ground to " + at.right + " " + at.bottom);
            }
            else if(at.top >= high - bar)
            {
               keys++;
               if(at.bottom > high || at.left < 0.07 * wide || at.right > 0.45 * wide) faults.push("key " + at);
            }
            else if(at.top < bar || at.bottom > high - bar - 60 || at.left < 0.07 * wide - 2 || at.right > 0.45 * wide + 4)
            {
               faults.push((child is TextField ? TextField(child).text : "rule") + " " + at);
            }
         }
         if(keys == 0) faults.push("no key in the bar");
         for(var r:int = 0; r < sheet.numChildren; r++)
         {
            var rule:Shape = sheet.getChildAt(r) as Shape;
            if(rule == null || getQualifiedClassName(rule) != "flash.display::Shape") continue;
            var across:Rectangle = rule.getBounds(sheet);
            if(across.width < 0.3 * wide) continue;
            for(i = 0; i < sheet.numChildren; i++)
               if(sheet.getChildAt(i) is TextField && sheet.getChildAt(i).getBounds(sheet).intersects(across))
                  faults.push("a rule crosses " + TextField(sheet.getChildAt(i)).text);
         }
         var caption:Sprite = inScene(1) as Sprite;
         if(caption.parent.visible && caption.visible)
         {
            var words:Rectangle = textOn(caption,0).getBounds(sheet);
            for(i = 0; i < sheet.numChildren; i++)
               if(sheet.getChildAt(i).getBounds(sheet).top >= high - bar && sheet.getChildAt(i).getBounds(sheet).intersects(words))
                  faults.push("a key meets the caption");
         }
         return faults.length == 0 ? "aside" : faults.join("; ");
      }

      // Every text of the open talk from the top down, each line from the left.
      private function sheet() : String
      {
         // in a short scene its own talk's sheet stands in the scene's layer, over the bars
         return textsOf(part("MissionTalkSheet") || Sprite(_hud.mission.scene.getChildAt(2)).getChildAt(0) as DisplayObjectContainer);
      }

      private static function textsOf(on:DisplayObjectContainer) : String
      {
         var texts:Array = [];
         for(var i:int = 0; on.visible && i < on.numChildren; i++)
         {
            var text:TextField = on.getChildAt(i) as TextField;
            if(text != null) texts.push({text:text.text,middle:text.y + text.height / 2,x:text.x,line:0});
         }
         texts.sortOn("middle",Array.NUMERIC);
         for(i = 1; i < texts.length; i++)
            texts[i].line = texts[i - 1].line + (texts[i].middle - texts[i - 1].middle > LINE_APART ? 1 : 0);
         texts.sortOn(["line","x"],Array.NUMERIC);
         return texts.map(function(one:Object, at:int, all:Array):String { return one.text; }).join(" / ");
      }

      private static function foot(text:TextField) : int
      {
         return Math.round(text.y + text.height);
      }

      private function pinned(slot:int, label:String, at:Array) : void
      {
         var told:String = at.join(" ");
         if(slot == 0) _pin = told;
         else if(at.length == 0) delete _marks[slot];
         else _marks[slot] = slot + " " + label + " " + told;
      }

      private function worldMarks() : String
      {
         var found:Array = [];
         for(var slot:int = 1; slot <= 8; slot++)
         {
            if(_marks[slot] != undefined) found.push(_marks[slot]);
         }
         return found.join(", ");
      }

      // Each pin of this kind on a map: its place in the map's metres.
      // Where the brief's small map stands, "" while there is none.
      private function lens(within:DisplayObjectContainer) : String
      {
         for(var i:int = 0; i < within.numChildren; i++)
         {
            var child:DisplayObject = within.getChildAt(i);
            if(getQualifiedClassName(child) == "survarium.mission::MissionLens" && child.visible)
            {
               var box:Rectangle = child.getBounds(_hud.mission);
               return box.left > stage.stageWidth / 2 ? "right of the rows" : "at " + box.left;
            }
            var inner:DisplayObjectContainer = child as DisplayObjectContainer;
            if(inner != null && inner.visible && lens(inner).length > 0) return lens(inner);
         }
         return "";
      }

      // "<x> <z> <radius>, ..." of the circles that the map draws.
      private static function circles(map:*) : String
      {
         var found:Array = [];
         var ground:* = map.minimap.map_ground;
         for(var i:int = 0; i < ground.numChildren; i++)
         {
            var child:* = ground.getChildAt(i);
            if(getQualifiedClassName(child) != "survarium.mission::MissionMapCircles") continue;
            for each(var circle:* in child.circles) found.push(circle.x + " " + circle.z + " " + circle.radius);
         }
         return found.join(", ");
      }

      private static function pins(map:*, kind:String = "survarium.mission::MissionMapPin") : String
      {
         var found:Array = [];
         for(var i:int = 0; i < map.minimap.numChildren; i++)
         {
            var child:* = map.minimap.getChildAt(i);
            if(getQualifiedClassName(child) == kind) found.push(child.xx + " " + child.yy);
         }
         return found.join(", ");
      }

      private function fail(what:String) : void
      {
         _failures++;
         trace("MISSION FAIL " + _case + " " + what);
      }
   }
}

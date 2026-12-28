package survarium.mission
{
   import flash.display.DisplayObject;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.geom.Point;
   import flash.text.TextField;
   import survarium.controls.Minimap;
   import survarium.data.LocalizationData;
   import survarium.modes.MarkedPlaces;

   // What a mission tells a player on the match screen (docs/notes/mission_panel.md). It knows no
   // mission: it shows what the match server's lines say (MissionLines), and it is empty in a match that
   // is none.
   public class MissionPanel extends Sprite
   {
      // So many pins beside the goal's can a mission have (mission::story::MOST_PINS).
      public static const MOST_SIDE_PINS:int = 8;
      // mission_pin.rs keeps at most 72 UTF-8 bytes per label (18 four-byte letters + NUL).
      private static const MAX_PIN_LABEL_BYTES:int = 72;
      // How long a warning of the mission's time stands, and the news of a mate's note.
      private static const WARNING_MS:int = 8000;
      private static const NOTE_NEWS_MS:int = 5000;

      // The game's calls (a harness puts its own).
      public var call:Function = ExternalInterface.call;

      private var _goal:MissionGoal;
      private var _caption:MissionCaption;
      private var _keep:MissionKeepClear;
      private var _enemy:MissionEnemy;
      private var _clock:MissionClock;
      private var _scene:MissionScene;
      private var _time:MissionTime = new MissionTime();
      // The open talk, null while there is none.
      private var _talk:MissionTalk = null;
      // Whether the game was told that the talk's list takes choices.
      private var _listTold:Boolean = false;
      private var _sheet:MissionTalkSheet;
      // The talk that was open when a short scene took the screen: it is none of the scene's.
      private var _talkBefore:MissionTalk = null;
      private var _ready:MissionReadyCard;
      // How high the card stood when the hud was last told of the room under it.
      private var _readyHigh:Number = 0;
      // The friend who waits, or comes, by a player's word, as the last W line told him: null: none.
      private var _waits:MissionWaits;
      private var _friend:MissionFriend = null;
      // The mission's named friends and named neutrals, a bit for each place (an F line), and what the game was told of
      // them last: with nothing told, it has none.
      private var _named:uint = 0;
      private var _neutral:uint = 0;
      private var _behind:uint = 0;
      private var _near:uint = 0;
      private var _friendsTold:String = "0 0 0 0";
      private var _tabHeld:Boolean = false;
      private var _altHeld:Boolean = false;
      private var _mapOnTop:Boolean = false;
      // The call key's hold (mission_call): since when (the hud's clock), NaN while none runs, and for how long.
      private var _callSince:Number = NaN;
      private var _callMs:int = 0;
      // The squad's fallen, as the game tells them (not the server's lines): the player himself, his mates, and
      // the help he could give or gives.
      private var _down:MissionDown;
      private var _fallen:MissionFallen = new MissionFallen();
      // The finder's note, and what the game was told of what of the notes has its keys.
      private var _card:MissionNoteCard;
      private var _cardTold:Boolean = false;
      private var _pageTold:Boolean = false;
      private var _minimap:Minimap;
      private var _list:SrvPlayerList;
      // Where each player is on the minimap's plane, by place.
      private var _places:Object = {};
      private var _screenHeight:Number = 0;
      // How far the chat stands higher than over an open talk: the room of a fall's line there.
      private var _lift:Number = 0;
      private var _helpPlace:int = -1;
      private var _helpKit:int = 0;
      private var _helpDone:Number = 0;
      private var _screenWidth:Number = 0;
      private var _overChat:Boolean = false;
      private var _chatLines:DisplayObject = null;
      // The pins beside the goal's (MissionSidePin), and what the game was told of each of the world's pins
      // last: slot 0 the goal's, then theirs.
      private var _sidePins:Array = [];
      private var _toldPins:Array = [];
      // The circles to search in (MissionCircle), on the maps only.
      private var _circles:Array = [];
      // The goal's pin as told last, and while the squad waits for this player the pin on where it does.
      private var _goalPin:MissionPin = MissionPin.NONE;
      private var _awaited:MissionPin = null;
      private var _prompt:MissionPrompt = MissionPrompt.NONE;
      // The prompt's text as the hud has it, and what tells the hud of another.
      private var _prompted:String = "";
      private var _prompting:Function;
      private var _tab:MissionTab;
      // The maps the goal's pin stands on.
      private var _maps:Array;
      // Tells the hud how high a talk stands on the screen (0 while there is none) and where its words begin.
      private var _talking:Function;
      // Whether a line of this match has told nothing.
      private var _missed:Boolean = false;
      // The goal told last, so that a line sent again does not show it anew.
      private var _task:int = 0;
      private var _line:String = "";

      public function MissionPanel(letters:TextField, clock:TextField, minimap:Minimap, list:SrvPlayerList,
         talking:Function, prompting:Function)
      {
         mouseEnabled = mouseChildren = false;
         var look:MissionLetters = new MissionLetters(letters);
         _goal = new MissionGoal(look);
         _caption = new MissionCaption(look);
         _enemy = new MissionEnemy(look);
         _clock = new MissionClock(clock);
         _scene = new MissionScene(look,this.tellSkip);
         _sheet = new MissionTalkSheet(look,minimap.nameOf,minimap.lensOf);
         _ready = new MissionReadyCard(look,minimap.nameOf);
         _waits = new MissionWaits(look);
         _down = new MissionDown(look);
         _card = new MissionNoteCard(look);
         _minimap = minimap;
         _list = list;
         _tab = new MissionTab(look,list);
         _maps = [minimap,list.minimap];
         list.minimap.nameMissionPins(look);
         minimap.nameCornerCircles(look);
         _talking = talking;
         _prompting = prompting;
         addChild(_waits);
         addChild(_card);
         addChild(_goal);
         addChild(_caption);
         addChild(_clock);
         addChild(_down);
         addChild(_ready);
         addChild(_sheet);
         // over the talk's ground, under nothing: a mate's fall is told over a talk too
         addChild(_enemy);
         _keep = new MissionKeepClear(this,[_goal,_clock,_caption,_enemy,_sheet,_card,_waits,_down,_ready],this.tellKeep);
      }

      // The hud's own words that stand in a mission: the use prompt's.
      // The chat's lines: the captions, and what stands over them, keep over these while any shows.
      public function set chatLines(value:DisplayObject) : void
      {
         _chatLines = value;
      }

      public function keepClear(words:DisplayObject) : void
      {
         _keep.also(words);
      }

      private function tellKeep(values:Array) : void
      {
         call.apply(null,values);
      }

      // Whether the player's hands are busy: a talk, he lies, or he helps somebody up. The crosshair, the ammunition
      // and the quick slots are away meanwhile.
      public function get handsBusy() : Boolean
      {
         return _talk != null || _down.lies || _helpDone > 0;
      }

      // Whether the open talk is one that the short scene holds: a list of questions, or a question to all.
      private function get talksInScene() : Boolean
      {
         return _scene.on && _talk != null && _talk != _talkBefore;
      }

      // The talk's sheet stands in the scene's layer, laid out for the bars, while the talk is the scene's, and
      // else in this one.
      private function placeSheet() : void
      {
         var inScene:Boolean = this.talksInScene;
         _scene.talkOpen = inScene;
         _sheet.sceneBar = inScene ? _scene.barHigh : NaN;
         if(inScene && _sheet.parent == this)
         {
            _scene.takeTalk(_sheet);
            showTalk();
         }
         else if(!inScene && _sheet.parent != this)
         {
            addChildAt(_sheet,getChildIndex(_enemy));
            showTalk();
         }
      }

      // Whether the player himself lies.
      public function get lies() : Boolean
      {
         return _down.lies;
      }

      // The player himself lies with `ms` left; -2: he lies and no clock runs; -1: he does not.
      public function down(ms:int, whole:int) : void
      {
         var lay:Boolean = _down.lies;
         _down.tell(ms,whole,MissionNow.ms());
         if(lay != _down.lies)
         {
            if(_down.lies)
            {
               endTalk();
               closeNote();
               stopCall();
            }
            showFriend();
            showTalk();
         }
         follow();
      }

      // Whom he could help, -1 nobody; `kit`: 0 neither of the two has a medkit, 1 the fallen player's would be taken,
      // 2 his own.
      public function help(place:int, kit:int) : void
      {
         _helpPlace = place;
         _helpKit = kit;
         follow();
      }

      // He helps the player at `place`, or that one helps him: `part` of the help is done; -1 and 0 when it breaks off or
      // ends. A fallen player reads who helps him, and no more of it.
      public function helping(place:int, part:Number) : void
      {
         var busy:Boolean = _helpDone > 0;
         _helpDone = place < 0 ? 0 : Math.max(0,Math.min(1,part));
         _down.helpedBy = _helpDone > 0 ? _minimap.nameOf(place) : "";
         if(busy != _helpDone > 0)
         {
            showTalk();
         }
         follow();
      }

      public function givingUp(part:Number) : void
      {
         _down.givingUp = part;
         follow();
      }

      // A mate at `place` lies with `ms` left, below 0 he is up, dead or gone.
      public function mate(place:int, ms:int) : void
      {
         if(_fallen.tell(place,ms))
         {
            var at:Point = _places[place] as Point;
            _enemy.mateDown(place,_minimap.nameOf(place),at != null ? new Point(at.x,at.y) : null,MissionNow.ms());
            follow();
         }
         else if(ms < 0)
         {
            _enemy.mateUp(place);
            follow();
         }
         markFallen();
      }

      // Where the players are, as the game tells the maps.
      public function players(list:Array) : void
      {
         _places = {};
         for each(var player:Object in list)
         {
            _places[player.player_id] = new Point(player.player_pos_x,player.player_pos_y);
         }
      }

      private function markFallen() : void
      {
         var marked:MarkedPlaces = _fallen.marked;
         _list.players.marked = marked;
         for each(var map:Object in _maps)
         {
            map.marked = marked;
         }
      }

      // Its page of the Tab list, which the hud has under the list.
      public function get tab() : MissionTab
      {
         return _tab;
      }

      // Its layer of a short scene, which the hud has over everything.
      public function get scene() : MissionScene
      {
         return _scene;
      }

      // The game holds the players for a short scene, or for the squad's restart: `black`, 0 to 1.
      public function showScene(on:Boolean, black:Number) : void
      {
         var wasOn:Boolean = _scene.on;
         if(on && !_scene.on)
         {
            // nothing begun before goes on in it
            _prompt.letGo();
            stopCall();
            _caption.clear();
            _talkBefore = _talk;
         }
         _scene.show(on,black);
         if(_scene.on != wasOn)
         {
            tellWorldPins(this.activeGoalPin);
         }
         placeSheet();
         follow();
      }

      public function skippable(wanted:int, of:int, mine:Boolean) : void
      {
         _scene.skippable(wanted,of,mine);
         follow();
      }

      public function notSkippable() : void
      {
         _scene.notSkippable();
         follow();
      }

      public function wakeSkip() : void
      {
         if(_scene.on && !this.talksInScene)
         {
            _scene.wakeSkip(MissionNow.ms());
            follow();
         }
      }

      private function tellSkip() : void
      {
         tell("X");
      }

      // A line of the match server; whether the panel was told something. The first of a match that tells
      // nothing goes to the log.
      public function hear(line:String) : Boolean
      {
         _keep.start();
         var told:Boolean = MissionLines.tell(line,this);
         if(!told && !_missed)
         {
            _missed = true;
            trace("mission panel: a line it does not take: " + line);
         }
         return told;
      }

      // A line to the match server.
      private function tell(line:String) : void
      {
         call("srp_mission_line",line);
      }

      // The server speaks first; it writes in the language it is told, and then tells everything the
      // player should see. A talk from before (the game has come back) is over until it is told anew.
      public function begin() : void
      {
         // The server tells every row anew, and after a restart some are of a run that has ended.
         _tab.clear();
         endTalk();
         notAwaited();
         _scene.notSkippable();
         noneAsked();
         _ready.take();
         // The game's side may still hold the talk, and the friends, of a hud before this one.
         _named = 0;
         _neutral = 0;
         _behind = 0;
         _near = 0;
         _friendsTold = "";
         // and the keys of its notes
         closeNote();
         _cardTold = _pageTold = false;
         call("srp_mission_card",0);
         call("srp_mission_page",0);
         tellNoteKeys();
         noFriend();
         tellTalking(false);
         _listTold = false;
         call("srp_mission_list",0);
         // Nor what an enemy is at, nor its pins beside the goal's: the server tells again those that stand.
         _enemy.standsNoMore("breaking");
         _enemy.standsNoMore("calling");
         _sidePins = [];
         setCircles([]);
         forgetToldPins();
         showPin();
         tell("L " + LocalizationData.getName("st_srp_hud_language"));
      }

      public function get talk() : MissionTalk
      {
         return _talk;
      }

      public function beginTalk(number:int, emblem:String, name:String) : void
      {
         // a talk's line that was on its way when the player fell
         if(_down.lies)
         {
            return;
         }
         notAwaited();
         closeNote();
         _talk = new MissionTalk(number,emblem,name,this.tellPick,this.showTalk,_minimap.nameOf);
         _caption.clear();
         _enemy.clearEnemy();
         placeSheet();
         _enemy.talking = true;
         follow();
         showTalk();
         tellTalking(true);
      }

      public function endTalk() : void
      {
         if(_talk != null)
         {
            _talk = null;
            placeSheet();
            _enemy.talking = false;
            showTalk();
            tellTalking(false);
         }
      }

      // To the game, which gives a talk its keys (the wheel, 1 to 6, the use key) while one is open.
      private function tellTalking(open:Boolean) : void
      {
         call("srp_mission_talk",open ? 1 : 0);
      }

      private function tellPick(talk:int, row:int) : void
      {
         tell("P " + talk + " " + row);
      }

      // The player's keys in a talk: the wheel and the arrows, 1 to 6, Enter.
      public function turnMark(steps:int) : void
      {
         if(_talk != null)
         {
            _talk.turn(steps);
         }
      }

      public function pickAnswer(number:int) : void
      {
         if(_talk != null)
         {
            _talk.pick(number);
         }
      }

      public function confirmAnswer() : void
      {
         if(_talk != null)
         {
            _talk.confirm();
         }
      }

      // A row of the card that asks whether the squad is ready.
      public function readyRow(number:int, count:int, row:MissionBriefRow) : void
      {
         _ready.row(number,count,row);
      }

      // Who is ready (MissionVoter) of so many; `left`: the ms of the count, NaN while none runs.
      public function readiness(ready:Array, of:int, title:String, left:Number) : void
      {
         if(isNaN(left))
         {
            _ready.waiting(ready,of,title);
         }
         else
         {
            _ready.counting(ready,of,title,MissionNow.ms() + left);
         }
         follow();
      }

      public function noReadiness() : void
      {
         _ready.take();
         follow();
      }

      // The use key pressed: in a talk it takes the marked answer, over the finder's note it closes that and
      // does nothing else, else it begins the prompt's hold.
      public function pressUse() : void
      {
         // The players are held: the key picks in the scene's own talk, and else skips the scene and nothing else.
         if(this.talksInScene)
         {
            _talk.take();
         }
         else if(_scene.on)
         {
            _scene.press(MissionNow.ms());
            follow();
         }
         else if(_talk != null)
         {
            _talk.take();
         }
         else if(_cardTold)
         {
            closeNote();
         }
         // the card has the key while nothing stands beside the crosshair
         else if(_ready.takesPress && this.prompt == MissionPrompt.NONE)
         {
            tell("J " + (_ready.pressed ? 1 : 0));
         }
         // the key holds the server's prompt only while that one shows, not the offer of a fallen mate
         else if(this.prompt == _prompt)
         {
            _prompt.hold(MissionNow.ms());
            follow();
         }
      }

      // A note, new or changed.
      public function note(told:MissionNote) : void
      {
         _tab.notes.tell(told);
         if(_card.note != null && _card.note.number == told.number)
         {
            _card.show(told);
         }
         notesChanged();
      }

      // A restart has taken the note back.
      public function noNote(number:int) : void
      {
         _tab.notes.take(number);
         if(_card.note != null && _card.note.number == number)
         {
            _card.show(null);
         }
         notesChanged();
      }

      // The note was just found: it opens for the one who did, and his mates read that there is one.
      public function noteFound(number:int, own:Boolean) : void
      {
         var note:MissionNote = _tab.notes.note(number);
         if(note == null)
         {
            return;
         }
         // while Tab is held it joins the list and nothing turns
         if(!_tab.visible)
         {
            _tab.notes.found(number);
         }
         if(!own)
         {
            _goal.setNotice(LocalizationData.getName("st_srp_hud_note_found"),
               LocalizationData.getName("st_srp_hud_note_hold_tab"),NOTE_NEWS_MS,MissionNow.ms());
         }
         else if(_talk == null && !_down.lies)
         {
            _card.show(note);
         }
         tellNoteKeys();
         follow();
      }

      // A hit on the player, or a shot of his own: nobody reads on.
      public function closeNote() : void
      {
         if(_card.note != null)
         {
            _card.show(null);
            tellNoteKeys();
         }
      }

      // The player's keys while Tab shows notes: the wheel, 1 to 6.
      public function turnNotes(steps:int) : void
      {
         if(_pageTold)
         {
            _tab.notes.turn(steps);
            notesChanged();
         }
      }

      public function pickNote(number:int) : void
      {
         if(_pageTold)
         {
            _tab.notes.pick(number);
            notesChanged();
         }
      }

      // The keys that the squad holds, by name.
      public function keys(names:Array) : void
      {
         _tab.keys = names;
      }

      private function notesChanged() : void
      {
         _tab.draw();
         tellNoteKeys();
         follow();
      }

      // To the game, which gives the finder's note the use key (it closes it) and Tab's notes the wheel and 1
      // to 6. The note is away while Tab covers its place.
      private function tellNoteKeys() : void
      {
         var card:Boolean = _card.note != null && !_tab.visible;
         var page:Boolean = _tab.visible && _tab.notes.count > 0;
         _card.visible = card;
         if(card != _cardTold)
         {
            _cardTold = card;
            call("srp_mission_card",card ? 1 : 0);
         }
         if(page != _pageTold)
         {
            _pageTold = page;
            call("srp_mission_page",page ? 1 : 0);
         }
      }

      public function releaseUse() : void
      {
         _scene.release();
         _prompt.letGo();
         follow();
      }

      // What stands beside the crosshair: helping somebody up, or the help he could give, before what the server
      // says. A fallen player has nothing there: how far the help is, only the helper sees.
      public function get prompt() : MissionPrompt
      {
         if(_down.lies)
         {
            return MissionPrompt.NONE;
         }
         if(_helpDone > 0)
         {
            return MissionPrompt.progress(_helpDone * 100);
         }
         // without a medkit the mate cannot be helped: what the server offers there stands first
         if(_helpPlace >= 0 && (_helpKit != 0 || _prompt == MissionPrompt.NONE))
         {
            var kind:String = _helpKit == 0 ? "nokit" : _helpKit == 2 ? "help_own" : "help";
            return new MissionPrompt(kind,_minimap.nameOf(_helpPlace),0);
         }
         return _prompt;
      }

      // The friend `name` at `place` waits, or `comes`, by the word of the player at place `by` (-1: the player
      // himself); `canCall`: this player can call him.
      public function friend(comes:Boolean, name:String, by:int, place:int, canCall:Boolean) : void
      {
         if(_friend == null || _friend.place != place || !canCall)
         {
            stopCall();
         }
         _friend = new MissionFriend(comes,name,by,place,canCall);
         showFriend();
         tellFriends();
      }

      // The mission's named friends and named neutrals stand at these places, a bit each.
      public function namedPeople(friends:uint, neutrals:uint, behind:uint, near:uint) : void
      {
         _named = friends;
         _neutral = neutrals;
         _behind = behind;
         _near = near;
         tellFriends();
      }

      public function noFriend() : void
      {
         stopCall();
         _friend = null;
         _waits.clear();
         tellFriends();
      }

      // To the game, which has the named friends' tags drawn in the world, and two bars over the one who waits.
      private function tellFriends() : void
      {
         var values:Array = [_named,_neutral,_behind,_near];
         if(_friend != null && !_friend.comes)
         {
            values.push(_friend.place);
         }
         if(values.join(" ") != _friendsTold)
         {
            _friendsTold = values.join(" ");
            call.apply(null,["srp_mission_friends"].concat(values));
         }
      }

      // The texts were handed again (the game does after a key is bound anew): the friend's row and Tab's tasks
      // are laid with them.
      public function textsChanged() : void
      {
         showFriend();
         _tab.draw();
         _scene.textsChanged();
         _ready.lay();
         if(_card.note != null)
         {
            _card.draw();
         }
      }

      // The call key, pressed with the player's hold time (ms) or let go (0): held so long, it calls a friend
      // who can be called.
      public function holdCall(ms:int) : void
      {
         if(ms > 0 && _friend != null && _friend.canCall && !_down.lies)
         {
            _callSince = MissionNow.ms();
            _callMs = ms;
         }
         else
         {
            stopCall();
         }
         follow();
      }

      private function stopCall() : void
      {
         _callSince = NaN;
         _waits.held = 0;
      }

      // The row, with the call's line while the player can call him, stands, and Tab does not cover the screen.
      private function showFriend() : void
      {
         if(_friend == null)
         {
            return;
         }
         _waits.tell(_friend.comes,_friend.name,_friend.by < 0 ? null : _minimap.nameOf(_friend.by),
            _friend.canCall && !_down.lies && !_tabHeld);
         if(!isNaN(_callSince))
         {
            _waits.held = (MissionNow.ms() - _callSince) / _callMs;
         }
      }

      // Tab's list, over which the row has no room for the call's line, and under a mission's page of which
      // the goal's line would say the goal twice.
      public function set tabHeld(value:Boolean) : void
      {
         _tabHeld = value;
         _keep.covered = value;
         _tab.cornerMap = _minimap.visible && !_mapOnTop;
         _tab.held = value;
         _goal.covered = _tab.visible;
         showFriend();
         tellNoteKeys();
         tellWorldPins(this.activeGoalPin);
         follow();
      }

      // While Alt is held (patch 82), map-only side pins and search circles also stand in the world.
      public function set altHeld(value:Boolean) : void
      {
         if(value != _altHeld)
         {
            _altHeld = value;
            tellWorldPins(this.activeGoalPin);
         }
      }

      // Whether the minimap stands at the top, over the friend's row.
      public function set mapOnTop(value:Boolean) : void
      {
         _mapOnTop = value;
         _waits.underMap = value;
      }

      // Told again, it goes on as it stands.
      public function setPrompt(prompt:MissionPrompt) : void
      {
         if(!prompt.equals(_prompt))
         {
            _prompt = prompt;
            follow();
         }
      }

      // In the next frame, once, however much of the talk changes until then.
      private function showTalk() : void
      {
         // the keys are told at once: the next press may come before the next frame
         tellList();
         addEventListener(Event.ENTER_FRAME,this.drawTalk);
      }

      private function tellList() : void
      {
         var takes:Boolean = _talk != null && _talk.takesChoices;
         if(takes != _listTold)
         {
            _listTold = takes;
            call("srp_mission_list",takes ? 1 : 0);
         }
      }

      private function drawTalk(event:Event) : void
      {
         removeEventListener(Event.ENTER_FRAME,this.drawTalk);
         _sheet.show(_talk);
         _scene.keysRight = this.talksInScene ? _sheet.keysRight : 0;
         var asking:Boolean = this.talksInScene;
         _scene.asks(asking ? _talk.name : "",asking ? _talk.words.text : "",MissionNow.ms());
         if(_talk == null && _ready.high > 0)
         {
            _talking(_ready.high,_ready.wordsLeft,false);
         }
         else
         {
            _talking(_sheet.high + (_talk != null ? _lift : 0),_sheet.wordsLeft,true);
         }
         // a vote's bar runs down
         follow();
      }

      // This player asked this question inside a short scene: his caption, until the answer.
      public function asked(asker:MissionVoter, question:String) : void
      {
         _scene.picked(_minimap.nameOf(asker.place),question,MissionNow.ms());
         follow();
      }

      // This player has no more to ask, and `others` have not said so yet.
      public function doneWaitsFor(others:Array) : void
      {
         var names:Array = others.map(function(other:MissionVoter, index:int, all:Array) : String
         {
            return _minimap.nameOf(other.place);
         }).filter(function(name:String, index:int, all:Array) : Boolean
         {
            return name.length > 0;
         });
         _scene.awaited = names.length == 0 ? "" : MissionLetters.filled(
            LocalizationData.getName("st_srp_hud_talk_awaited"),names.join(", "));
         follow();
      }

      public function noneAsked() : void
      {
         _scene.noneAsked();
         follow();
      }

      // The squad votes no more, or waits for this player no more.
      public function noVote() : void
      {
         notAwaited();
         if(_talk != null)
         {
            _talk.voteEnds();
         }
      }

      // The squad waits for this player: said in the goal's place, the pin on where it waits, until a V line
      // says otherwise.
      public function awaited(pin:MissionPin) : void
      {
         _awaited = pin;
         _goal.awaited = LocalizationData.getName("st_srp_hud_vote_awaited");
         showPin();
         follow();
      }

      public function notAwaited() : void
      {
         if(_awaited != null)
         {
            _awaited = null;
            _goal.awaited = "";
            showPin();
            follow();
         }
      }

      public function setSidePins(marks:Array) : void
      {
         _sidePins = marks;
         showPin();
      }

      public function setCircles(circles:Array) : void
      {
         _circles = circles;
         for each(var map:Object in _maps)
         {
            map.setMissionCircles(circles);
         }
         tellWorldPins(this.activeGoalPin);
      }

      private function get activeGoalPin() : MissionPin
      {
         return _awaited != null ? _awaited : _goalPin;
      }

      private function get showsAltPins() : Boolean
      {
         return _altHeld && !_tabHeld && !_scene.on;
      }

      private function showPin() : void
      {
         placePins(this.activeGoalPin);
      }

      // `search`: the key of the words under the line that say how its thing is looked for, "" for none.
      public function setGoal(task:int, line:String, pin:MissionPin, search:String = "") : void
      {
         _goalPin = pin;
         _goal.search = search.length > 0 ? LocalizationData.getName(search) : "";
         showPin();
         if(task == _task && line == _line)
         {
            follow();
            return;
         }
         _task = task;
         _line = line;
         _tab.goal(task,line);
         _goal.setGoal(line,MissionNow.ms());
         follow();
      }

      // A task's row of Tab's page, new or changed.
      public function task(told:MissionTask) : void
      {
         _tab.task(told);
      }

      public function runClock(seconds:int) : void
      {
         _clock.run(seconds * 1000,MissionNow.ms());
         _goal.clockStands(false,"");
         follow();
      }

      // The goal's clock stands with `seconds` left, and `why` is read under it ("": nothing is).
      public function holdClock(seconds:int, why:String) : void
      {
         _clock.hold(seconds * 1000);
         _goal.clockStands(true,why);
         follow();
      }

      public function stopClock() : void
      {
         _clock.stop();
         _goal.clockStands(false,"");
      }

      public function tellTime(seconds:int, runs:Boolean) : void
      {
         _time.tell(seconds * 1000,runs,MissionNow.ms());
         follow();
      }

      // The small line about a thing with lives, "" for none.
      public function thing(line:String, workedAt:Boolean) : void
      {
         _goal.setThing(line,workedAt);
         follow();
      }

      public function hint(text:String, seconds:int) : void
      {
         _goal.setHint(text,seconds * 1000,MissionNow.ms());
         follow();
      }

      // No caption shows while a talk is open. A short scene has its own place for them; one told just before the
      // scene's bars came stands in it too.
      public function say(name:String, way:String, words:String, seconds:int) : void
      {
         _scene.say(name,way,words,seconds * 1000,MissionNow.ms());
         if(_talk == null && !_scene.on)
         {
            _caption.say(name,way,words,seconds * 1000,MissionNow.ms());
         }
         follow();
      }

      // Not while a talk is open, as a caption.
      public function enemy(kind:String, name:String, x:Number, z:Number) : void
      {
         if(_talk != null)
         {
            return;
         }
         _enemy.tell(kind,name,x,z,MissionNow.ms());
         follow();
      }

      // What an enemy is at until told otherwise; in a talk it waits.
      public function standing(kind:String, name:String, words:String, x:Number, z:Number, height:int) : void
      {
         _enemy.stand(kind,name,words,x,z,height);
         follow();
      }

      public function standsNoMore(kind:String) : void
      {
         _enemy.standsNoMore(kind);
         follow();
      }

      // The player's place on the minimap's plane and heading, as the game tells the maps.
      public function face(x:Number, y:Number, heading:Number) : void
      {
         _enemy.face(x,y,heading);
      }

      public function set chatOpen(value:Boolean) : void
      {
         _overChat = value;
         follow();
      }

      public function place(screenWidth:Number, screenHeight:Number) : void
      {
         _screenHeight = screenHeight;
         _screenWidth = screenWidth;
         _goal.place(screenWidth);
         _caption.place(screenWidth,screenHeight);
         _enemy.place(screenWidth);
         _clock.place(screenWidth);
         _scene.place(screenWidth,screenHeight);
         _sheet.place(screenWidth,screenHeight);
         placeSheet();
         _ready.place(screenWidth,screenHeight);
         _tab.place(screenWidth,screenHeight);
         if(_talk != null || _ready.high > 0)
         {
            showTalk();
         }
      }

      // A new match.
      public function reset() : void
      {
         _missed = false;
         _keep.stop();
         _tab.clear();
         _task = -1;
         _line = "";
         _goal.clear();
         _caption.clear();
         _enemy.clear();
         _named = 0;
         _neutral = 0;
         _behind = 0;
         _near = 0;
         noFriend();
         closeNote();
         tellNoteKeys();
         _clock.stop();
         _scene.clear();
         _ready.take();
         _time = new MissionTime();
         _prompt = MissionPrompt.NONE;
         _down.tell(-1,0,0);
         _fallen.clear();
         _helpPlace = -1;
         _helpDone = 0;
         _places = {};
         markFallen();
         endTalk();
         notAwaited();
         showTalk();
         _goalPin = MissionPin.NONE;
         _sidePins = [];
         _altHeld = false;
         setCircles([]);
         showPin();
         follow();
      }

      // On the hud's maps, and in the world, where the game draws them.
      private function placePins(goal:MissionPin) : void
      {
         tellWorldPins(goal);
         for each(var map:Object in _maps)
         {
            map.setMissionPins(goal,_sidePins);
         }
      }

      // In the world stands the goal's pin, and beside it those an author asked for; while Alt is held
      // (without Tab or a scene), the map-only side pins and search circles stand there too.
      private function tellWorldPins(goal:MissionPin) : void
      {
         var showAll:Boolean = this.showsAltPins;
         var marks:Array = [new MissionSidePin(goal,"",true)].concat(_sidePins);
         if(showAll)
         {
            for each(var circle:MissionCircle in _circles)
            {
               marks.push(new MissionSidePin(circle.pin,circle.label,true));
            }
         }
         for(var slot:int = 0; slot <= MOST_SIDE_PINS; slot++)
         {
            var mark:MissionSidePin = slot < marks.length ? marks[slot] : MissionSidePin.NONE;
            tellWorld(slot,mark.inWorld || showAll ? mark : MissionSidePin.NONE);
         }
      }

      // What the game holds in its slots is not known: each is told anew.
      private function forgetToldPins() : void
      {
         for(var slot:int = 0; slot <= MOST_SIDE_PINS; slot++)
         {
            _toldPins[slot] = "?";
         }
      }

      // Only a change: a slot that was never told anything has no pin.
      private function tellWorld(slot:int, mark:MissionSidePin) : void
      {
         var values:Array = mark.pin.inWorld;
         var label:String = values.length == 0 ? "" : fitLabel(mark.label);
         var said:String = values.length == 0 ? "" : [label,values.join(" ")].join("|");
         if(said != (_toldPins[slot] || ""))
         {
            _toldPins[slot] = said;
            call.apply(null,["srp_mission_pin",slot,label].concat(values));
         }
      }

      // Truncate on code-point boundaries so the label never exceeds MAX_PIN_LABEL_BYTES UTF-8 bytes.
      private static function fitLabel(label:String) : String
      {
         var bytes:int = 0;
         var i:int = 0;
         while(i < label.length)
         {
            var code:int = label.charCodeAt(i);
            var step:int = 1;
            var need:int = 1;
            if(code >= 0xD800 && code <= 0xDBFF && i + 1 < label.length)
            {
               step = 2;
               need = 4;
            }
            else if(code >= 0x800)
            {
               need = 3;
            }
            else if(code >= 0x80)
            {
               need = 2;
            }
            if(bytes + need > MAX_PIN_LABEL_BYTES)
            {
               return label.substring(0,i);
            }
            bytes += need;
            i += step;
         }
         return label;
      }

      // Each frame while something of the panel runs out; none otherwise.
      private function follow(event:Event = null) : void
      {
         var now:int = MissionNow.ms();
         var warning:String = _time.warning(now);
         if(warning.length > 0)
         {
            _goal.setHint(LocalizationData.getName(warning),WARNING_MS,now);
         }
         _tab.timeLeft = _time.left(now);
         var prompted:String = this.prompt.text(now);
         if(prompted != _prompted)
         {
            _prompted = prompted;
            _prompting();
         }
         var running:Boolean = _goal.draw(now) || _time.runs(now) || _prompt.held;
         _caption.overChat = _overChat || _chatLines != null && MissionKeepClear.shownWords(_chatLines) != null;
         var fallen:Boolean = _down.draw(now,_screenWidth,_caption.ownFoot);
         _ready.covered = _talk != null || _down.lies || _tabHeld || _scene.on;
         running = _ready.tick(now) || running;
         if(_ready.high != _readyHigh)
         {
            _readyHigh = _ready.high;
            showTalk();
         }
         _caption.floor = fallen ? _down.top : _ready.high > 0 ? _ready.top : NaN;
         running = _caption.draw(now) || fallen || running;
         // over an open talk a fall's line stands, and the chat over the line
         var overTalk:Boolean = _talk != null && _sheet.high > 0;
         running = _enemy.draw(now,overTalk ? _screenHeight - _sheet.high : _caption.top) || running;
         var lift:Number = overTalk ? _enemy.tall : 0;
         if(lift != _lift)
         {
            _lift = lift;
            showTalk();
         }
         running = _clock.draw(now) || running;
         running = _sheet.tick(now) || running;
         running = _scene.draw(now) || running;
         running = _tab.look(now) || running;
         if(!isNaN(_callSince))
         {
            var part:Number = (now - _callSince) / _callMs;
            if(part >= 1)
            {
               tell("C " + _friend.place);
               stopCall();
            }
            else
            {
               _waits.held = part;
               running = true;
            }
         }
         if(running)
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

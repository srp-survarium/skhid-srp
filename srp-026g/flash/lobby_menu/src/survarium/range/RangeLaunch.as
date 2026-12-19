package survarium.range
{
   import flash.events.TimerEvent;
   import flash.external.ExternalInterface;
   import flash.utils.Timer;
   import flash.utils.getTimer;
   import survarium.controls.Message;
   import survarium.controls.PlayerInfo;
   import survarium.data.LocalizationData;
   import survarium.rooms.RoomsWindow;

   // "Go to shooting range" (docs/notes/shooting-range-menu.md): the one place a range is asked for.
   // `start(text)` takes any `SR1` text (the short form of an owned weapon, the long form of a
   // sandbox build) and sends it as the game's player search (`find_players`, as a room's create
   // in one request); then it polls the lobby once a second (`request_players_range` at
   // RANGE_START, 210 polls at most) and reads its `91` rows (`take`, from PlayerRanking.fillPlayers):
   // `R1;prepare` calls `video_tutorial_link_clicked` once (the game starts the updater with the
   // link the lobby sent just before), `R1;starting` waits for the game to leave the lobby,
   // `R1;no;<code>` shows the code's text, `R1;none` stops. A modal "Preparing the shooting range"
   // with a Cancel (a message box: Esc is its Cancel) is up while it runs; Cancel only stops the
   // polling. One launch at a time.
   //
   // After `R1;starting` the range's own results screen, if the game ever opens one, is closed at
   // once (`takeResults`): the range makes no result, so a server-made end would leave the
   // screen's spinner up for good.
   public class RangeLaunch
   {
      // The lobby's reserved start of the range's answers (lobby.md 2.16).
      public static const RANGE_START:int = 2085000000;

      // The most polls of one launch, one a second: past the lobby's own wait for the local host
      // (200 s), whose refusal then says what went wrong.
      public static const POLLS:int = 210;

      // How long after `R1;starting` the game's leaving the lobby is still the range's match.
      public static const STARTING_LIFE_MS:int = 300000;

      // The launch: none, or asking (polling; `_polls` sent so far, `_prepared` once `R1;prepare`
      // was seen and the link clicked).
      private static const IDLE:int = 0;

      private static const ASKING:int = 1;

      // What the next match the game plays is: none of ours, the range being started
      // (`_startedAt`), or the range being played (its results are ours to close).
      private static const SESSION_NONE:int = 0;

      private static const SESSION_STARTING:int = 1;

      private static const SESSION_PLAYING:int = 2;

      // The refusal codes' texts (docs/notes/shooting-range.md): 2 bad request, 3 busy, 4 old game, 5 the local
      // host did not start, 6 no range map, 7 timed out at the lobby, 8 switched off.
      private static const REFUSALS:Object = {
         "2":"st_srp_range_refused_bad",
         "3":"st_srp_range_refused_busy",
         "4":"st_srp_range_refused_old_game",
         "5":"st_srp_range_refused_host",
         "6":"st_srp_range_refused_no_map",
         "7":"st_srp_range_refused_timed_out",
         "8":"st_srp_range_refused_off"
      };

      private static const KEY_PREPARING:String = "st_srp_range_preparing";

      private static const KEY_FAILED:String = "st_srp_range_failed";

      private static const KEY_NO_ANSWER:String = "st_srp_range_no_answer";

      private static var _phase:int = IDLE;

      private static var _polls:int = 0;

      private static var _prepared:Boolean = false;

      private static var _session:int = SESSION_NONE;

      private static var _startedAt:int = 0;

      private static var _timer:Timer;

      // The box up now (Preparing, or a refusal's text) and its data.
      private static var _box:Object;

      private static var _boxData:Object;

      private static var _boxText:String;

      public function RangeLaunch()
      {
         super();
      }

      // The short form: the account's own weapon as it is (docs/notes/shooting-range.md).
      public static function ownedText(weaponDict:uint, itemId:uint) : String
      {
         return "SR1;" + weaponDict + ";" + itemId;
      }

      // Whether the player can go now: no launch running, in no room or room queue, no search,
      // in no squad (the lobby refuses anyway, code 3). The inventory's lock is the menu's own.
      public static function canGo() : Boolean
      {
         if(_phase != IDLE)
         {
            return false;
         }
         if(RoomsWindow.me != null && RoomsWindow.me.marked())
         {
            return false;
         }
         if(MainScene.activeMatchMaking || PlayerInfo.isInSquad)
         {
            return false;
         }
         return true;
      }

      public static function get running() : Boolean
      {
         return _phase != IDLE;
      }

      // The text the box up shows (null: none).
      public static function get shownText() : String
      {
         return _box != null ? _boxText : null;
      }

      // Starts a launch with an `SR1` text; false (nothing sent) while another runs or for a text
      // that is no `SR1` one.
      public static function start(text:String) : Boolean
      {
         if(_phase != IDLE || text == null || text.indexOf("SR1;") != 0 || text.length > 255)
         {
            return false;
         }
         _phase = ASKING;
         _polls = 0;
         _prepared = false;
         _session = SESSION_NONE;
         sendAsk(text);
         show(LocalizationData.getName(KEY_PREPARING),true);
         if(_timer == null)
         {
            _timer = new Timer(1000,0);
            // a strong listener: the class holds the timer, and a static method's closure has no
            // other holder
            _timer.addEventListener(TimerEvent.TIMER,onTimer);
         }
         _timer.reset();
         _timer.start();
         return true;
      }

      private static function onTimer(e:TimerEvent) : void
      {
         tick();
      }

      // A second of the launch: the next poll, or the time-out after the last.
      public static function tick() : void
      {
         if(_phase != ASKING)
         {
            stopTimer();
            return;
         }
         if(_polls >= POLLS)
         {
            end(LocalizationData.getName(KEY_NO_ANSWER));
            return;
         }
         _polls += 1;
         sendPoll();
      }

      // Ranking rows (`91`): the range's answer, taken (true) when the first row is at RANGE_START.
      public static function take(rows:Array) : Boolean
      {
         var first:Object = rows != null && rows.length > 0 ? rows[0] : null;
         if(first == null || Number(first.place) != RANGE_START)
         {
            return false;
         }
         try
         {
            answer(String(first.nickname));
         }
         catch(e:Error)
         {
         }
         return true;
      }

      public static function answer(name:String) : void
      {
         var fields:Array = name.split(";");
         if(_phase != ASKING || fields[0] != "R1")
         {
            return;
         }
         switch(String(fields[1]))
         {
            case "prepare":
               if(!_prepared)
               {
                  _prepared = true;
                  clickLink();
               }
               break;
            case "starting":
               if(_session != SESSION_STARTING)
               {
                  _session = SESSION_STARTING;
                  _startedAt = getTimer();
               }
               break;
            case "no":
               _session = SESSION_NONE;
               var key:String = REFUSALS[String(fields[2])];
               end(LocalizationData.getName(key != null ? key : KEY_FAILED));
               break;
            case "none":
               stopTimer();
               _phase = IDLE;
               dropBox();
         }
      }

      // The game leaves the lobby for a match (LobbyMenu.show_loading_screen(false), the lobby
      // menu's on_deactivate): a launch still running ends (the loading closed its box), and the
      // match is the range's when `R1;starting` came for it; any later one is not.
      public static function lobbyGone() : void
      {
         stopTimer();
         _phase = IDLE;
         dropBox();
         if(_session == SESSION_STARTING && getTimer() - _startedAt <= STARTING_LIFE_MS)
         {
            _session = SESSION_PLAYING;
         }
         else
         {
            _session = SESSION_NONE;
         }
      }

      // The game's results screen opened (LobbyMenu.show_victory_screen): true when it is the
      // range's, which the lobby closes at once.
      public static function takeResults() : Boolean
      {
         var ours:Boolean = _session != SESSION_NONE;
         _session = SESSION_NONE;
         return ours;
      }

      // The box's Cancel (or Esc, or the box closed by the lobby): the polling stops, nothing else.
      private static function onCancel(data:Object = null) : void
      {
         stopTimer();
         _phase = IDLE;
         _box = null;
         _boxData = null;
         _boxText = null;
      }

      // The launch ends with a text in place of Preparing: the entry is offered again.
      private static function end(text:String) : void
      {
         stopTimer();
         _phase = IDLE;
         show(text,false);
      }

      private static function stopTimer() : void
      {
         if(_timer != null)
         {
            _timer.stop();
         }
      }

      // A message box with the text and one button: Cancel while preparing, else Close.
      private static function show(text:String, preparing:Boolean) : void
      {
         dropBox();
         var data:Object = {
            "text":text,
            "label_cancel":(preparing ? null : LocalizationData.getName("close")),
            "onYes":onCancel,
            "onNo":onCancel
         };
         _boxData = data;
         _boxText = text;
         try
         {
            var message:Object = Message.showMessage("apply",data,true);
            _box = message;
            if(message)
            {
               message.validateNow();
               if(message.btnAccept && message.btnCancel && message.background)
               {
                  message.btnAccept.visible = false;
                  message.btnAccept.enabled = false;
                  message.btnCancel.x = int(message.background.x + (message.background.width - message.btnCancel.width) / 2);
               }
            }
         }
         catch(e:Error)
         {
         }
      }

      private static function dropBox() : void
      {
         var message:Object = _box;
         if(_boxData != null)
         {
            _boxData.onYes = null;
            _boxData.onNo = null;
         }
         _box = null;
         _boxData = null;
         _boxText = null;
         if(message != null)
         {
            try
            {
               Message.close(uint(message.getMessageId()),true);
            }
            catch(e:Error)
            {
            }
         }
      }

      // The game's three calls (int arguments: the game reads a poll's raw low bits, lobby.md 2.16.1).
      private static function sendAsk(text:String) : void
      {
         try
         {
            ExternalInterface.call("find_players",text);
         }
         catch(e:Error)
         {
         }
      }

      private static function sendPoll() : void
      {
         try
         {
            ExternalInterface.call("request_players_range",RANGE_START,1);
         }
         catch(e:Error)
         {
         }
      }

      private static function clickLink() : void
      {
         try
         {
            ExternalInterface.call("video_tutorial_link_clicked");
         }
         catch(e:Error)
         {
         }
      }
   }
}

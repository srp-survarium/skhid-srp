package survarium.animations
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.events.TimerEvent;
   import flash.external.ExternalInterface;
   import flash.geom.Rectangle;
   import flash.utils.Timer;
   import scaleform.clik.events.ButtonEvent;
   import survarium.data.LocalizationData;

   // The account's animation set (weapon-handling-021.md): "0.21 animations" ticked plays
   // Survarium 0.21d's body in every match, unticked 0.26g's. The kit panel's box, in the room the
   // cells leave right of the boots, in their row, and the one owner of that state.
   //
   // srp's wire (lobby.md 2.16.10): the ranking request at SETS_FIRST asks for the account's set,
   // SETS_FIRST + 1 + code chooses one (code 0: 0.26, 1: 0.21); each is answered with one row at
   // SETS_FIRST, `A1;<done>;<code>` (done 0 the state, 1 chosen, 2 refused: in a match or on the
   // way to one). A click shows at once; one choice is asked at a time and the last click wins: the
   // answer to one asks the next when the player went on meanwhile. A sign-in asks for the state,
   // again every ASK_MS until answered, ASKS in all (an older srp never answers: the box stays
   // unticked).
   public class AnimationSetBox
   {

      public static const SETS_FIRST:int = 2097100000;

      private static const VERSION:String = "A1";

      private static const STATED:int = 0;

      private static const CHOSEN:int = 1;

      private static const REFUSED:int = 2;

      private static const V026:int = 0;

      private static const V021:int = 1;

      private static const ASKS:int = 5;

      private static const ASK_MS:int = 2000;

      // From the boots' cell to the box.
      private static const GAP:Number = 12;

      private static var _shared:AnimationSetBox;

      private var _box:CheckBoxShared;

      // srp's word on the account's set (-1: none yet), the set shown (the last click while it is
      // not srp's yet), and the set of the choice asked and not answered (-1: none).
      private var _srp:int = -1;

      private var _shown:int = V026;

      private var _asked:int = -1;

      private var _asks:Timer;

      public function AnimationSetBox()
      {
         super();
      }

      public static function shared() : AnimationSetBox
      {
         if(_shared == null)
         {
            _shared = new AnimationSetBox();
         }
         return _shared;
      }

      // LocalPlayerProfile.showWeight, once its cells are placed: the box in `panel`, right of the
      // boots' cell `foot`, centred on its row.
      public function attach(panel:DisplayObjectContainer, foot:DisplayObject) : void
      {
         if(this._box != null)
         {
            return;
         }
         this._box = new CheckBoxShared();
         this._box.name = "animationSet";
         this._box.tooltipRendererName = "SrvProfileTipRendererStyled";
         LocalizationData.addButton(this._box,"st_srp_animations_021");
         LocalizationData.addCallback(this.onHint,"st_srp_animations_021_hint");
         this._box.fitLabel();
         this._box.validateNow();
         var row:Rectangle = foot.getBounds(panel);
         this._box.x = Math.round(row.right + GAP);
         this._box.y = Math.round(row.top + (row.height - this._box.height) / 2);
         this._box.selected = this._shown == V021;
         this._box.addEventListener(ButtonEvent.CLICK,this.onClick);
         panel.addChild(this._box);
      }

      private function onHint(value:String) : void
      {
         this._box.tipData = {name:value};
      }

      // LobbyMenu.set_account_name: a lobby sign-in. The account's set is asked for; until it comes
      // the box shows 0.26.
      public function signedIn() : void
      {
         this._srp = -1;
         this._asked = -1;
         this.show(V026);
         if(this._asks == null)
         {
            this._asks = new Timer(ASK_MS,ASKS - 1);
            this._asks.addEventListener(TimerEvent.TIMER,this.onAsk);
         }
         this._asks.reset();
         this._asks.start();
         this.send(SETS_FIRST);
      }

      private function onAsk(e:TimerEvent) : void
      {
         if(this._srp < 0)
         {
            this.send(SETS_FIRST);
         }
         else
         {
            this._asks.stop();
         }
      }

      // PlayerRanking.fillPlayers: the answer at SETS_FIRST (true: taken).
      public static function take(rows:Array) : Boolean
      {
         if(rows == null || rows.length == 0 || rows[0] == null || Number(rows[0].place) != SETS_FIRST)
         {
            return false;
         }
         shared().answer(String(rows[0].nickname));
         return true;
      }

      // `A1;<done>;<code>`: srp's word on the account's set.
      private function answer(row:String) : void
      {
         var head:Array = row.split(";");
         if(head.length < 3 || head[0] != VERSION)
         {
            return;
         }
         var done:int = int(head[1]);
         var srp:int = int(head[2]) == V021 ? V021 : V026;
         var asked:int = this._asked;
         // The player clicked on from srp's last word: that click stays shown, unless refused.
         var clicked:Boolean = this._srp >= 0 && this._shown != this._srp;
         this._asked = -1;
         this._srp = srp;
         if(!clicked || done == REFUSED && this._shown == asked)
         {
            this.show(srp);
         }
         this.askNext();
      }

      private function onClick(e:ButtonEvent) : void
      {
         this._shown = this._box.selected ? V021 : V026;
         this.askNext();
      }

      // The set shown asked for, unless srp has it or a choice is asked.
      private function askNext() : void
      {
         if(this._asked >= 0 || this._srp < 0 || this._shown == this._srp)
         {
            return;
         }
         this._asked = this._shown;
         this.send(SETS_FIRST + 1 + this._shown);
      }

      private function show(set:int) : void
      {
         this._shown = set;
         if(this._box != null)
         {
            this._box.selected = set == V021;
         }
      }

      // The start an int, as the game reads it (lobby.md 2.16.1).
      private function send(start:int) : void
      {
         try
         {
            ExternalInterface.call("request_players_range",start,1);
         }
         catch(e:Error)
         {
         }
      }
   }
}

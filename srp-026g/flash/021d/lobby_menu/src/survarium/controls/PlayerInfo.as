package survarium.controls
{
   import fl.transitions.easing.Strong;
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.events.TimerEvent;
   import flash.text.TextField;
   import flash.utils.Timer;
   import scaleform.clik.layout.LayoutData;
   import scaleform.clik.motion.Tween;
   
   public class PlayerInfo extends MovieClip
   {
      
      public static var premiumLeft:String;
      
      protected static var _name:String = "#nickname";
      
      protected static var _commander:Boolean = true;
      
      public static var premiumMoney:uint = 0;
      
      public static var genericMoney:uint = 0;
      
      public static var premiumState:uint = 0;
      
      public static var isInSquad:Boolean = false;
      
      public static var isSquadFull:Boolean = false;
      
      protected var _coins:int;
      
      protected var _coinsP:int;
      
      protected var _coinsNew:int = 0;
      
      protected var _coinsPNew:int = 0;
      
      protected var outTimer:Timer = new Timer(2000,1);
      
      protected var outTimerP:Timer = new Timer(2000,1);
      
      public var layoutData:LayoutData;
      
      public var playerName:TextField;
      
      public var playerCoins:TextField;
      
      public var playerCoinsP:TextField;
      
      public var playerCoinsNew:TextField;
      
      public var playerCoinsPNew:TextField;
      
      public var _goldIcon:MovieClip;
      
      public var _picon:MovieClip;
      
      public function PlayerInfo()
      {
         super();
         this.outTimer.addEventListener(TimerEvent.TIMER_COMPLETE,this.onTimerComplete);
         this.outTimerP.addEventListener(TimerEvent.TIMER_COMPLETE,this.onTimerComplete);
      }
      
      public static function set commander(param1:Boolean) : void
      {
         _commander = param1;
      }
      
      public static function get commander() : Boolean
      {
         return _commander;
      }
      
      public static function set nickname(param1:String) : void
      {
         _name = param1;
      }
      
      public static function get nickname() : String
      {
         return _name;
      }
      
      public function set premium_money_new(param1:int) : void
      {
         this._coinsPNew = 5000;
         this.outTimerP.reset();
         this.outTimerP.start();
         this.playerCoinsPNew.alpha = 0;
         this.playerCoinsPNew.x = 124;
         this.playerCoinsPNew.y = 48;
         this.playerCoinsPNew.textColor = param1 < 0 ? 13369344 : 6749952;
         new Tween(500,this.playerCoinsPNew,{
            "x":124 + 15,
            "alpha":1
         },{"ease":Strong.easeOut});
         if(param1 < 0)
         {
            this.playerCoinsPNew.text = param1.toString();
         }
         else
         {
            this.playerCoinsPNew.text = "+" + param1.toString();
         }
      }
      
      public function set generic_money_new(param1:int) : void
      {
         this._coinsNew = 5000;
         this.outTimer.reset();
         this.outTimer.start();
         this.playerCoinsNew.x = 124;
         this.playerCoinsNew.y = 23;
         this.playerCoinsNew.alpha = 0;
         this.playerCoinsNew.textColor = param1 < 0 ? 13369344 : 6749952;
         new Tween(500,this.playerCoinsNew,{
            "x":124 + 15,
            "alpha":1
         },{"ease":Strong.easeOut});
         if(param1 < 0)
         {
            this.playerCoinsNew.text = param1.toString();
         }
         else
         {
            this.playerCoinsNew.text = "+" + param1.toString();
         }
      }
      
      public function set premium_money(param1:int) : void
      {
         this._coinsP = param1;
         this.playerCoinsP.text = param1.toString();
      }
      
      public function get premium_money() : int
      {
         return this._coinsP;
      }
      
      public function set generic_money(param1:int) : void
      {
         this._coins = param1;
         this.playerCoins.text = param1.toString();
      }
      
      public function get generic_money() : int
      {
         return this._coins;
      }
      
      public function setData(param1:Object) : void
      {
         nickname = param1.nickname;
         premiumMoney = param1.premium_money;
         genericMoney = param1.generic_money;
         if(param1.premium_money_new != undefined && this.playerCoinsP.text != "")
         {
            this.premium_money_new = param1.premium_money_new;
         }
         else if(this.playerCoinsP.text != "" && param1.premium_money - this._coinsP != 0)
         {
            this.premium_money_new = param1.premium_money - this._coinsP;
         }
         if(param1.generic_money_new != undefined && this.playerCoins.text != "")
         {
            this.generic_money_new = param1.generic_money_new;
         }
         else if(this.playerCoins.text != "" && param1.generic_money - this._coins != 0)
         {
            this.generic_money_new = param1.generic_money - this._coins;
         }
         this.premium_money = param1.premium_money;
         this.generic_money = param1.generic_money;
         dispatchEvent(new Event(Event.CHANGE));
      }
      
      protected function onTimerComplete(param1:Event) : void
      {
         if(param1.target == this.outTimer)
         {
            this.playerCoinsNew.alpha = 1;
            new Tween(500,this.playerCoinsNew,{
               "x":124 + 30,
               "alpha":0
            },{"ease":Strong.easeOut});
         }
         else
         {
            this.playerCoinsPNew.alpha = 1;
            new Tween(500,this.playerCoinsPNew,{
               "x":124 + 30,
               "alpha":0
            },{"ease":Strong.easeOut});
         }
      }
   }
}


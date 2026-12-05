package survarium.controls
{
   import fl.transitions.easing.Strong;
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.events.TimerEvent;
   import flash.text.TextField;
   import flash.utils.Dictionary;
   import flash.utils.Timer;
   import scaleform.clik.layout.LayoutData;
   import scaleform.clik.motion.Tween;
   import survarium.constants.ClanState;
   import survarium.constants.Faction;
   
   public class PlayerInfo extends MovieClip
   {
      
      protected static var _name:String = "";
      
      protected static var _commander:Boolean = true;
      
      public static const MAX_FREE_ITEMS_COUNT:int = 1000;
      
      public static var maxWeight:Number = 0;
      
      public static var curWeight:Number = 0;
      
      public static var experienceCurrent:int = 0;
      
      public static var experienceNext:int = 0;
      
      public static var ammoBags:int = 0;
      
      public static const MAX_POCKET_UNITS:int = 5;

      public static var pocketSize:int = 0;

      private static var additionalMedicine:Boolean = false;

      // Toxic Smoke (441): a grenade of one unit takes one and a half of a pocket's units; Bear Trap
      // (444): a trap does (the server's KitLayout, PocketShare).
      private static var heavyGrenades:Boolean = false;

      private static var heavyTraps:Boolean = false;

      // Tank Container (445) taken: a kit that wears an oxygen tank has one more artefact
      // container (srp's kit block; the tank's card lists it).
      public static var tankContainer:Boolean = false;

      // Only committed skill values affect equipment, never unspent previews.
      public static function committedSkills(value:Array) : void
      {
         additionalMedicine = false;
         tankContainer = false;
         heavyGrenades = false;
         heavyTraps = false;
         for each(var skill:Object in value)
         {
            if(skill == null || skill.value <= 0)
            {
               continue;
            }
            if(skill.id == 322)
            {
               additionalMedicine = true;
            }
            if(skill.id == 441)
            {
               heavyGrenades = true;
            }
            if(skill.id == 444)
            {
               heavyTraps = true;
            }
            if(skill.id == 445)
            {
               tankContainer = true;
            }
         }
      }

      // The player's own kit's pockets: the exe's set_quick_slot_size for the kit shown and the
      // account's committed skills.
      public static function pockets() : PocketRules
      {
         return new PocketRules(pocketSize,additionalMedicine,heavyGrenades,heavyTraps);
      }

      public static function pocketUnits(category:uint, size:Number) : int
      {
         return pockets().units(category,size);
      }

      public static function itemUnits(category:uint, size:Number) : Number
      {
         return pockets().itemUnits(category,size);
      }
      
      public static var currentLevel:int = 0;
      
      public static var activeFaction:int = Faction.NONE;
      
      public static var clanState:uint = ClanState.RESERVE;
      
      public static var genericMoney:uint = 0;
      
      public static var questRewardsMultiplierReputation:Number = 1;
      
      public static var questRewardsMultiplierMoney:Number = 1;
      
      public static var isInTeam:Boolean = false;
      
      public static var isCommander:Boolean = false;
      
      public static var isInSquad:Boolean = false;
      
      public static var isSquadFull:Boolean = false;
      
      public static var isTeamCommander:Boolean = false;
      
      public static var isClanIviter:Boolean = false;
      
      public static var isClanManager:Boolean = false;
      
      protected static var _vouchersDictId:Dictionary = new Dictionary();
      
      protected static var _vouchersType:Dictionary = new Dictionary();
      
      protected var _coins:int;
      
      protected var _coinsNew:int = 0;
      
      protected var outTimer:Timer = new Timer(2000,1);
      
      public var layoutData:LayoutData;
      
      public var playerName:TextField;
      
      public var playerCoins:TextField;
      
      // playerCoinsP, playerCoinsPNew, _goldIcon: the gold balance's pieces of the symbol, which no
      // code feeds: there is no gold (the owner, 2026-11-08).
      public var playerCoinsP:TextField;
      
      public var playerCoinsNew:TextField;
      
      public var playerCoinsPNew:TextField;
      
      public var _goldIcon:MovieClip;
      
      public var _picon:MovieClip;
      
      public function PlayerInfo()
      {
         super();
         this.outTimer.addEventListener(TimerEvent.TIMER_COMPLETE,this.onTimerComplete);
      }
      
      public static function set commander(value:Boolean) : void
      {
         _commander = value;
      }
      
      public static function get commander() : Boolean
      {
         return _commander;
      }
      
      public static function set nickname(value:String) : void
      {
         _name = value;
      }
      
      public static function get nickname() : String
      {
         return _name;
      }
      
      public static function getVoucherId(voucherType:uint) : uint
      {
         trace("getVoucherId::",voucherType,_vouchersType[voucherType] ? _vouchersType[voucherType].id : "noSuchVoucher");
         if(!_vouchersType[voucherType])
         {
            return 0;
         }
         return _vouchersType[voucherType].id;
      }
      
      public static function getVoucherCount(voucherType:uint) : uint
      {
         trace("getVoucherCount::",voucherType,_vouchersType[voucherType] ? _vouchersType[voucherType].count : "noSuchVoucher");
         if(!_vouchersType[voucherType])
         {
            return 0;
         }
         return _vouchersType[voucherType].count;
      }
      
      public static function getVoucherDictId(voucherType:uint) : uint
      {
         if(!_vouchersType[voucherType])
         {
            return 0;
         }
         trace("getVoucherDictId::",voucherType,_vouchersType[voucherType].dictId);
         return _vouchersType[voucherType].dictId;
      }
      
      public static function setVoucherCount(voucherDictId:uint, voucherCount:uint, voucherType:uint, voucherId:uint) : void
      {
         var voucher:Object;
         trace("setVoucherCount::",voucherDictId,voucherCount,voucherType,voucherId);
         if(!_vouchersDictId[voucherDictId])
         {
            voucher = {
               id:voucherId,
               type:voucherType,
               count:voucherCount,
               dictId:voucherDictId
            };
            trace("createVaucher::",voucherType,voucherDictId,voucherId);
            _vouchersDictId[voucherDictId] = voucher;
            _vouchersType[voucherType] = voucher;
         }
         else
         {
            if(voucherId && _vouchersDictId[voucherDictId].id != voucherId)
            {
               trace("updateVoucherId::",voucherId);
               _vouchersDictId[voucherDictId].id = voucherId;
            }
            _vouchersDictId[voucherDictId].count = voucherCount;
         }
      }
      
      public static function setVouchers(vouchers:Array) : void
      {
         var total:uint = vouchers.length;
         var i:uint = 0;
         var voucherType:uint;
         var voucherDictId:uint;
         var voucher:Object;
         while(i < total)
         {
            voucherType = (vouchers[i].type);
            voucherDictId = (vouchers[i].dictId);
            voucher = {
               type:voucherType,
               count:0,
               dictId:voucherDictId
            };
            trace("createVaucher:;",voucherDictId,voucherType);
            _vouchersDictId[voucherDictId] = voucher;
            _vouchersType[voucherType] = voucher;
            i++;
         }
      }
      
      public function set generic_money_new(value:int) : void
      {
         _coinsNew = 5000;
         this.outTimer.reset();
         this.outTimer.start();
         this.playerCoinsNew.x = 124;
         this.playerCoinsNew.y = 23;
         this.playerCoinsNew.alpha = 0;
         this.playerCoinsNew.textColor = value < 0 ? 13369344 : 6749952;
         new Tween(500,this.playerCoinsNew,{
            x:124 + 15,
            alpha:1
         },{ease:Strong.easeOut});
         if(value < 0)
         {
            this.playerCoinsNew.text = value.toString();
         }
         else
         {
            this.playerCoinsNew.text = "+" + value.toString();
         }
      }
      
      public function set generic_money(value:int) : void
      {
         _coins = value;
         this.playerCoins.text = value.toString();
      }
      
      public function get generic_money() : int
      {
         return this._coins;
      }
      
      public function setData(newData:Object) : void
      {
         nickname = newData.nickname;
         genericMoney = newData.generic_money;
         if(newData.generic_money_new != undefined && this.playerCoins.text != "")
         {
            generic_money_new = newData.generic_money_new;
         }
         else if(this.playerCoins.text != "" && newData.generic_money - this._coins != 0)
         {
            generic_money_new = newData.generic_money - this._coins;
         }
         generic_money = newData.generic_money;
         dispatchEvent(new Event(Event.CHANGE));
      }
      
      protected function onTimerComplete(event:Event) : void
      {
         this.playerCoinsNew.alpha = 1;
         new Tween(500,this.playerCoinsNew,{
            x:124 + 30,
            alpha:0
         },{ease:Strong.easeOut});
      }
   }
}


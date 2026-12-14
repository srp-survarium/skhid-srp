package survarium.ammo
{
   import flash.display.DisplayObjectContainer;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.text.TextField;
   import flash.utils.Dictionary;
   import scaleform.clik.constants.DirectionMode;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.TileList;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.ListEvent;
   import scaleform.gfx.FocusManager;
   import survarium.data.LocalizationData;
   
   public class ItemsSelector extends UIComponent
   {
      
      public var owner:DisplayObjectContainer;
      
      public var btn_apply:Button;
      
      public var btn_cancel:Button;
      
      public var btn_clear:Button;
      
      public var btn_close:Button;
      
      public var st_items:TextField;
      
      public var st_med:TextField;
      
      public var st_stym:TextField;
      
      public var st_mine:TextField;
      
      public var st_grenade:TextField;
      
      public var st_scan:TextField;
      
      public var st_other:TextField;
      
      protected var _ae:AmmoShareElement;
      
      protected var _tg:MovieClip;
      
      protected var _last_data:Object = null;
      
      protected var _last_list:TileList;
      
      protected var _list:Dictionary;
      
      protected var _listData:Dictionary;
      
      protected var _backSprite:Sprite;
      
      protected var _categoryes:Array;
      
      public function ItemsSelector()
      {
         var _loc2_:Array = null;
         var _loc3_:TileList = null;
         this._list = new Dictionary();
         this._listData = new Dictionary();
         this._backSprite = new BackWhite();
         this._categoryes = [10,23,11,24];
         super();
         this.btn_apply.addEventListener(ButtonEvent.CLICK,this.onOK);
         this.btn_clear.addEventListener(ButtonEvent.CLICK,this.onClear);
         this.btn_cancel.addEventListener(ButtonEvent.CLICK,this.hide);
         this.btn_close.addEventListener(ButtonEvent.CLICK,this.hide);
         addEventListener(ListEvent.INDEX_CHANGE,this.selectNewAmmo);
         stop();
         if(MainScene.stage)
         {
            MainScene.stage.addEventListener(Event.RESIZE,this.show);
         }
         var _loc1_:uint = 0;
         while(_loc1_ < this._categoryes.length)
         {
            _loc2_ = new Array();
            this._listData[this._categoryes[_loc1_]] = _loc2_;
            _loc3_ = new AmmoSelectList();
            _loc3_.addEventListener(ListEvent.ITEM_DOUBLE_CLICK,this.onOK,false,0,true);
            this._list[this._categoryes[_loc1_]] = _loc3_;
            addChild(_loc3_);
            _loc3_.direction = DirectionMode.HORIZONTAL;
            _loc3_.itemRendererName = "SrvItemSelectSlot";
            _loc3_.rowHeight = 120;
            _loc3_.columnWidth = 80;
            _loc3_.y = (_loc3_.rowHeight + 1) * _loc1_ + 37;
            _loc3_.x = 138;
            _loc3_.setSize(_loc2_.length * _loc3_.columnWidth,_loc3_.rowHeight);
            _loc1_++;
         }
         LocalizationData.addTextField(this.st_items,"filter_items");
         LocalizationData.addTextField(this.st_med,"filter_medkit");
         LocalizationData.addTextField(this.st_stym,"filter_stimulator");
         LocalizationData.addTextField(this.st_mine,"filter_mine");
         LocalizationData.addTextField(this.st_grenade,"filter_grenade");
         LocalizationData.addTextField(this.st_scan,"filter_scaner");
         LocalizationData.addTextField(this.st_other,"other");
         LocalizationData.addButton(this.btn_apply,"choose");
         LocalizationData.addButton(this.btn_cancel,"close");
         LocalizationData.addButton(this.btn_clear,"clear");
      }
      
      public function getAmmoElelemnt() : AmmoShareElement
      {
         return this._ae;
      }
      
      public function setAmmoElelemnt(param1:AmmoShareElement) : void
      {
         var _loc2_:TileList = null;
         var _loc3_:uint = 0;
         if(!this._tg)
         {
            this._tg = new SrvGanName_long();
         }
         this._tg.y = 310;
         this._tg.x = -50;
         addChild(this._tg);
         this._ae = param1;
         this._ae.y = 330;
         this._ae.x = -35;
         addChild(this._ae);
         gotoAndStop(2);
         this.btn_clear.visible = false;
         this.btn_clear.enabled = false;
         this._last_data = param1.getData();
         this.btn_apply.enabled = true;
         for each(_loc2_ in this._list)
         {
            _loc3_ = 0;
            while(_loc3_ < _loc2_.dataProvider.length)
            {
               if(_loc2_.dataProvider[_loc3_].itemId == param1.getData().itemId)
               {
                  if(_loc2_.selectedIndex != _loc3_)
                  {
                     this._last_list = _loc2_;
                     _loc2_.selectedIndex = _loc3_;
                     return;
                  }
               }
               _loc3_++;
            }
         }
      }
      
      public function removeAmmoElelemnt() : void
      {
         removeChild(this._ae);
         removeChild(this._tg);
         gotoAndStop(1);
         this.btn_clear.visible = true;
         this.btn_clear.enabled = true;
      }
      
      public function show(param1:Event = null) : void
      {
         scaleY = scaleX = 1 / MainScene.scaleFactor;
         if(this.owner)
         {
            if(param1 == null)
            {
               this.owner.addChild(this);
               this.owner.addChildAt(this._backSprite,this.owner.getChildIndex(this));
            }
            if(stage)
            {
               this._backSprite.width = stage.stageWidth;
               this._backSprite.height = stage.stageHeight;
            }
            this._backSprite.x = -this.owner.x;
            this._backSprite.y = -this.owner.y;
         }
      }
      
      public function hide(param1:Event = null) : void
      {
         visible = false;
         if(this._last_list)
         {
            this._last_list.selectedIndex = -1;
         }
         if(this.owner)
         {
            this.owner.removeChild(this._backSprite);
            if(this.owner.contains(this))
            {
               this.owner.removeChild(this);
            }
            FocusManager.setModalClip(this.owner as Sprite);
         }
         if(this._ae)
         {
            removeChild(this._ae);
         }
         MainScene.activePop = null;
         this.btn_apply.enabled = false;
         this._last_list = null;
         this._last_data = null;
         if(currentFrame == 2)
         {
            this.removeAmmoElelemnt();
         }
      }
      
      public function closePopup() : void
      {
         this.hide();
      }
      
      public function setData(param1:Array) : void
      {
         var _loc3_:TileList = null;
         var _loc6_:Object = null;
         var _loc7_:Object = null;
         var _loc8_:Array = null;
         var _loc9_:int = 0;
         MainScene.activePop = this;
         var _loc2_:uint = 0;
         while(_loc2_ < param1.length)
         {
            _loc7_ = param1[_loc2_];
            if(!this._listData[_loc7_.category])
            {
               this._listData[_loc7_.category] = new Array();
            }
            _loc8_ = this._listData[_loc7_.category];
            _loc8_.push(_loc7_);
            _loc2_++;
         }
         var _loc4_:uint = 37;
         var _loc5_:uint = 140;
         for(_loc6_ in this._listData)
         {
            if(!this._list[_loc6_])
            {
               _loc3_ = new AmmoSelectList();
               _loc3_.addEventListener(ListEvent.ITEM_DOUBLE_CLICK,this.onOK,false,0,true);
               this._list[_loc6_] = _loc3_;
               addChild(_loc3_);
               _loc3_.direction = DirectionMode.HORIZONTAL;
               _loc3_.itemRendererName = "SrvItemSelectSlot";
               _loc3_.rowHeight = 44;
               _loc3_.columnWidth = 65;
               _loc9_ = (this._listData[_loc6_] as Array).length * _loc3_.columnWidth;
               _loc3_.setSize(_loc9_,_loc3_.rowHeight);
            }
            else
            {
               _loc3_ = this._list[_loc6_];
               _loc9_ = (this._listData[_loc6_] as Array).length * _loc3_.columnWidth;
               _loc3_.setSize(_loc9_,_loc3_.rowHeight);
            }
            _loc4_ += _loc3_.rowHeight;
            _loc3_.dataProvider = new DataProvider(this._listData[_loc6_]);
            this._listData[_loc6_].length = 0;
            _loc3_.dataProvider.invalidate();
         }
      }
      
      protected function onClear(param1:ButtonEvent) : void
      {
         this._last_data = null;
         this.onOK();
      }
      
      protected function selectNewAmmo(param1:ListEvent) : void
      {
         if(param1.index == -1)
         {
            return;
         }
         if(Boolean(this._last_list) && this._last_list != param1.target)
         {
            this._last_list.selectedIndex = -1;
            this._last_list.dataProvider.invalidate();
         }
         this._last_data = param1.itemData;
         this._last_list = param1.target as TileList;
         this.btn_apply.enabled = true;
         if(this._ae)
         {
            this._ae.selectNewAmmo(param1);
         }
      }
      
      protected function onOK(param1:Event = null) : void
      {
         var _loc2_:ListEvent = new ListEvent(ListEvent.ITEM_CLICK);
         _loc2_.itemData = this._last_data;
         dispatchEvent(_loc2_);
         this.hide();
      }
   }
}


package survarium.controls
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.Label;
   import scaleform.clik.controls.TileList;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.IndexEvent;
   import scaleform.clik.events.ListEvent;
   import scaleform.clik.layout.LayoutData;
   import survarium.Util;
   import survarium.ammo.ItemCountControl;
   import survarium.buttons.ButtonItemBuy;
   import survarium.buttons.ButtonProgress;
   import survarium.core.Icon;
   import survarium.data.IconContainer;
   import survarium.data.LocalizationData;
   import survarium.data.PropertiesDescriptor;
   
   public class ItemCard extends MovieClip
   {
      
      public static const SELL:String = "sell";
      
      public static const BUY:String = "buy";
      
      public var layoutData:LayoutData;
      
      public var textField:TextField;
      
      public var textField2:TextField;
      
      public var descrField:TextField;
      
      public var spriteAnchor:Sprite;
      
      public var item_compare:ItemCompare;
      
      public var btn_context1:ButtonItemBuy;
      
      public var btn_context2:ButtonProgress;
      
      public var btn_context4:Button;
      
      public var btn_context3:ButtonProgress;
      
      public var option_stepper:NumericStepperLabel;
      
      public var background:Sprite;
      
      public var slot_selector:MovieClip;
      
      public var item_stepper:ItemCountControl;
      
      public var background2:MovieClip;
      
      public var labels:MovieClip = new SrvGunName();
      
      public var btn_show_r:Button;
      
      public var btn_show_l:Button;
      
      public var btn_cancel:Button;
      
      public var btn_close:Button;
      
      public var label_cost:Label;
      
      public var btnClose:Button;
      
      public var btnClose2:Button;
      
      public var modificatorList:TileList;
      
      public var modificatorsBackground:Sprite;
      
      public var weaponIcon:MovieClip;
      
      protected const BORDER_OFFSET:uint = 9;
      
      protected const BUTTON_MARGIN:uint = 4;
      
      protected var _cost:Number = 0;
      
      protected var _data:Object;
      
      protected var isShopItems:Boolean;
      
      protected var isQuickSlot:Boolean;
      
      protected var isStack:Boolean;
      
      protected var _money_type:int = 0;
      
      protected var _step:int = 0;
      
      protected var _selectedItemData:Object = null;
      
      protected var _inventory:InventoryList;
      
      protected var _propsDescriptor:PropertiesDescriptor;
      
      protected var _modifiersIconContainer:IconContainer;
      
      public function ItemCard()
      {
         super();
         var _loc1_:uint = (this.background.width - this.BORDER_OFFSET * 2 - this.BUTTON_MARGIN) / 3;
         trace("ItemCard::buttonWidth",_loc1_);
         this.btn_show_r.x = this.background.width / 2 + 5;
         this.btn_show_l.x = this.background.width / 2 - 5 - this.btn_show_l.width;
         this.btn_context4.x = this.BORDER_OFFSET;
         this.modificatorList.addEventListener(ListEvent.ITEM_ROLL_OVER,this.onRollOver);
         this.modificatorList.addEventListener(ListEvent.ITEM_ROLL_OUT,this.onRollOut);
         this.option_stepper.x = this.btn_context2.x;
         this.option_stepper.y = this.btn_context2.y;
         this.option_stepper.addEventListener(IndexEvent.INDEX_CHANGE,this.checkButtonEnabled);
         this.item_stepper.addEventListener(Event.CHANGE,this.checkButtonEnabled2);
         this.btn_context1.addEventListener(ButtonEvent.CLICK,this.acceptAction);
         this.btn_context4.addEventListener(ButtonEvent.CLICK,this.acceptAction);
         this.btn_cancel.addEventListener(ButtonEvent.CLICK,this.cancelAction);
         this.slot_selector.visible = false;
         this.item_stepper.visible = false;
         this.slot_selector.itemsTileList.addEventListener(ListEvent.ITEM_CLICK,this.onSlotUpdate);
         alpha = 0;
         this.item_compare.addEventListener(Event.RESIZE,this.updateLayout);
         this.background2.visible = false;
         this.btn_show_r.visible = this.btn_show_l.visible = false;
         LocalizationData.addButton(this.btn_show_l,"buy");
         LocalizationData.addButton(this.btn_show_r,"sell");
         LocalizationData.addButton(this.btn_cancel,"cancel");
         LocalizationData.addButton(this.btn_close,"close");
         this.btn_show_r.addEventListener(ButtonEvent.CLICK,this.onBtnClick2);
         this.btn_show_l.addEventListener(ButtonEvent.CLICK,this.onBtnClick1);
         this.btn_close.addEventListener(ButtonEvent.CLICK,this.closeSelection);
         this.btnClose.addEventListener(ButtonEvent.CLICK,this.closeSelection);
         this.btnClose2.addEventListener(ButtonEvent.CLICK,this.closeSelection);
         addChild(this.labels);
         this.btn_context1.tooltipRendererName = "SrvProfileTipRendererStyled";
         this.btn_context2.tooltipRendererName = "SrvProfileTipRendererStyled";
         this.btn_context3.tooltipRendererName = "SrvProfileTipRendererStyled";
      }
      
      private function onRollOut(param1:ListEvent) : void
      {
         trace("onRollOut::");
         this.item_compare.setModifiers(null);
      }
      
      private function onRollOver(param1:ListEvent) : void
      {
         trace("onRollOver::",param1.type,param1.target,param1.currentTarget);
         if(param1.itemData)
         {
            this.item_compare.setModifiers(param1.itemData);
         }
      }
      
      public function updateSelectedItem(param1:Object) : void
      {
         this._selectedItemData = param1.data;
         trace("itemCardUpdateSelectedItemSt::",param1.data);
         if(!this._selectedItemData)
         {
            return;
         }
         trace("updateValueTo::",this._data.name,this._data.id,this.item_stepper.stepper_backpack.value,this._selectedItemData.condition_or_stack);
         this.item_stepper.stepper_backpack.value = this._selectedItemData.condition_or_stack;
         dispatchEvent(new Event(Event.COMPLETE));
         trace("itemCardUpdateSelectedItem::",this._selectedItemData);
      }
      
      protected function closeSelection(param1:Event) : void
      {
         dispatchEvent(new Event(Event.CLOSE));
      }
      
      protected function cancelAction(param1:Event) : void
      {
         this.item_stepper.cancel();
      }
      
      protected function onBtnClick1() : void
      {
         var _loc1_:Object = null;
         var _loc2_:PlayerProfile = null;
         var _loc3_:int = 0;
         if(this._data)
         {
            _loc1_ = this._data;
            _loc2_ = parent["player_profile"];
            _loc3_ = int(GangShop.getInstance().getItemPrice(_loc1_.dictId));
            GangShop.buyFunction(_loc2_.profileId,_loc1_.id,_loc1_.dictId,_loc1_.descriptor,100,_loc1_.count,_loc3_,_loc1_.seller);
         }
      }
      
      protected function onBtnClick2() : void
      {
         if(!this._data)
         {
            return;
         }
         var _loc1_:Object = this._data;
         trace("Try to Sell pr:" + " uid:" + _loc1_.dictId + " cnt:" + _loc1_.condition_or_stack + " iss:" + _loc1_.is_stack + " price:" + int(GangShop.getInstance().getItemPrice(_loc1_.dictId)) + " jj:" + _loc1_.id);
         var _loc2_:Object = new Object();
         if(!_loc1_.is_stack)
         {
            _loc2_.count = 1;
         }
         else
         {
            _loc2_.count = int(_loc1_.condition_or_stack);
         }
         _loc2_.price = GangShop.getInstance().getItemPrice(_loc1_.dictId) / 2;
         _loc2_.id = _loc1_.id;
         _loc2_.uid = _loc1_.dictId;
         _loc2_.sell = true;
         _loc2_.name = _loc1_.name;
         _loc2_.is_stack = _loc1_.is_stack;
         _loc2_.weight = _loc1_.weight;
         if(_loc1_.clip_size)
         {
            _loc2_.clip_size = _loc1_.clip_size;
         }
         _loc2_.icon = (_loc1_.icon as Icon).clone();
         Message.showMessage(1,"asks",_loc2_,true);
      }
      
      override public function set x(param1:Number) : void
      {
         super.x = int(param1 * MainScene.scaleFactor) / MainScene.scaleFactor;
      }
      
      override public function set y(param1:Number) : void
      {
         super.y = int(param1 * MainScene.scaleFactor) / MainScene.scaleFactor;
         var _loc2_:int = this.btn_context1.y + y;
         _loc2_ = int(_loc2_ * MainScene.scaleFactor) / MainScene.scaleFactor;
         this.btn_context3.y = this.btn_context1.y = this.btn_context2.y = this.option_stepper.y = _loc2_ - y;
      }
      
      public function getItemData() : Object
      {
         return this._data;
      }
      
      public function setInventory(param1:InventoryList) : void
      {
         this._inventory = param1;
      }
      
      public function setItemData(param1:Object) : void
      {
         if(this._data == param1)
         {
            return;
         }
         this._data = param1;
         if(this._data != null)
         {
            alpha = 1;
            this.updateData();
         }
         else
         {
            alpha = 0;
         }
      }
      
      protected function onSlotUpdate(param1:ListEvent = null) : void
      {
         this.slotUpdate(param1.itemData);
      }
      
      protected function slotUpdate(param1:Object) : void
      {
         this._cost = this.isShopItems || this.isQuickSlot ? Number(param1.cost) : param1.cost / 2;
         this._step = param1.clip_size == undefined ? 1 : int(param1.clip_size);
         this.textField.text = param1 ? param1.name : "";
         trace("onSlotUpdate",this._cost,param1.cost);
         this.item_stepper.setData(param1,true);
      }
      
      protected function buyCurrentItem() : void
      {
         trace("buyCurrentItem");
         dispatchEvent(new Event(BUY));
         ExternalInterface.call("buy_ok_clicked",this._data.dictId,uint(1),uint(this._data.seller),this._money_type);
      }
      
      protected function acceptAction(param1:Event = null) : void
      {
         trace("acceptAction");
         if(this.isQuickSlot && param1.target == this.btn_context4)
         {
            dispatchEvent(new Event(Event.COMPLETE));
         }
         else if(this.isShopItems)
         {
            if(!this._data.is_stack)
            {
               if(Boolean(this._inventory) && !this._inventory.hasItem(this._data.dictId))
               {
                  dispatchEvent(new Event(BUY));
                  ExternalInterface.call("buy_ok_clicked",this._data.dictId,uint(1),uint(this._data.seller),this._money_type);
               }
               else
               {
                  Message.showMessage(33,"apply",{
                     "text":LocalizationData.getName("already_in_inventory"),
                     "onYes":this.buyCurrentItem
                  });
               }
            }
            else
            {
               dispatchEvent(new Event(BUY));
               ExternalInterface.call("buy_ok_clicked",this._data.dictId,uint(1),uint(this._data.seller),this._money_type);
            }
         }
         else
         {
            this.onBtnClick2();
         }
         this.option_stepper.value = 0;
         this.btn_cancel.enabled = false;
         this.btn_context4.enabled = this.btn_cancel.enabled;
      }
      
      protected function checkButtonEnabled2(param1:Event = null) : void
      {
         this.btn_context4.enabled = this.item_stepper.stepper_backpack.maximum != 0;
         this.label_cost.text = String(this.item_stepper.getCount() * this._cost);
         this.btn_cancel.enabled = this.item_stepper.hasChanged();
         this.btn_context4.enabled = this.btn_cancel.enabled;
      }
      
      protected function checkButtonEnabled(param1:Event = null) : void
      {
         this.btn_context1.enabled = (!this.isShopItems || this._data.canBuy == true) && (!this.option_stepper.visible || this.option_stepper.value != 0 || !this.isShopItems);
         trace("IC:checkButtonEnabled",this._data.canBuy,this.btn_context1.enabled);
         if(this.option_stepper.visible)
         {
            this.btn_context1.value = int(this.option_stepper.value * this._cost);
            this.option_stepper.label = int(this._cost * this._step).toString();
         }
      }
      
      protected function size() : void
      {
         var _loc2_:* = undefined;
         trace("szItemCard",width,height,getBounds(parent));
         var _loc1_:uint = 0;
         while(_loc1_ < numChildren)
         {
            _loc2_ = this.getChildAt(_loc1_);
            if(_loc2_)
            {
               trace("chd",_loc2_,_loc2_.name,_loc2_.x,_loc2_.y,_loc2_.width,_loc2_.height,"|",_loc2_.x + _loc2_.width,_loc2_.y + _loc2_.height,_loc2_.getBounds(this));
            }
            _loc1_++;
         }
      }
      
      protected function updateLayout(param1:Event = null) : void
      {
         var _loc2_:int = this.textField.y + 35;
         if(this.isQuickSlot)
         {
            this.item_compare.y = _loc2_;
            this.background2.height = 150;
         }
         else
         {
            this.item_compare.y = _loc2_ + 15;
         }
         var _loc3_:int = int(this.item_compare.y + this.item_compare.height + 10);
         _loc3_ = int(_loc3_ * MainScene.scaleFactor) / MainScene.scaleFactor;
         this.background.height = int(_loc3_ + this.btn_context1.height + 30 - this.background.y);
         this.btn_context3.y = this.btn_context1.y = this.btn_context2.y = this.option_stepper.y = this.background.y + this.background.height - 42;
         this.item_stepper.y = this.item_compare.y;
         this.background2.y = this.background.y - this.background2.height - 10;
         this.btnClose.y = this.background2.y + 2;
         if(this.isQuickSlot || this.isStack)
         {
            this.textField2.y = this.background2.y;
            this.labels.y = this.textField2.y + 35;
            this.labels.x = this.item_stepper.x + 70;
            this.btn_context4.y = this.background2.y + 113;
            this.item_stepper.y = this.background2.y + 40;
            this.option_stepper.y = this.background2.y + 40;
            this.btn_cancel.y = this.btn_context4.y;
            this.label_cost.x = 304;
            this.label_cost.y = this.item_stepper.y + 20;
            this.btn_close.y = this.btn_cancel.y;
            this.btn_cancel.x = this.background2.width - this.btn_cancel.width - this.BORDER_OFFSET;
         }
         else
         {
            this.textField2.y = this.background2.y;
            this.btn_context4.y = this.background2.y;
            this.labels.y = this.textField2.y + 35;
         }
         this.btn_show_r.y = this.btn_show_l.y = this.btn_context3.y - 3;
         MainScene.layout.reflow();
      }
      
      public function setPropsDescriptor(param1:PropertiesDescriptor) : void
      {
         trace("IC:setPropsDescriptor::",param1);
         this._propsDescriptor = param1;
      }
      
      public function setModifiersIcons(param1:IconContainer) : void
      {
         this._modifiersIconContainer = param1;
      }
      
      protected function updateData() : void
      {
         var _loc1_:int = 0;
         var _loc2_:Array = null;
         var _loc3_:Array = null;
         var _loc4_:uint = 0;
         var _loc5_:uint = 0;
         var _loc6_:Icon = null;
         var _loc7_:String = null;
         var _loc8_:Object = null;
         var _loc9_:Object = null;
         var _loc10_:Object = null;
         var _loc11_:String = null;
         var _loc12_:String = null;
         var _loc13_:Number = NaN;
         var _loc14_:String = null;
         this.labels.visible = false;
         this.background2.visible = false;
         this.btn_context4.visible = false;
         this.btn_cancel.visible = false;
         this.btn_close.visible = false;
         this.btnClose.visible = false;
         this.item_stepper.visible = false;
         this.label_cost.visible = false;
         this.textField2.visible = false;
         this.textField.text = this._data ? this._data.name : "";
         this.textField2.text = LocalizationData.getName("slot_control_label");
         this.item_stepper.visible = false;
         this.isShopItems = this._data.canBuy != undefined;
         if(this._data.cost == undefined)
         {
            this._data.cost = 0;
         }
         this.isQuickSlot = this._data.source == "paperdoll" && this._data.slotId > 12;
         this.isStack = this._data.is_stack;
         this._cost = this.isShopItems || this.isQuickSlot ? Number(this._data.cost) : this._data.cost / 2;
         this._step = this._data.clip_size == undefined || this._data.clip_size == 0 ? 1 : int(this._data.clip_size);
         if(this._data.item_description != undefined)
         {
            this.descrField.text = "";
         }
         else
         {
            this.descrField.text = "";
         }
         if(this._data.condition_or_stack == undefined)
         {
            this._data.condition_or_stack = 0;
         }
         if(this._data.clip_size == undefined)
         {
            this._data.clip_size = 0;
         }
         if(this._data.clips_in_bag == undefined)
         {
            this._data.clips_in_bag = 0;
         }
         this.btn_show_r.enabled = !this.isShopItems;
         this.btn_show_l.enabled = !this.isShopItems || this.isShopItems && Boolean(this._data.canBuy);
         this.btn_context2.enabled = false;
         this.btn_context1.label = this.isShopItems ? LocalizationData.getName("buy") : LocalizationData.getName("sell");
         this.btn_context2.label = LocalizationData.getName("fix");
         this.btn_context4.label = LocalizationData.getName("refill_ammo_btn");
         this.btn_context1.data = {"name":this.btn_context1.label + " " + Util.styledChar(this._data.name,"yellow")};
         this.btn_context2.data = {"name":this.btn_context2.label};
         this.btn_context3.data = {"name":Util.styledChar("0/0","yellow") + " " + this.btn_context3.label};
         if(this._data)
         {
            trace("updateItemCArdData:",this.isQuickSlot,this.isShopItems,this._data.item_description,this._data.name,this._data.is_stack);
         }
         this.btn_close.enabled = false;
         if(this.weaponIcon)
         {
            this.weaponIcon.visible = this._data.is_weapon;
            this.weaponIcon.gotoAndStop(this._data.one_handed == true ? 1 : 2);
         }
         if(!this._data || this._data.name == undefined)
         {
            this.modificatorsBackground.visible = false;
            this.modificatorList.visible = false;
         }
         else if(Boolean(!this.isStack) && Boolean(this._data.modifiers) && this._data.modifiers.length > 0)
         {
            this.modificatorList.columnWidth = 43;
            _loc2_ = this._data.modifiers != undefined ? this._data.modifiers : [];
            _loc3_ = [];
            _loc4_ = 0;
            while(_loc4_ < _loc2_.length)
            {
               _loc6_ = this._modifiersIconContainer.getIcon(_loc2_[_loc4_].icon);
               _loc3_.push({
                  "name":_loc2_[_loc4_].name,
                  "props":_loc2_[_loc4_].props,
                  "icon":_loc6_,
                  "state":_loc2_[_loc4_].state
               });
               _loc4_++;
            }
            _loc5_ = 0;
            while(_loc5_ < _loc3_.length)
            {
               _loc7_ = "";
               _loc8_ = _loc3_[_loc5_].props;
               trace("props::",_loc7_,_loc8_,this._propsDescriptor);
               for each(_loc9_ in _loc8_)
               {
                  _loc10_ = this._propsDescriptor.getPropertyDescription(_loc9_.prop_id);
                  if(_loc10_)
                  {
                     if(_loc10_.postfix == undefined)
                     {
                        _loc10_.postfix = "";
                     }
                     _loc11_ = _loc10_.modifier_type == 0 ? _loc10_.postfix : "%";
                     _loc12_ = _loc9_.prop_value >= 0 ? "+" : "";
                     if(_loc10_.modifier_type == undefined)
                     {
                        _loc10_.modifier_type = 2;
                        _loc10_.modifier_type = _loc9_.modifier_type;
                     }
                     if(_loc10_.modifier_type == 2)
                     {
                        throw Error("modifier_type at modifier " + _loc3_[_loc5_].name + " for prop_id " + _loc9_.prop_id + " is invalid");
                     }
                     trace("propValue::",_loc10_.direction,_loc9_.direction);
                     _loc13_ = _loc10_.modifier_type == 0 ? Number(_loc9_.prop_value) : _loc9_.prop_value * 100;
                     _loc14_ = _loc10_.direction == 0 && _loc9_.prop_value < 0 || _loc10_.direction == 1 && _loc9_.prop_value > 0 ? "green" : "red";
                     _loc7_ += _loc10_.prop_name + ": " + Util.styledChar(_loc12_ + _loc13_ + _loc11_,_loc14_) + "\n";
                  }
               }
               _loc3_[_loc5_].name = _loc7_;
               _loc5_++;
            }
            this.modificatorsBackground.visible = true;
            this.modificatorList.visible = true;
            this.modificatorList.dataProvider = new DataProvider(_loc3_);
            this.modificatorList.width = _loc3_.length * this.modificatorList.columnWidth + 2;
            this.modificatorsBackground.width = this.modificatorList.width + 10;
            this.modificatorList.validateNow();
         }
         else
         {
            this.modificatorsBackground.visible = false;
            this.modificatorList.visible = false;
         }
         if(!this._data || this._data.name == undefined)
         {
            this.btnClose2.visible = false;
            this.btnClose.visible = false;
            this.btn_close.visible = false;
            this.labels.visible = false;
            this.btn_cancel.visible = false;
            this.btn_show_l.visible = false;
            this.btn_show_r.visible = false;
            this.textField2.visible = false;
            this.background2.visible = false;
            this.item_compare.visible = false;
            this.slot_selector.visible = false;
            this.item_stepper.visible = false;
            this.option_stepper.visible = false;
            this.btn_context4.visible = false;
            this.btn_context3.visible = false;
            this.btn_context1.visible = false;
            this.btn_context2.visible = false;
            this.slot_selector.mouseEnabled = false;
            this.label_cost.visible = false;
            this.background.visible = false;
            mouseEnabled = false;
         }
         else if(this.isStack && !this.isQuickSlot)
         {
            this.btnClose2.visible = true;
            this.btnClose.visible = false;
            this.btn_close.visible = false;
            this.labels.visible = false;
            this.btn_cancel.visible = false;
            this.btn_show_l.visible = true;
            this.btn_show_r.visible = true;
            this.textField2.visible = false;
            this.background2.visible = false;
            this.item_compare.visible = true;
            this.slot_selector.visible = false;
            this.item_stepper.visible = false;
            this.option_stepper.visible = false;
            this.btn_context4.visible = false;
            this.btn_context3.visible = false;
            this.btn_context1.visible = false;
            this.btn_context2.visible = false;
            this.slot_selector.mouseEnabled = true;
            this.label_cost.visible = false;
            this.background.visible = true;
            mouseEnabled = true;
         }
         else if(this.isQuickSlot)
         {
            this.btnClose2.visible = true;
            this.btnClose.visible = true;
            this.btn_close.visible = false;
            this.labels.visible = true;
            this.btn_cancel.visible = true;
            this.btn_show_l.visible = true;
            this.btn_show_r.visible = true;
            this.textField2.visible = true;
            this.background2.visible = true;
            this.item_compare.visible = true;
            this.slot_selector.visible = false;
            this.item_stepper.visible = true;
            this.option_stepper.visible = false;
            this.btn_context4.visible = true;
            this.btn_context3.visible = false;
            this.btn_context1.visible = false;
            this.btn_context2.visible = false;
            this.slot_selector.mouseEnabled = true;
            this.label_cost.visible = true;
            this.background.visible = true;
            mouseEnabled = true;
         }
         else
         {
            this.btnClose2.visible = true;
            this.btnClose.visible = false;
            this.btn_close.visible = false;
            this.labels.visible = false;
            this.btn_cancel.visible = false;
            this.btn_show_l.visible = false;
            this.btn_show_r.visible = false;
            this.btn_context4.visible = false;
            this.textField2.visible = false;
            this.background2.visible = false;
            this.item_compare.visible = true;
            this.slot_selector.visible = false;
            this.btn_context1.visible = true;
            this.btn_context3.visible = this.btn_context1.visible == true && this.isShopItems == false;
            this.btn_context2.visible = this._data.is_stack == false && this.isShopItems == false;
            this.option_stepper.visible = false;
            this.slot_selector.mouseEnabled = false;
            this.label_cost.visible = false;
            this.background.visible = true;
            mouseEnabled = true;
         }
         this.labels.visible = false;
         this.background2.visible = false;
         this.btn_context4.visible = false;
         this.btn_cancel.visible = false;
         this.btn_close.visible = false;
         this.btnClose.visible = false;
         this.item_stepper.visible = false;
         this.label_cost.visible = false;
         this.textField2.visible = false;
         this.updateLayout();
         if(this.isShopItems)
         {
            _loc1_ = this._data.cost < 1 ? int(Math.min(Math.max(0,int((InventoryList.MAX_FREE_ITEMS_COUNT - this._data.condition_or_stack) / this._step)),100)) : int(PlayerInfo.genericMoney / this._data.cost);
         }
         else
         {
            _loc1_ = Math.min(100 * this._step,this._data.is_stack ? Number(this._data.condition_or_stack) : 1);
         }
         trace("updateItemCount::",this._data.name,this._cost,"isShopItems",this._data.clip_size,this._step,this.isShopItems,_loc1_,this._data.cost,this._data.condition_or_stack,this._step,this._data.is_stack);
         if(this._data.cost != undefined && this._data.sell == undefined)
         {
            this.option_stepper.stepSize = this._step == 0 ? 1 : this._step;
            this.option_stepper.maximum = _loc1_;
         }
         this.option_stepper.value = 0;
         this.btn_context1.buyState = this.isShopItems;
         this.btn_context1.value = int(this._cost);
         this.btn_context1.validateNow();
         this.btn_context2.progress = 1;
         this.btn_context3.enabled = false;
         this.btn_context2.progressLabel = "100%";
         this.btn_context3.progressLabel = "0/0";
         this.btn_context3.label = LocalizationData.getName("slots");
         if(this.isQuickSlot || this.isStack)
         {
            this.slotUpdate(this._data);
            this.checkButtonEnabled2();
            this.checkButtonEnabled();
         }
         else
         {
            this.checkButtonEnabled();
         }
      }
   }
}


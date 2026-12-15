package survarium.ammo
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.geom.Point;
   import flash.text.TextField;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.Label;
   import scaleform.clik.controls.NumericStepper;
   import scaleform.clik.controls.ToolTip;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.IndexEvent;
   import scaleform.clik.events.ListEvent;
   import scaleform.clik.events.SliderEvent;
   import scaleform.gfx.FocusManager;
   import survarium.controls.GangShop;
   import survarium.controls.InventoryList;
   import survarium.controls.PlayerInfo;
   import survarium.data.LocalizationData;
   import survarium.paperdoll.PaperDollSlot;
   
   public class AmmoShareElement extends UIComponent
   {
      
      public var id:int = 0;
      
      public var index:uint = 0;
      
      public var pair:uint = 0;
      
      public var group:uint = 0;
      
      public var updated:Boolean = false;
      
      public var available:uint = 0;
      
      public var weaponSlot:PaperDollSlot;
      
      public var slider:AmmoSlider;
      
      public var textField:TextField;
      
      public var btnBuy:Button;
      
      public var no_ammo:MovieClip;
      
      public var stepper_backpack:NumericStepper;
      
      public var stepper_storage:NumericStepper;
      
      public var upBtn:Button;
      
      public var btnAutoBuy:Button;
      
      public var itemsList:ItemsSelector;
      
      public var label_cost:Label;
      
      public var panel_columns:MovieClip;
      
      public var background_tx:TextField;
      
      public var lock:Sprite;
      
      public var textFieldLock:TextField;
      
      public var textFieldLock2:TextField;
      
      public var lock_mc:Sprite;
      
      public var hintButton:ToolTip;
      
      protected var _ignoreChange:Boolean = false;
      
      protected var _item_price:uint = 0;
      
      protected var _maxWeight:Number = 0;
      
      protected var _max:int = 0;
      
      protected var _data:Object;
      
      protected var _owner:Sprite;
      
      protected var _topTarget:AmmoShareElement;
      
      public function AmmoShareElement()
      {
         super();
         this.no_ammo.gotoAndStop(1);
         this.lock_mc.visible = false;
         this.upBtn.visible = this.weaponSlot.visible = this.no_ammo.visible = false;
         this.label_cost.visible = this.stepper_storage.visible = this.stepper_backpack.visible = this.slider.visible = this.panel_columns.visible = false;
      }
      
      override public function set x(param1:Number) : void
      {
         super.x = int(param1 * MainScene.scaleFactor) / MainScene.scaleFactor;
      }
      
      public function set owner(param1:Sprite) : void
      {
         this._owner = param1;
      }
      
      public function set topTarget(param1:AmmoShareElement) : void
      {
         this._topTarget = param1;
      }
      
      public function get topTarget() : AmmoShareElement
      {
         return this._topTarget;
      }
      
      public function setData(param1:Object = null, param2:Boolean = false) : void
      {
         gotoAndStop(2);
         this.label_cost.visible = this.stepper_storage.visible = this.stepper_backpack.visible = this.slider.visible = this.panel_columns.visible = true;
         this.weaponSlot.visible = this.no_ammo.visible = true;
         var _loc3_:Object = {
            "name":param1.name,
            "dictId":param1.dictId,
            "category":param1.category,
            "itemId":param1.itemId,
            "slotId":param1.slotId,
            "icon":param1.icon.clone(),
            "dragIcon":param1.icon.clone(),
            "is_stack":param1.is_stack,
            "condition_or_stack":param1.condition_or_stack,
            "start_stack":param1.start_stack,
            "properties":param1.properties,
            "clip_size":param1.clip_size,
            "weight":param1.weight,
            "slot":param1.slot,
            "weapon_target":param1.weapon_target,
            "cost":param1.cost,
            "dragEnabled":param1.dragEnabled,
            "clips_in_bag":param1.clips_in_bag,
            "canBuy":param1.canBuy
         };
         this.textField.text = _loc3_.name;
         this.btnAutoBuy.enabled = true;
         this.btnAutoBuy.selected = param1.auto_buy;
         if(this.group != AmmoShareLite.GROUP_ITEMS)
         {
            this.no_ammo.visible = false;
         }
         else
         {
            this.no_ammo.gotoAndStop(2);
         }
         this.slider.shiftInterval = 6;
         this.slider.renderer = "ItemRoundCell";
         this.slider.alpha = 1;
         this.slider.enabled = true;
         this._data = _loc3_;
         this.weaponSlot.data = this._data;
         this.slider.removeEventListener(SliderEvent.VALUE_CHANGE,this.onElementSlider);
         this._max = int(int(this.available * this._data.clips_in_bag) * this._data.clip_size);
         if(!this._data.canBuy)
         {
            this._max = Math.min(this._max,int(int(this._data.condition_or_stack / this._data.clip_size) * this._data.clip_size));
         }
         trace("aseMAX::",this._max,this.available,this._data.clips_in_bag,this._data.clip_size);
         if(!this._max)
         {
            trace("NO AmmoElement::",this.index,this._max,this.available,this._data.clip_size,this._data.weight,this._data.clips_in_bag);
         }
         focusable = true;
         this._item_price = GangShop.getInstance().getItemPrice(this._data.dictId);
         trace("setAmmoData::",PlayerInfo.genericMoney,"|",this._item_price,int(PlayerInfo.genericMoney / this._item_price));
         this._ignoreChange = true;
         this.stepper_storage.minimum = this._data.condition_or_stack;
         this.stepper_storage.maximum = this._item_price == 0 ? InventoryList.MAX_FREE_ITEMS_COUNT : uint.MAX_VALUE;
         this.stepper_storage.stepSize = this._data.clip_size;
         this.stepper_backpack.minimum = 0;
         this.stepper_backpack.maximum = this._max;
         this.stepper_backpack.stepSize = this._data.clip_size;
         this.stepper_backpack.invalidateData();
         var _loc4_:Boolean = !(param1.canBuy != undefined && param1.canBuy == false && this._data.condition_or_stack == 0);
         this.stepper_backpack.enabled = _loc4_;
         this.stepper_storage.enabled = _loc4_;
         this.stepper_backpack.focusable = _loc4_;
         this.stepper_storage.focusable = _loc4_;
         this.stepper_storage.mouseEnabled = _loc4_;
         this.stepper_backpack.mouseEnabled = _loc4_;
         this.stepper_storage.mouseChildren = _loc4_;
         this.stepper_backpack.mouseChildren = _loc4_;
         this.slider.enabled = _loc4_;
         this.slider.minimum = 0;
         this.slider.maximum = this._max;
         this.slider.aviable = Math.min(this.clips(this._data.condition_or_stack),this._max);
         this.slider.total = this._max;
         this.slider.minimum_storage = this._data.condition_or_stack;
         if(this.slider.value_storage != this._data.condition_or_stack)
         {
            this.slider.value_storage = this._data.condition_or_stack;
         }
         this.slider.maxSize = this.available;
         this.slider.snapInterval = this._data.clip_size;
         this.stepper_storage.alpha = 1;
         this.stepper_backpack.alpha = 1;
         trace("AmmoElement_set_data::",this.index,this._max,"enabled:",_loc4_,"start:",this._data.start_stack,"curent:",this.slider.value,this.available,this._data.name,"value:",this.slider.value,"avi:",this.slider.aviable,this._data.condition_or_stack,this._data.clips_in_bag,"total:",this.slider.total,this.group,this.slider.value_storage,"new",param2);
         if(param2)
         {
            trace("set_slider_value:",this.index,this._data.start_stack,this.group);
            this.slider.value = this._data.start_stack;
         }
         this.upBtn.enabled = this._data.condition_or_stack > 0;
         this.updateText();
         this.updateSteppers();
         this._ignoreChange = false;
         if(!_loc4_)
         {
            this.lock_mc.visible = true;
            this.textFieldLock2.text = param1.lock_text2;
            this.lock.visible = true;
            if(this.hintButton)
            {
               this.hintButton.visible = this.lock.visible;
               this.hintButton.tipData = {"name":LocalizationData.getName(param1.lock_text) + " \"" + this.styledChar(param1.lock_text2,"yellow") + "\""};
            }
            this.lock_mc.y = this.slider.y + 4;
            this.lock_mc.x = this.slider.x + 3;
            this.textFieldLock2.y = this.lock_mc.y - 5;
            this.textFieldLock2.x = this.lock_mc.x + 12;
            if(this.hintButton)
            {
               this.hintButton.y = this.lock_mc.x - 4;
               this.hintButton.y = this.lock_mc.y - 3;
            }
         }
         else
         {
            if(this.hintButton)
            {
               this.hintButton.visible = false;
            }
            this.textFieldLock.text = "";
            this.textFieldLock2.text = "";
            this.lock.visible = false;
            this.lock_mc.visible = false;
         }
         this.slider.addEventListener(SliderEvent.VALUE_CHANGE,this.onElementSlider);
      }
      
      protected function styledChar(param1:String, param2:String) : String
      {
         return "<" + param2 + ">" + param1 + "</" + param2 + ">";
      }
      
      public function ignoreChange() : void
      {
         this._ignoreChange = true;
      }
      
      public function getData() : Object
      {
         return this._data;
      }
      
      public function update(param1:Object = null, param2:Boolean = false) : void
      {
         var _loc3_:int = this.slider.value;
         this.setData(param1);
         this._ignoreChange = true;
         if(this.slider.value != _loc3_ && (param2 || _loc3_ <= param1.start_stack))
         {
            this.slider.value = _loc3_;
         }
         this._ignoreChange = false;
      }
      
      public function disable() : void
      {
         this.slider.aviable = 0;
         this.slider.total = 0;
         if(this._data)
         {
            this.no_ammo.visible = true;
         }
         this._data = null;
         this.textField.text = "";
         focusable = false;
         this.slider.minimum = 0;
         this.slider.maximum = 0;
         this.slider.value = 0;
         this.slider.value_storage = 0;
         this.slider.minimum_storage = 0;
         this.slider.enabled = false;
         this.slider.snapInterval = 0;
         this.stepper_backpack.textField.text = "";
         this.stepper_storage.textField.text = "";
         this.weaponSlot.data = null;
         this.slider.alpha = 0.5;
         this.stepper_storage.alpha = 0.2;
         this.stepper_backpack.alpha = 0.2;
         this.stepper_storage.minimum = 0;
         this.stepper_storage.value = 0;
         this.stepper_backpack.value = 0;
         this.stepper_backpack.mouseEnabled = false;
         this.stepper_storage.mouseEnabled = false;
         this.stepper_backpack.enabled = false;
         this.stepper_storage.enabled = false;
         this.stepper_backpack.focusable = false;
         this.stepper_storage.focusable = false;
         this.btnAutoBuy.selected = false;
         this.btnAutoBuy.enabled = false;
         this.no_ammo.gotoAndStop(1);
         this.lock_mc.visible = false;
      }
      
      public function clear() : void
      {
         this.updated = false;
         this._topTarget = null;
         this.itemsList = null;
      }
      
      public function setItemsRenderer(param1:ItemsSelector) : void
      {
         this.itemsList = param1;
      }
      
      public function addListListeners() : void
      {
         if(this.itemsList)
         {
            this.itemsList.addEventListener(ListEvent.ITEM_CLICK,this.selectNewAmmo);
            this.itemsList.addEventListener(ListEvent.ITEM_DOUBLE_CLICK,this.selectNewAmmo);
            this.itemsList.addEventListener(Event.REMOVED_FROM_STAGE,this.hideList);
         }
      }
      
      public function getWeight() : Number
      {
         if(!this.weaponSlot.data || !this.slider.value)
         {
            return 0;
         }
         return this.weaponSlot.data.weight * this.slider.value / this.slider.snapInterval;
      }
      
      public function getCount() : uint
      {
         if(!this._data)
         {
            return 0;
         }
         return uint(Math.ceil(this.slider.value / this._data.clip_size / this._data.clips_in_bag));
      }
      
      public function setCount(param1:uint, param2:Boolean = true) : void
      {
         if(!this._data)
         {
            return;
         }
         var _loc3_:Number = int((this.available - param1) * this._data.clips_in_bag) * this._data.weight;
         var _loc4_:int = Math.max(int(_loc3_ / this._data.weight) * this._data.clip_size,0);
         this.slider.aviable = Math.min(this.clips(this._data.condition_or_stack),_loc4_);
         var _loc5_:int = this.clips(Math.max(this.slider.aviable,_loc4_));
         if(this.slider.total != _loc5_)
         {
            this.slider.total = _loc5_;
         }
         if(param2)
         {
            if(this.slider.total < this.slider.value)
            {
               trace("updateSliderFromFriend",param1);
               this.slider.value = this.slider.total;
            }
         }
      }
      
      public function get_required_price() : uint
      {
         if(!this._data)
         {
            return 0;
         }
         var _loc1_:Number = Math.max(0,(this.slider.value_storage - this._data.condition_or_stack) / this.slider.snapInterval);
         this.label_cost.text = String(_loc1_ * this._item_price);
         return _loc1_ * this._item_price;
      }
      
      public function selectNewAmmo(param1:ListEvent) : void
      {
         var _loc2_:AmmoShareLite = this._owner as AmmoShareLite;
         if(!param1.itemData)
         {
            this.disable();
            this.updated = true;
            _loc2_.reflow(this);
            dispatchEvent(new Event(Event.CHANGE));
            return;
         }
         this.slider.removeEventListener(SliderEvent.VALUE_CHANGE,this.onElementSlider);
         this.hideList();
         this.updated = true;
         if(param1.itemData)
         {
            this.setData(param1.itemData,true);
         }
         this.updateText();
         this.slider.addEventListener(SliderEvent.VALUE_CHANGE,this.onElementSlider);
         _loc2_.reflow(this);
         dispatchEvent(new Event(Event.CHANGE));
      }
      
      public function updateStorage() : void
      {
         if(!this._data)
         {
            return;
         }
         if(this._item_price)
         {
            if(!this._data.canBuy)
            {
               this.stepper_storage.maximum = this._data.condition_or_stack - this.slider.value;
            }
            else
            {
               this.stepper_storage.maximum = this._data.condition_or_stack - this.slider.value + this._data.clip_size * int((PlayerInfo.genericMoney - (this._owner as AmmoShareLite).getCost(this)) / this._item_price);
            }
         }
         else
         {
            this.stepper_storage.maximum = InventoryList.MAX_FREE_ITEMS_COUNT - this.stepper_backpack.value;
         }
         this.stepper_storage.invalidateData();
      }
      
      override protected function configUI() : void
      {
         if(this.hintButton)
         {
            this.hintButton.tooltipRendererName = "SrvProfileTipRendererStyled";
         }
         this.btnAutoBuy.tipData = {"name":LocalizationData.getName("auto_button_hint")};
         this.upBtn.tipData = {"name":LocalizationData.getName("change_order")};
         this.upBtn.addEventListener(ButtonEvent.CLICK,this.onUpBtn);
         this.btnAutoBuy.addEventListener(ButtonEvent.CLICK,this.onAutoBuyBtnClicked);
         this.stepper_backpack.addEventListener(IndexEvent.INDEX_CHANGE,this.stepperChange);
         this.stepper_storage.addEventListener(IndexEvent.INDEX_CHANGE,this.stepperChange);
         this.slider.addEventListener(SliderEvent.VALUE_CHANGE,this.updateText);
         this.slider.addEventListener(SliderEvent.VALUE_CHANGE,this.onElementSlider);
         this.weaponSlot.dragEnabled = false;
         this.hideList();
         this.weaponSlot.addEventListener(MouseEvent.CLICK,this.showAmmoList);
         this.weaponSlot.addEventListener(MouseEvent.MOUSE_OVER,this.fn_over,false,0,true);
         this.weaponSlot.addEventListener(MouseEvent.MOUSE_OUT,this.fn_out,false,0,true);
         if(this.background_tx)
         {
            this.background_tx.text = LocalizationData.getName("ammo_label");
         }
         this.lock.mouseEnabled = this.textFieldLock2.mouseEnabled = this.textFieldLock.mouseEnabled = false;
      }
      
      protected function onAutoBuyBtnClicked(param1:ButtonEvent) : void
      {
         dispatchEvent(new Event(Event.CHANGE));
      }
      
      protected function stepperChange(param1:Event) : void
      {
         if(param1.target == this.stepper_backpack)
         {
            this.slider.value = param1.target.value;
         }
         else if(param1.target == this.stepper_storage)
         {
            this.slider.value_storage = param1.target.value + this.slider.value;
         }
      }
      
      protected function hideList(param1:Event = null) : void
      {
         if(this.itemsList)
         {
            this.itemsList.closePopup();
            this.itemsList.removeEventListener(ListEvent.ITEM_DOUBLE_CLICK,this.selectNewAmmo);
            this.itemsList.removeEventListener(Event.REMOVED_FROM_STAGE,this.hideList);
            this.itemsList.removeEventListener(ListEvent.ITEM_CLICK,this.selectNewAmmo);
         }
         if(stage)
         {
            stage.removeEventListener(MouseEvent.CLICK,this.onStageClick);
         }
      }
      
      protected function fn_over(param1:Event) : void
      {
         this.no_ammo.mc_border.visible = true;
      }
      
      protected function fn_out(param1:Event) : void
      {
         this.no_ammo.mc_border.visible = false;
      }
      
      protected function onUpBtn(param1:ButtonEvent) : void
      {
         var _loc2_:int = 0;
         var _loc3_:int = 0;
         var _loc4_:AmmoShareElement = null;
         if(this._topTarget)
         {
            _loc2_ = int(this.index);
            _loc3_ = y;
            _loc4_ = this._topTarget;
            this.index = this._topTarget.index;
            y = this._topTarget.y;
            this._topTarget.index = _loc2_;
            this._topTarget.y = _loc3_;
            this.topTarget = this._topTarget.topTarget;
            _loc4_.topTarget = this;
            this.updated = true;
            _loc4_.updated = true;
            dispatchEvent(new Event(Event.CHANGE));
         }
      }
      
      protected function onElementSlider(param1:SliderEvent) : void
      {
         var _loc2_:AmmoShareLite = null;
         if(!focusable)
         {
            return;
         }
         if(this._owner is AmmoShareLite)
         {
            _loc2_ = this._owner as AmmoShareLite;
            _loc2_.reflow(this);
            if(this._ignoreChange && this.get_required_price() == 0)
            {
               return;
            }
            this.updated = true;
            dispatchEvent(new Event(Event.CHANGE));
         }
      }
      
      protected function onStageClick(param1:MouseEvent) : void
      {
         if(!parent || !stage)
         {
            return;
         }
         if(Boolean(this.itemsList) && Boolean(stage.focus) && (stage.focus === this.itemsList || this.itemsList.contains(stage.focus)))
         {
            return;
         }
         if(param1)
         {
            param1.stopImmediatePropagation();
         }
         this.hideList();
      }
      
      protected function showAmmoList(param1:MouseEvent) : void
      {
         if(!this.itemsList)
         {
            return;
         }
         this.itemsList.visible = true;
         if(param1)
         {
            param1.stopImmediatePropagation();
         }
         if(stage)
         {
            this.itemsList.show();
            stage.focus = this.itemsList;
            FocusManager.setModalClip(this.itemsList);
         }
         this.addListListeners();
         var _loc2_:Array = (this._owner as AmmoShareLite).getAmmoList(this.pair);
         this.itemsList.setData(_loc2_);
         var _loc3_:Point = localToGlobal(new Point(x,y));
         this.itemsList.x = _loc3_.x + 90;
         this.itemsList.y = _loc3_.y - 60;
      }
      
      protected function updateText(param1:SliderEvent = null) : void
      {
         if(!this._data)
         {
            return;
         }
         this.updateStorage();
         this.updateSteppers();
      }
      
      protected function clips(param1:Number) : int
      {
         return int(param1 / this._data.clip_size) * this._data.clip_size;
      }
      
      protected function updateSteppers() : void
      {
         this.stepper_backpack.value = this.slider.value;
         this.stepper_storage.minimum = this._data.condition_or_stack - this.slider.value;
         this.stepper_storage.value = this.slider.value_storage - this.slider.value;
      }
   }
}


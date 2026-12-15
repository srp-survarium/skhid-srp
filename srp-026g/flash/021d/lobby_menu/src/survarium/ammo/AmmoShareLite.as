package survarium.ammo
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.ListEvent;
   import scaleform.clik.events.SliderEvent;
   import survarium.controls.ItemCard;
   import survarium.controls.PlayerInfo;
   import survarium.controls.PlayerProfile;
   import survarium.controls.ScrollContent;
   import survarium.core.Icon;
   
   public class AmmoShareLite extends UIComponent
   {
      
      protected static var _id:AmmoShareLite;
      
      protected static var _itemCard:ItemCard;
      
      public static const GROUP_AMMO:uint = 1;
      
      public static const GROUP_ITEMS:uint = 2;
      
      public static const PAIR_AMMO1:uint = 1;
      
      public static const PAIR_AMMO2:uint = 2;
      
      public static const PAIR_ITEMS:uint = 3;
      
      public var itemsList:MovieClip = new MovieClip();
      
      public var updateFunction:Function;
      
      public var tx_weigth:TextField;
      
      public var tx_cost:TextField;
      
      public var activeIndex:int = 0;
      
      public var aviableWeight:Number = 0;
      
      protected var _autoBuyCheckBox:Button;
      
      protected var _softUpdate:Boolean = false;
      
      protected var _slotsN:int = 0;
      
      protected var _ammo_indexes:Array = [8,9,11,12,19,20,21,22];
      
      protected var _ammoList:Array;
      
      protected var _profileID:uint;
      
      protected var _data:Array;
      
      protected var _isShared:Boolean = false;
      
      protected var _relocateArray:Array;
      
      protected var _isReflow:Boolean = false;
      
      protected var _tempAmmoLst:Array = new Array();
      
      protected var _elemetns:Array = new Array();
      
      protected var _elemetns_items:Array = new Array();
      
      protected var _ammoBags:uint = 0;
      
      protected var _pocketSize:uint = 0;
      
      protected var _targetElement:AmmoShareElement;
      
      protected var _items_container:ScrollContent = new ScrollContent();
      
      protected var _min_slot_1:uint;
      
      protected var _min_slot_2:uint;
      
      protected var _btn_yes:Button;
      
      protected var _btn_cancel:Button;
      
      protected var _totalPrice:uint = 0;
      
      protected var _unsetted_slot:int = 0;
      
      public function AmmoShareLite()
      {
         super();
         _id = this;
         addEventListener(Event.ENTER_FRAME,this.config);
      }
      
      public static function getInstance() : AmmoShareLite
      {
         if(!_id)
         {
            new AmmoShareLite();
         }
         return _id;
      }
      
      public static function setItemCard(param1:ItemCard) : void
      {
         _itemCard = param1;
         _itemCard.addEventListener(Event.COMPLETE,getInstance().acceptItemCard);
      }
      
      public function set autoBuyCheckBox(param1:Button) : void
      {
         this._autoBuyCheckBox = param1;
         this._autoBuyCheckBox.addEventListener(ButtonEvent.CLICK,this.updateAutoBuy);
      }
      
      public function get autoBuyCheckBox() : Button
      {
         return this._autoBuyCheckBox;
      }
      
      public function set acceptButton(param1:Button) : void
      {
         this._btn_yes = param1;
         this._btn_yes.enabled = false;
         this._btn_yes.addEventListener(ButtonEvent.CLICK,this.setAmmo,false,0,true);
      }
      
      public function set cancelButton(param1:Button) : void
      {
         this._btn_cancel = param1;
         this._btn_cancel.enabled = false;
         this._btn_cancel.addEventListener(ButtonEvent.CLICK,this.cancel,false,0,true);
      }
      
      public function set ammoBags(param1:uint) : void
      {
         this._ammoBags = param1;
      }
      
      public function set pocketSize(param1:uint) : void
      {
         this._pocketSize = param1;
      }
      
      public function getItemsList() : ItemsSelector
      {
         return null;
      }
      
      public function updateElement(param1:Object) : void
      {
         var _loc5_:AmmoShareElement = null;
         var _loc2_:Object = null;
         var _loc3_:int = 0;
         while(_loc3_ < this._ammoList.length)
         {
            if(this._ammoList[_loc3_].id == param1.id)
            {
               _loc2_ = this._ammoList[_loc3_];
               break;
            }
            _loc3_++;
         }
         if(!_loc2_)
         {
            return;
         }
         var _loc4_:int = 0;
         while(_loc4_ < this._elemetns.length)
         {
            _loc5_ = this._elemetns[_loc4_];
            if(_loc5_.index == param1.targetSlot)
            {
               _loc2_.slot = param1.targetSlot;
               _loc2_.start_stack = param1.count;
               _loc5_.setData(_loc2_,true);
               this.setAmmo();
               break;
            }
            _loc4_++;
         }
      }
      
      protected function acceptItemCard(param1:Event = null) : void
      {
         var _loc4_:AmmoShareElement = null;
         var _loc5_:Object = null;
         var _loc6_:uint = 0;
         var _loc7_:uint = 0;
         var _loc8_:uint = 0;
         var _loc9_:uint = 0;
         var _loc10_:uint = 0;
         var _loc11_:uint = 0;
         var _loc12_:uint = 0;
         trace("acceptItemCardTotal::",_itemCard,_itemCard ? _itemCard.item_stepper : "mk",this._elemetns);
         this._relocateArray = new Array();
         var _loc2_:Object = _itemCard.item_stepper.getData();
         var _loc3_:int = 0;
         while(_loc3_ < this._elemetns.length)
         {
            _loc4_ = this._elemetns[_loc3_];
            _loc4_.updated = false;
            _loc5_ = _loc4_.getData();
            _loc6_ = this._profileID;
            _loc7_ = 100;
            trace("setForward:;",_loc3_,_loc4_.index,_itemCard.item_stepper.index,_loc2_);
            if(Boolean(_loc5_) || Boolean(_loc4_.index == _itemCard.item_stepper.index) && Boolean(_loc2_))
            {
               _loc10_ = _loc4_.index;
               trace("acceptItemCard",_loc4_.index,_itemCard.item_stepper.index,_loc8_,_loc9_);
               if(_loc4_.index == _itemCard.item_stepper.index)
               {
                  _loc8_ = _itemCard.item_stepper.getData().itemId == -1 ? 0 : uint(_itemCard.item_stepper.getData().itemId);
                  _loc9_ = uint(_itemCard.item_stepper.getData().dictId);
                  _loc12_ = _itemCard.item_stepper.stepper_backpack.value;
                  _loc11_ = _itemCard.item_stepper.stepper_storage.value + _loc12_;
                  trace("prepare relocate2:",_loc2_.name,"id-did",_loc8_,_loc9_,_loc11_,_loc12_);
                  this._relocateArray.push({
                     "profile":_loc6_,
                     "id":_loc8_,
                     "dict_id":_loc9_,
                     "targetSlot":_loc10_,
                     "count":_loc12_,
                     "sourceSlot":_loc7_,
                     "count_in_inventory":_loc11_,
                     "auto_buy":this.autoBuyCheckBox.selected
                  });
               }
               else if(_loc5_)
               {
                  _loc8_ = _loc5_.itemId == -1 ? 0 : uint(_loc5_.itemId);
                  _loc9_ = uint(_loc5_.dictId);
                  _loc11_ = uint(_loc5_.condition_or_stack);
                  _loc12_ = uint(_loc5_.start_stack);
                  trace("prepare relocate:",_loc4_.name,"target:",_loc10_,"count:",_loc12_,_loc11_);
                  if(_loc11_)
                  {
                     this._relocateArray.push({
                        "profile":_loc6_,
                        "id":_loc8_,
                        "dict_id":_loc9_,
                        "targetSlot":_loc10_,
                        "count":_loc12_,
                        "sourceSlot":_loc7_,
                        "count_in_inventory":_loc11_,
                        "auto_buy":this.autoBuyCheckBox.selected
                     });
                  }
               }
            }
            _loc3_++;
         }
         trace("ASL::apply_profile_items");
         ExternalInterface.call("apply_profile_items",this._relocateArray);
      }
      
      public function closePopup() : void
      {
         this.prepare_new_data();
      }
      
      public function setProfileId(param1:int) : void
      {
         this._profileID = param1;
      }
      
      public function setMinimumAmmo(param1:uint, param2:uint) : void
      {
         this._min_slot_1 = param1;
         this._min_slot_2 = param2;
      }
      
      public function setSlots(param1:int = 0, param2:uint = 0) : void
      {
         this._slotsN = param1;
      }
      
      public function setShared(param1:Boolean) : void
      {
         this._isShared = param1;
      }
      
      public function getShared() : Boolean
      {
         return this._isShared;
      }
      
      public function reflow(param1:AmmoShareElement) : void
      {
         var _loc5_:AmmoShareElement = null;
         var _loc7_:AmmoShareElement = null;
         var _loc8_:uint = 0;
         trace("ammmo_reflow_st",param1,param1 ? param1.index : "no_tg",this._isReflow);
         if(this._isReflow)
         {
            return;
         }
         this._isReflow = true;
         var _loc2_:Number = 0;
         var _loc3_:Number = 0;
         var _loc4_:Boolean = true;
         var _loc6_:int = 0;
         while(_loc6_ < this._elemetns.length)
         {
            _loc7_ = this._elemetns[_loc6_];
            if(_loc7_.group != GROUP_ITEMS && (!param1 || _loc7_.pair == param1.pair && _loc7_.index != param1.index))
            {
               _loc2_ = 0;
               _loc8_ = 0;
               while(_loc8_ < this._elemetns.length)
               {
                  _loc5_ = this._elemetns[_loc8_];
                  if(_loc5_.index != _loc7_.index && _loc7_.group == _loc5_.group)
                  {
                     _loc2_ += _loc5_.getCount();
                  }
                  _loc8_++;
               }
               _loc7_.setCount(_loc2_,true);
               if(_loc4_ && _loc7_.getCount() != 0)
               {
                  _loc4_ = false;
               }
            }
            _loc6_++;
         }
         this._totalPrice = 0;
         _loc6_ = 0;
         while(_loc6_ < this._elemetns.length)
         {
            _loc7_ = this._elemetns[_loc6_];
            this._totalPrice += _loc7_.get_required_price();
            if(_loc7_.group != GROUP_ITEMS)
            {
               if(Boolean(param1) && _loc7_.pair != param1.pair)
               {
                  _loc2_ = 0;
                  _loc8_ = 0;
                  while(_loc8_ < this._elemetns.length)
                  {
                     _loc5_ = this._elemetns[_loc8_];
                     if(_loc5_.index != _loc7_.index && _loc7_.group == _loc5_.group)
                     {
                        _loc2_ += _loc5_.getCount();
                     }
                     _loc8_++;
                  }
                  if(_loc4_)
                  {
                     _loc7_.setCount(_loc2_,true);
                  }
                  else
                  {
                     _loc7_.setCount(_loc2_,false);
                  }
               }
            }
            _loc6_++;
         }
         if(this.updateFunction is Function)
         {
            this.updateFunction(this._totalPrice);
         }
         _loc8_ = 0;
         while(_loc8_ < this._elemetns.length)
         {
            _loc7_ = this._elemetns[_loc8_];
            _loc7_.updateStorage();
            _loc8_++;
         }
         this._isReflow = false;
         trace("reflow_end");
      }
      
      public function getSlotData(param1:uint) : Object
      {
         var _loc2_:int = 0;
         trace("getSlotData::",this._ammoList);
         if(this._ammoList)
         {
            _loc2_ = 0;
            while(_loc2_ < this._ammoList.length)
            {
               if(Boolean(this._ammoList[_loc2_]) && this._ammoList[_loc2_].slot == param1)
               {
                  return this._ammoList[_loc2_];
               }
               _loc2_++;
            }
         }
         return null;
      }
      
      public function getAmmoList(param1:int, param2:Boolean = false, param3:int = -1) : Array
      {
         var _loc5_:Boolean = false;
         var _loc6_:int = 0;
         var _loc7_:AmmoShareElement = null;
         trace("getAmmoList",param1,this._ammoList,name,param3,param2);
         this._tempAmmoLst.length = 0;
         var _loc4_:int = 0;
         while(_loc4_ < this._ammoList.length)
         {
            _loc5_ = false;
            if(this._ammoList[_loc4_].weapon_target != param1)
            {
               _loc5_ = true;
            }
            else
            {
               this._ammoList[_loc4_].enabled = true;
               if(param3 == -1 || this._ammoList[_loc4_].slot != param3)
               {
                  _loc6_ = 0;
                  while(_loc6_ < this._elemetns.length)
                  {
                     _loc7_ = this._elemetns[_loc6_];
                     if(_loc7_.weaponSlot.data)
                     {
                        if(this._ammoList[_loc4_].dictId == _loc7_.weaponSlot.data.dictId)
                        {
                           if(param2)
                           {
                              _loc5_ = true;
                              break;
                           }
                           this._ammoList[_loc4_].enabled = false;
                        }
                     }
                     _loc6_++;
                  }
               }
            }
            if(!_loc5_)
            {
               this._tempAmmoLst.push(this._ammoList[_loc4_]);
            }
            _loc4_++;
         }
         trace("tempAmmoList:",this._tempAmmoLst);
         return this._tempAmmoLst;
      }
      
      public function setAmmo(param1:ButtonEvent = null) : void
      {
         var _loc3_:AmmoShareElement = null;
         this._relocateArray = new Array();
         var _loc2_:int = 0;
         while(_loc2_ < this._elemetns.length)
         {
            _loc3_ = this._elemetns[_loc2_];
            _loc3_.updated = false;
            this.relocateAmmo(_loc3_);
            _loc2_++;
         }
         trace("ASL::apply_profile_items");
         ExternalInterface.call("apply_profile_items",this._relocateArray);
         this.clear();
         if(this.updateFunction is Function)
         {
            this.updateFunction(0);
         }
         this._btn_yes.enabled = this._btn_cancel.enabled = false;
      }
      
      protected function updateItemCard() : void
      {
         var _loc2_:Object = null;
         var _loc1_:int = int(_itemCard.item_stepper.getData().slot);
         trace("ASL:updateItemCard::",_loc1_);
         if(_loc1_ > 12 && _loc1_ < 19)
         {
            _loc2_ = this.getSlotData(_loc1_);
            if(!_loc2_)
            {
               return;
            }
            _loc2_.source = "paperdoll";
            _loc2_.slotId = _loc1_;
            _loc2_.index = _loc1_;
            _itemCard.setItemData(_loc2_);
         }
      }
      
      public function showItemsSelector(param1:Object, param2:Number, param3:Number, param4:int = -1) : void
      {
         var _loc6_:AmmoShareElement = null;
         var _loc9_:Object = null;
         var _loc11_:AmmoShareElement = null;
         var _loc12_:AmmoShareElement = null;
         trace("ASL::showItemsSelector::",param1,param1.slot_id,param1.slot,param1.slotId,_itemCard);
         var _loc5_:Array = this.getAmmoList(PAIR_ITEMS,false,param1 ? int(param1.slotId) : -1);
         trace("SetVisibleToSlotSelector",_loc5_);
         if(_itemCard)
         {
            _itemCard.slot_selector.itemsTileList.dataProvider = new DataProvider(_loc5_);
            _itemCard.slot_selector.visible = true;
         }
         trace("findSettedElement::",param4,param1.id);
         var _loc7_:int = 0;
         while(_loc7_ < this._elemetns.length)
         {
            _loc12_ = this._elemetns[_loc7_];
            if(param4 != -1 && _loc12_.index == param4)
            {
               _loc6_ = _loc12_;
               break;
            }
            if(Boolean(param1) && Boolean(_loc12_) && Boolean(_loc12_.getData()))
            {
               if(_loc12_.getData().itemId == param1.id)
               {
                  _loc6_ = _loc12_;
                  break;
               }
            }
            _loc7_++;
         }
         if(!_loc6_)
         {
            return;
         }
         trace("createTempData:",_loc6_.getData());
         var _loc8_:Object = _loc6_.getData();
         if(_loc8_)
         {
            _loc9_ = {
               "name":_loc8_.name,
               "dictId":_loc8_.dictId,
               "category":_loc8_.category,
               "itemId":_loc8_.itemId,
               "slotId":_loc8_.slotId,
               "icon":(_loc8_.icon ? (_loc8_.icon as Icon).clone() : new Sprite()),
               "is_stack":_loc8_.is_stack,
               "condition_or_stack":_loc8_.condition_or_stack,
               "start_stack":_loc8_.start_stack,
               "properties":_loc8_.properties,
               "clip_size":_loc8_.clip_size,
               "weight":_loc8_.weight,
               "slot":_loc8_.slot,
               "weapon_target":_loc8_.weapon_target,
               "cost":_loc8_.cost,
               "dragEnabled":_loc8_.dragEnabled,
               "clips_in_bag":_loc8_.clips_in_bag,
               "auto_buy":_loc8_.auto_buy
            };
         }
         else
         {
            _loc9_ = {
               "slotId":param4,
               "slot":param4,
               "condition_or_stack":0,
               "start_stack":0,
               "clip_size":1,
               "cost":1
            };
         }
         if(_itemCard)
         {
            _itemCard.item_stepper.available = this._pocketSize;
            _itemCard.item_stepper.setData(_loc9_,true);
         }
         var _loc10_:int = int(_itemCard.item_stepper.getData().dictId);
         _itemCard.slot_selector.itemsTileList.selectedIndex = -1;
         _loc7_ = 0;
         while(_loc7_ < _loc5_.length)
         {
            if(_loc5_[_loc7_].dictId == _loc10_)
            {
               _itemCard.slot_selector.itemsTileList.selectedIndex = _loc7_;
               break;
            }
            _loc7_++;
         }
         this._targetElement = _loc6_;
         if(!this.itemsList.getAmmoElelemnt())
         {
            _loc11_ = new SrvAmmoShareElement();
         }
         else
         {
            _loc11_ = this.itemsList.getAmmoElelemnt();
         }
         _loc11_.slider.x = 50;
         _loc11_.no_ammo.visible = false;
         _loc11_.weaponSlot.visible = false;
         _loc11_.upBtn.visible = false;
         _loc11_.index = _loc6_.index;
         _loc11_.owner = this;
         _loc11_.pair = _loc6_.pair;
         _loc11_.slider.shiftInterval = _loc6_.slider.shiftInterval;
         _loc11_.slider.renderer = "ItemBoxCell";
         _loc11_.group = _loc6_.group;
         _loc11_.available = _loc6_.available;
      }
      
      public function reflowElements() : void
      {
         var _loc5_:AmmoShareElement = null;
         this.activeIndex = 4;
         var _loc1_:int = 157 + 5;
         var _loc2_:int = 275 + 5;
         var _loc3_:int = 0;
         var _loc4_:int = 0;
         trace("reflowElemnts",this.activeIndex);
         var _loc6_:uint = 0;
         while(_loc6_ < this._elemetns.length)
         {
            _loc5_ = this._elemetns[_loc6_];
            if(_loc5_)
            {
               if(_loc5_.pair == PAIR_AMMO1 || _loc5_.pair == PAIR_AMMO2)
               {
                  if(this.activeIndex == 0 && _loc5_.pair == PAIR_AMMO1 || this.activeIndex == 1 && _loc5_.pair == PAIR_AMMO2 || this.activeIndex == 4)
                  {
                     if(!_loc5_.parent)
                     {
                        _loc5_.y = _loc3_;
                        this._items_container.addContent(_loc5_);
                     }
                  }
                  else if(_loc5_.parent)
                  {
                     this._items_container.removeContent(_loc5_);
                  }
               }
               else if(this.activeIndex == -1)
               {
                  _loc5_.y = _loc3_;
                  this._items_container.addContent(_loc5_);
               }
               else
               {
                  this._items_container.removeContent(_loc5_);
               }
               if(_loc5_.parent)
               {
                  _loc5_.y = _loc3_;
                  _loc5_.x = _loc4_;
                  _loc3_ += _loc1_;
                  if(_loc3_ / _loc1_ == 3)
                  {
                     _loc3_ = 0;
                     _loc4_ += _loc2_;
                  }
               }
            }
            _loc6_++;
         }
      }
      
      public function setData(param1:Array, param2:Boolean = false, param3:Boolean = false) : void
      {
         this._data = param1;
         this._softUpdate = param3;
         this._ammoList = this._data;
         trace("invalidateASLData",this._data,this._softUpdate);
         invalidateData();
      }
      
      internal function checkApplyButton() : void
      {
         trace("checkApplyButton",this._totalPrice);
         if(this._totalPrice > PlayerInfo.genericMoney)
         {
            this._btn_yes.enabled = false;
            this._btn_cancel.enabled = false;
         }
         else
         {
            this._btn_yes.enabled = true;
            this._btn_cancel.enabled = true;
         }
      }
      
      internal function getCount(param1:AmmoShareElement) : Number
      {
         var _loc4_:AmmoShareElement = null;
         var _loc2_:Number = 0;
         var _loc3_:int = 0;
         while(_loc3_ < this._elemetns.length)
         {
            _loc4_ = this._elemetns[_loc3_];
            if(_loc4_)
            {
               if(_loc4_.group != GROUP_ITEMS)
               {
                  if(_loc4_.index != param1.index)
                  {
                     _loc2_ += _loc4_.getCount();
                  }
               }
            }
            _loc3_++;
         }
         return _loc2_;
      }
      
      internal function getCost(param1:AmmoShareElement) : Number
      {
         var _loc4_:AmmoShareElement = null;
         var _loc2_:Number = 0;
         var _loc3_:int = 0;
         while(_loc3_ < this._elemetns.length)
         {
            _loc4_ = this._elemetns[_loc3_];
            if(_loc4_.index != param1.index)
            {
               _loc2_ += _loc4_.get_required_price();
            }
            _loc3_++;
         }
         return _loc2_;
      }
      
      protected function updateRelocate() : void
      {
         var _loc2_:AmmoShareElement = null;
         trace("updateRelocate");
         this._relocateArray = new Array();
         var _loc1_:int = 0;
         while(_loc1_ < this._elemetns.length)
         {
            _loc2_ = this._elemetns[_loc1_];
            _loc2_.updated = false;
            this.relocateAmmoSilent(_loc2_);
            _loc1_++;
         }
         trace("ASL::apply_profile_items");
         ExternalInterface.call("apply_profile_items",this._relocateArray);
      }
      
      protected function config(param1:Event) : void
      {
         this.itemsList.owner = MainScene.stage;
         removeEventListener(Event.ENTER_FRAME,this.config);
         addEventListener(Event.CHANGE,this.onChange);
         addEventListener(SliderEvent.VALUE_CHANGE,this.onChange);
         this.itemsList.visible = true;
         this.itemsList.x = -50;
         this.tx_weigth = (parent.parent as PlayerProfile).tx_weight;
         this._items_container.name = "items_container";
         this._items_container.elemntShift = 15;
         addChild(this._items_container);
         this._items_container.width = 575;
         this._items_container.height = 500;
      }
      
      override protected function draw() : void
      {
         super.draw();
         if(isInvalid(InvalidationType.DATA))
         {
            if(this._data)
            {
               this._setData(this._data);
            }
         }
      }
      
      protected function acceptNewOne(param1:ListEvent) : void
      {
         this._targetElement.setData(param1.itemData,true);
         trace("acceptNewOne::");
         this._targetElement.slider.value = this.itemsList.getAmmoElelemnt().slider.value;
         this._targetElement.slider.value_storage = this.itemsList.getAmmoElelemnt().slider.value_storage;
         this._targetElement.btnAutoBuy.selected = this.itemsList.getAmmoElelemnt().btnAutoBuy.selected;
         this.itemsList.removeEventListener(ListEvent.ITEM_CLICK,this.acceptNewOne);
         this.itemsList.removeEventListener(ListEvent.ITEM_DOUBLE_CLICK,this.acceptNewOne);
         this.setAmmo();
      }
      
      protected function updateAutoBuy(param1:Event) : void
      {
         trace("ASl::updateAutoBuy",this._autoBuyCheckBox.selected);
         ExternalInterface.call("ammo_autobuy_changed",this._autoBuyCheckBox.selected);
      }
      
      protected function onChange(param1:Event) : void
      {
         var _loc4_:AmmoShareElement = null;
         var _loc5_:Number = NaN;
         var _loc2_:Number = 0;
         var _loc3_:int = 0;
         while(_loc3_ < this._elemetns.length)
         {
            _loc4_ = this._elemetns[_loc3_];
            _loc5_ = 0;
            if(_loc4_.weaponSlot.data)
            {
               _loc5_ = _loc4_.getWeight();
               _loc2_ += _loc5_;
            }
            _loc3_++;
         }
         trace("updateWeightOnChange::",this.tx_weigth,PlayerProfile.getWeightCurrent(),this.aviableWeight,_loc2_,PlayerProfile.getWeightMax(),"calculated",Number(PlayerProfile.getWeightMax() - this.aviableWeight + _loc2_).toPrecision(2));
         if(this.tx_weigth)
         {
            this.tx_weigth.textColor = PlayerProfile.getWeightMax() - this.aviableWeight + _loc2_ > PlayerProfile.getWeightMax() ? 16591140 : 16777215;
            this.tx_weigth.text = Number(PlayerProfile.getWeightMax() - this.aviableWeight + _loc2_).toPrecision(2) + "/" + PlayerProfile.getWeightMax().toPrecision(2);
         }
      }
      
      protected function onControlChanges(param1:Event) : void
      {
         this.checkApplyButton();
      }
      
      protected function clear() : void
      {
         dispatchEvent(new Event(Event.CLOSE));
      }
      
      protected function trace_relocate(param1:Array) : void
      {
         trace("trace_relocate",param1.length);
         var _loc2_:int = 0;
         while(_loc2_ < param1.length)
         {
            trace("items is:",param1[_loc2_].profile,param1[_loc2_].id,param1[_loc2_].dict_id,"sr:",param1[_loc2_].sourceSlot,"tg:",param1[_loc2_].targetSlot,param1[_loc2_].count);
            _loc2_++;
         }
      }
      
      protected function prepare_new_data() : void
      {
         var _loc2_:AmmoShareElement = null;
         var _loc1_:int = 0;
         while(_loc1_ < this._elemetns.length)
         {
            _loc2_ = this._elemetns[_loc1_];
            _loc2_.disable();
            _loc1_++;
         }
         this.clear();
      }
      
      protected function cancel(param1:ButtonEvent = null) : void
      {
         this.prepare_new_data();
         this._setData(this._ammoList);
         this._btn_cancel.enabled = this._btn_yes.enabled = false;
      }
      
      protected function clearElements() : void
      {
         var _loc2_:AmmoShareElement = null;
         var _loc1_:int = 0;
         while(_loc1_ < this._elemetns.length)
         {
            _loc2_ = this._elemetns[_loc1_];
            _loc2_.disable();
            this._items_container.removeContent(_loc2_);
            _loc1_++;
         }
         this._elemetns.length = 0;
      }
      
      protected function relocateAmmoSilent(param1:AmmoShareElement) : void
      {
         var _loc3_:uint = 0;
         var _loc4_:uint = 0;
         var _loc5_:uint = 0;
         var _loc6_:uint = 0;
         var _loc7_:uint = 0;
         var _loc8_:uint = 0;
         var _loc9_:uint = 0;
         var _loc2_:Object = param1.getData();
         if(_loc2_)
         {
            _loc3_ = _loc2_.itemId == -1 ? 0 : uint(_loc2_.itemId);
            _loc4_ = this._profileID;
            _loc5_ = uint(_loc2_.dictId);
            _loc6_ = param1.index;
            _loc7_ = 100;
            _loc8_ = uint(_loc2_.condition_or_stack);
            _loc9_ = uint(_loc2_.start_stack);
            trace("prepare relocate:",param1.name,"target:",_loc6_,"count:",_loc9_,_loc8_,"name",_loc2_.name,param1.pair,_loc3_,_loc2_.itemId,this.autoBuyCheckBox.selected);
            if(_loc8_)
            {
               this._relocateArray.push({
                  "profile":_loc4_,
                  "id":_loc3_,
                  "dict_id":_loc5_,
                  "targetSlot":_loc6_,
                  "count":_loc9_,
                  "sourceSlot":_loc7_,
                  "count_in_inventory":_loc8_,
                  "auto_buy":this.autoBuyCheckBox.selected
               });
            }
         }
      }
      
      protected function relocateAmmo(param1:AmmoShareElement) : void
      {
         var _loc3_:uint = 0;
         var _loc4_:uint = 0;
         var _loc5_:uint = 0;
         var _loc6_:uint = 0;
         var _loc7_:uint = 0;
         var _loc8_:uint = 0;
         var _loc9_:uint = 0;
         var _loc2_:Object = param1.getData();
         if(_loc2_)
         {
            _loc3_ = _loc2_.itemId == -1 ? 0 : uint(_loc2_.itemId);
            _loc4_ = this._profileID;
            _loc5_ = uint(_loc2_.dictId);
            _loc6_ = param1.index;
            _loc7_ = 100;
            _loc8_ = param1.slider.position;
            _loc9_ = uint(param1.slider.value_storage);
            trace("prepare relocate:",param1.name,"target:",_loc6_,"count:",_loc8_,_loc9_,"name",_loc2_.name,param1.pair,_loc3_,_loc2_.itemId,param1.btnAutoBuy.selected);
            if(_loc9_)
            {
               this._relocateArray.push({
                  "profile":_loc4_,
                  "id":_loc3_,
                  "dict_id":_loc5_,
                  "targetSlot":_loc6_,
                  "count":_loc8_,
                  "sourceSlot":_loc7_,
                  "count_in_inventory":_loc9_,
                  "auto_buy":this.autoBuyCheckBox.selected
               });
            }
         }
      }
      
      protected function clearData(param1:Event) : void
      {
         removeEventListener(Event.ENTER_FRAME,this.clearData);
         this.prepare_new_data();
      }
      
      protected function updateData(param1:Event) : void
      {
         removeEventListener(Event.ENTER_FRAME,this.updateData);
         this._setData(this._data);
      }
      
      protected function _setData(param1:Array) : void
      {
         var _ammoSlots:uint;
         var _shift:uint;
         var _step1:int;
         var _step2:int;
         var current_index:uint;
         var st_index:uint;
         var _slotToIterate:uint;
         var _start_elements:Array;
         var ammo1_slots:int;
         var ammo2_slots:int;
         var ln:int;
         var step_y:int;
         var step_x:int;
         var shift_y:int;
         var shift_x:int;
         var getIndexOwned:Function;
         var _element:AmmoShareElement = null;
         var i:int = 0;
         var k:int = 0;
         var elData:Object = null;
         var index_iterator:int = 0;
         var new_index:uint = 0;
         var pos_of_last_ammo:uint = 0;
         var j:int = 0;
         var list:Array = null;
         var value:Array = param1;
         trace("AmmoShareSetData:",this.activeIndex,this._softUpdate);
         this._ammoList = value;
         if(this._elemetns.length)
         {
            this._elemetns.sortOn(["pair","index"],Array.NUMERIC);
         }
         if(value.length)
         {
            value.sortOn(["weapon_target","slot"],Array.NUMERIC);
         }
         _ammoSlots = 6;
         _shift = 0;
         _step1 = 0;
         _step2 = 0;
         current_index = 0;
         st_index = 0;
         _slotToIterate = _ammoSlots;
         i = 0;
         while(i < this._elemetns.length)
         {
            _element = this._elemetns[i];
            _element.index = this._unsetted_slot;
            if(_element.parent)
            {
               this._items_container.removeContent(_element);
            }
            i++;
         }
         _start_elements = this._elemetns.concat();
         this._elemetns.length = 0;
         ammo1_slots = 0;
         ammo2_slots = 0;
         i = 0;
         while(i < value.length)
         {
            trace("iterate_start_values:",i,value[i].slot,value[i].weapon_target,value[i].name);
            if(value[i].weapon_target != PAIR_ITEMS)
            {
               _element = null;
               k = 0;
               while(k < _start_elements.length)
               {
                  if(_start_elements[k])
                  {
                     elData = _start_elements[k].getData();
                     if(Boolean(_start_elements[k]) && Boolean(elData) && elData.dictId == value[i].dictId)
                     {
                        _element = _start_elements[k];
                        trace("foundSlot",value[i].slot);
                        trace("use_old_element",_element.index,_element.updated);
                        _start_elements.splice(k,1);
                     }
                  }
                  k++;
               }
               if(!_element)
               {
                  trace("create_new_element",value[i].slot);
                  _element = new SrvAmmoShareElement();
                  _element.owner = this;
                  _element.slider.addEventListener(SliderEvent.VALUE_CHANGE,this.onChange,false,0,true);
                  _element.addEventListener(Event.CHANGE,this.onControlChanges,false,0,true);
               }
               _element.index = value[i].slot;
               this._elemetns[current_index] = _element;
               current_index += 1;
               _element.ignoreChange();
               _element.slider.renderer = "ItemBoxCell";
               _element.available = this._ammoBags;
               _element.group = GROUP_AMMO;
               st_index += 1;
               _element.pair = value[i].weapon_target;
               if(_element.pair == PAIR_AMMO1)
               {
                  ammo1_slots++;
               }
               else
               {
                  ammo2_slots++;
               }
               if(this.activeIndex == 0 || this.activeIndex == 1 || this.activeIndex == 4)
               {
                  if(!_element.parent)
                  {
                     this._items_container.addContent(_element);
                  }
               }
               else if(_element.parent)
               {
                  this._items_container.removeContent(_element);
               }
            }
            i++;
         }
         i = 0;
         while(i < this._elemetns.length)
         {
            _element = this._elemetns[i];
            if(_element.pair != PAIR_ITEMS && this._elemetns[i].index == this._unsetted_slot)
            {
               getIndexOwned = function(param1:int):Boolean
               {
                  var _loc3_:* = undefined;
                  var _loc2_:int = 0;
                  while(_loc2_ < _elemetns.length)
                  {
                     _loc3_ = _elemetns[_loc2_];
                     if(_loc3_.pair != PAIR_ITEMS && param1 == _loc3_.index)
                     {
                        return true;
                     }
                     _loc2_++;
                  }
                  return false;
               };
               index_iterator = 0;
               new_index = uint(this._ammo_indexes[0]);
               while(getIndexOwned(new_index))
               {
                  index_iterator++;
                  new_index = uint(this._ammo_indexes[index_iterator]);
               }
               _element.index = new_index;
            }
            i++;
         }
         ln = this._elemetns.length - 1;
         trace("removeRestedAmmoSlots");
         i = ln;
         while(i > st_index)
         {
            _element = this._elemetns[i];
            if(_element.pair != PAIR_ITEMS)
            {
               trace("removeElement::",i,_element.pair);
               if(_element.parent)
               {
                  this._items_container.removeContent(_element);
                  _element.clear();
               }
               this._elemetns.splice(i,1);
            }
            i--;
         }
         i = 0;
         while(i < _start_elements.length)
         {
            _element = _start_elements[i];
            if(Boolean(_element) && _element.pair != PAIR_ITEMS)
            {
               if(_element.parent)
               {
                  this._items_container.removeContent(_element);
               }
               _start_elements.splice(i,1);
               i--;
            }
            i++;
         }
         trace("addIgnorentAmmoSlots",_slotToIterate);
         i = 0;
         while(i < _slotToIterate)
         {
            if(!this._elemetns[i])
            {
               trace("addEmptySlot");
               _element = new SrvAmmoShareElement();
               _element.group = GROUP_AMMO;
               _element.index = 999;
               if(ammo1_slots < 3)
               {
                  _element.pair = PAIR_AMMO1;
                  ammo1_slots++;
               }
               else
               {
                  _element.pair = PAIR_AMMO2;
                  ammo2_slots++;
               }
               if(!_element.parent)
               {
                  this._items_container.addContent(_element);
               }
               this._elemetns[current_index] = _element;
               current_index += 1;
               st_index += 1;
            }
            i++;
         }
         i = 0;
         while(i < this._slotsN)
         {
            _element = null;
            k = 0;
            while(k < _start_elements.length)
            {
               if(Boolean(_start_elements[k]) && _start_elements[k].index == i + 13)
               {
                  _element = _start_elements[k];
                  break;
               }
               k++;
            }
            if(!_element)
            {
               _element = new SrvAmmoShareElement();
               _element.owner = this;
               _element.addEventListener(Event.CHANGE,this.onControlChanges,false,0,true);
               _element.slider.addEventListener(SliderEvent.VALUE_CHANGE,this.onChange,false,0,true);
            }
            if(i)
            {
               _element.topTarget = this._elemetns[i - 1 + st_index];
            }
            else
            {
               _element.topTarget = null;
            }
            _element.pair = PAIR_ITEMS;
            _element.slider.shiftInterval = 8;
            _element.slider.renderer = "ItemBoxCell";
            this._elemetns[i + st_index] = _element;
            _element.y = i * 150;
            _element.index = i + 13;
            _element.group = GROUP_ITEMS;
            _element.available = this._pocketSize;
            if(this.activeIndex == -1)
            {
               this._items_container.addContent(_element);
            }
            else
            {
               this._items_container.removeContent(_element);
            }
            i++;
         }
         ln = int(this._elemetns.length);
         st_index += i;
         i = ln;
         while(i > st_index)
         {
            trace("removeRestElements");
            _element = this._elemetns.pop();
            _element.removeEventListener(Event.CHANGE,this.onControlChanges);
            _element.slider.removeEventListener(SliderEvent.VALUE_CHANGE,this.onChange);
            if(_element.parent)
            {
               this._items_container.removeContent(_element);
            }
            i--;
         }
         _start_elements.length = 0;
         trace("pre_final_elments");
         i = 0;
         while(i < this._elemetns.length)
         {
            trace("e:",i,this._elemetns[i].name,this._elemetns[i].index,this._elemetns[i].pair,this._elemetns[i].topTarget);
            i++;
         }
         k = 0;
         while(i < this._elemetns.length)
         {
            if(_element.getData() == null)
            {
               (this._elemetns[k] as AmmoShareElement).setData(this._elemetns[k]);
            }
            else
            {
               _element.disable();
            }
            k++;
         }
         if(this._ammoBags == this._slotsN)
         {
            pos_of_last_ammo = uint(this._elemetns.indexOf(_element));
         }
         this._elemetns.sortOn(["pair","index"],Array.NUMERIC);
         i = 0;
         while(i < this._elemetns.length)
         {
            _element = this._elemetns[i];
            if(_element.pair != PAIR_ITEMS)
            {
               if(_element.pair == 1 && _step1 > 0 || _element.pair == 2 && _step2 > 0)
               {
                  _element.topTarget = this._elemetns[i - 1];
               }
               else
               {
                  _element.topTarget = null;
               }
               if(_element.pair == 1)
               {
                  _step1++;
               }
               else if(_element.pair == 2)
               {
                  _step2++;
               }
            }
            i++;
         }
         trace("final_elments",this._items_container.scrolChildrens.numChildren);
         i = 0;
         while(i < this._elemetns.length)
         {
            trace("e:",i,"|",this._elemetns[i].name,"|",this._elemetns[i].index,"|",this._elemetns[i].pair,"|",this._elemetns[i].topTarget,this._elemetns[i].parent);
            i++;
         }
         step_y = 157 + 5;
         step_x = 275 + 5;
         shift_y = 0;
         shift_x = 0;
         i = 0;
         while(i < this._elemetns.length)
         {
            _element = this._elemetns[i];
            if(!(!_element || !_element.parent))
            {
               _element.x = shift_x;
               _element.y = shift_y;
               shift_y += step_y;
               if(shift_y / step_y == 3)
               {
                  shift_y = 0;
                  shift_x += step_x;
               }
            }
            i++;
         }
         i = 0;
         while(i < value.length)
         {
            j = 0;
            while(j < this._elemetns.length)
            {
               _element = this._elemetns[j];
               if(Boolean(_element) && (Boolean(value[i].slot != 0 && value[i].slot == _element.index) || Boolean(value[i].slot == 0 && _element.getData() && value[i].dictId == _element.getData().dictId)))
               {
                  if((Boolean(this._softUpdate || _element.updated)) && Boolean(_element.getData()) && (value[i].dictId == _element.getData().uid || value[i].dictId == _element.getData().dictId))
                  {
                     _element.name = value[i].name;
                     _element.update(value[i],!this._softUpdate);
                     break;
                  }
                  _element.name = value[i].name;
                  _element.setData(value[i],true);
                  break;
               }
               j++;
            }
            i++;
         }
         i = 0;
         while(i < this._elemetns.length)
         {
            _element = this._elemetns[i];
            if(!_element.getData() && _element.pair != PAIR_ITEMS && _element.index != 999)
            {
               list = this.getAmmoList(_element.pair,true);
               if(Boolean(list.length) && Boolean(list[0]))
               {
                  _element.name = "[]" + list[0].name;
                  _element.setData(list[0],true);
               }
            }
            i++;
         }
         i = 0;
         while(i < this._elemetns.length)
         {
            _element = this._elemetns[i];
            if(!_element.getData())
            {
               _element.disable();
            }
            i++;
         }
         this.reflow(null);
         this.onChange(null);
         if(_itemCard.visible && _itemCard.item_stepper.visible)
         {
            this.updateItemCard();
         }
         trace("ASL::updated");
      }
   }
}


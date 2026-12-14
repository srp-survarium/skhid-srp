package survarium.ammo
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.SliderEvent;
   import scaleform.clik.layout.LayoutData;
   import scaleform.gfx.FocusManager;
   import survarium.controls.InventoryList;
   import survarium.controls.PlayerInfo;
   import survarium.controls.PlayerProfile;
   import survarium.controls.ScrollContent;
   import survarium.data.LocalizationData;
   
   public class AmmoShare extends MovieClip
   {
      
      protected static var _id:AmmoShare;
      
      public var tx_gunName1:*;
      
      public var tx_gunName2:*;
      
      public var tx_pockets:*;
      
      public var tx_weigth:*;
      
      public var backgrounds:*;
      
      public var btn_yes:*;
      
      public var btn_cancel:*;
      
      public var btn_close:*;
      
      public var label:*;
      
      public var my_cost_mc:*;
      
      public var layoutData:LayoutData;
      
      public var itemsList:MovieClip;
      
      public var aviableWeight:Number = 0;
      
      protected var _min_slot_1:uint;
      
      protected var _min_slot_2:uint;
      
      protected var _items_container:ScrollContent = new ScrollContent();
      
      protected var _data:Array;
      
      protected var _isShared:Boolean = false;
      
      protected var _ammo_indexes:Array = [8,9,11,12,19,20,21,22];
      
      protected var _ammoList:Array;
      
      protected var _backSprite:BackBlack = new BackBlack();
      
      protected var _elemetns:Array = new Array();
      
      protected var _elemetns_items:Array = new Array();
      
      protected var _ammoBags:uint = 0;
      
      protected var _pocketSize:uint = 0;
      
      protected var _inventory:InventoryList;
      
      protected var _relocateArray:Array;
      
      protected var _relocate:Function;
      
      protected var _targetID:uint;
      
      protected var _isReflow:Boolean = false;
      
      protected var _tempAmmoLst:Array = new Array();
      
      protected var _slotsN:int = 0;
      
      public function AmmoShare()
      {
         super();
         addEventListener(Event.ENTER_FRAME,this.config);
         addEventListener(Event.ADDED_TO_STAGE,this.onAdded);
      }
      
      public static function getInstance() : AmmoShare
      {
         if(!_id)
         {
            _id = new AmmoShare();
         }
         return _id;
      }
      
      public function set ammoBags(param1:uint) : void
      {
         this._ammoBags = param1;
      }
      
      public function set pocketSize(param1:uint) : void
      {
         this._pocketSize = param1;
      }
      
      public function registerInventory(param1:InventoryList) : void
      {
         this._inventory = param1;
      }
      
      public function registerRelocateFunction(param1:Function, param2:int) : void
      {
         this._targetID = param2;
         this._relocate = param1;
      }
      
      public function canMove(param1:AmmoShareElement) : Boolean
      {
         var _loc3_:AmmoShareElement = null;
         var _loc2_:int = 0;
         while(_loc2_ < this._elemetns.length)
         {
            _loc3_ = this._elemetns[_loc2_];
            if(_loc3_.pair == param1.pair && _loc3_ != param1)
            {
               if(_loc3_.getCount() <= 0)
               {
                  return false;
               }
            }
            _loc2_++;
         }
         return true;
      }
      
      public function reflow(param1:AmmoShareElement) : void
      {
         var _loc7_:AmmoShareElement = null;
         var _loc8_:int = 0;
         var _loc9_:AmmoShareElement = null;
         var _loc10_:uint = 0;
         trace("ammmo reflow st",param1,this._isReflow);
         if(this._isReflow)
         {
            return;
         }
         var _loc2_:Number = 0;
         var _loc3_:Number = 0;
         this._isReflow = true;
         this.btn_yes.enabled = true;
         var _loc4_:Boolean = true;
         var _loc5_:int = 0;
         while(_loc5_ < this._elemetns.length)
         {
            _loc7_ = this._elemetns[_loc5_];
            if(_loc7_.group != 2)
            {
               if(!param1 || _loc7_.pair == param1.pair && _loc7_ != param1)
               {
                  _loc2_ = 0;
                  _loc8_ = 0;
                  while(_loc8_ < this._elemetns.length)
                  {
                     _loc9_ = this._elemetns[_loc8_];
                     if(_loc9_ != _loc7_ && _loc7_.group == _loc9_.group)
                     {
                        _loc2_ += _loc9_.getCount();
                     }
                     _loc8_++;
                  }
                  if(_loc7_.slider.enabled == true)
                  {
                     _loc7_.setCount(_loc2_,true);
                  }
                  else
                  {
                     _loc7_.setCount(_loc2_,false);
                  }
                  if(_loc4_ && _loc7_.getCount() != 0 && _loc7_.slider.enabled)
                  {
                     _loc4_ = false;
                  }
               }
            }
            _loc5_++;
         }
         var _loc6_:uint = 0;
         _loc5_ = 0;
         while(_loc5_ < this._elemetns.length)
         {
            _loc7_ = this._elemetns[_loc5_];
            _loc6_ += _loc7_.get_required_price();
            if(_loc7_.group != 2)
            {
               _loc2_ = 0;
               _loc8_ = 0;
               while(_loc8_ < this._elemetns.length)
               {
                  _loc9_ = this._elemetns[_loc8_];
                  if(_loc9_ != _loc7_ && _loc7_.group == _loc9_.group)
                  {
                     _loc10_ = _loc9_.getCount();
                     _loc2_ += _loc10_;
                  }
                  _loc8_++;
               }
               if(Boolean(param1) && _loc7_.pair != param1.pair)
               {
                  if(!_loc4_ || _loc7_.slider.enabled == false)
                  {
                     _loc7_.setCount(_loc2_,false);
                  }
                  else
                  {
                     _loc7_.setCount(_loc2_,true);
                  }
               }
            }
            _loc5_++;
         }
         if(_loc6_ > PlayerInfo.genericMoney)
         {
            this.btn_yes.enabled = false;
         }
         else
         {
            this.btn_yes.enabled = true;
         }
         if(Boolean(this.my_cost_mc) && Boolean(this.my_cost_mc.textField_cost))
         {
            this.my_cost_mc.textField_cost.text = _loc6_.toString();
         }
         this._isReflow = false;
         if(param1)
         {
            _loc2_ = 0;
            if(param1.group != 2)
            {
               _loc8_ = 0;
               while(_loc8_ < this._elemetns.length)
               {
                  _loc9_ = this._elemetns[_loc8_];
                  if(_loc9_ != param1 && param1.group == _loc9_.group)
                  {
                     _loc2_ += _loc9_.getCount();
                  }
                  _loc8_++;
               }
            }
            param1.setCount(_loc2_);
         }
      }
      
      public function getCount(param1:AmmoShareElement) : Number
      {
         var _loc4_:AmmoShareElement = null;
         var _loc2_:Number = 0;
         var _loc3_:int = 0;
         while(_loc3_ < this._elemetns.length)
         {
            _loc4_ = this._elemetns[_loc3_];
            if(_loc4_)
            {
               if(_loc4_ != param1)
               {
                  _loc2_ += _loc4_.getCount();
               }
            }
            _loc3_++;
         }
         return _loc2_;
      }
      
      public function getAmmoList(param1:int, param2:Boolean = false) : Array
      {
         var _loc4_:Boolean = false;
         var _loc5_:int = 0;
         var _loc6_:AmmoShareElement = null;
         this._tempAmmoLst.length = 0;
         var _loc3_:int = 0;
         while(_loc3_ < this._ammoList.length)
         {
            _loc4_ = false;
            if(this._ammoList[_loc3_].weapon_target != param1)
            {
               _loc4_ = true;
            }
            else
            {
               this._ammoList[_loc3_].enabled = true;
               _loc5_ = 0;
               while(_loc5_ < this._elemetns.length)
               {
                  _loc6_ = this._elemetns[_loc5_];
                  if(_loc6_.weaponSlot.data)
                  {
                     if(this._ammoList[_loc3_].dictId === _loc6_.weaponSlot.data.dictId)
                     {
                        if(param2)
                        {
                           _loc4_ = true;
                           break;
                        }
                        this._ammoList[_loc3_].enabled = false;
                     }
                  }
                  _loc5_++;
               }
            }
            if(!_loc4_)
            {
               this._tempAmmoLst.push(this._ammoList[_loc3_]);
            }
            _loc3_++;
         }
         return this._tempAmmoLst;
      }
      
      public function setIndex(param1:Array) : void
      {
         var _loc3_:AmmoShareElement = null;
         var _loc2_:int = 0;
         while(_loc2_ < param1.length)
         {
            _loc3_ = this._elemetns[_loc2_];
            if(_loc3_)
            {
               _loc3_.index = param1[_loc2_];
            }
            _loc2_++;
         }
      }
      
      public function update(param1:Array) : void
      {
         var _loc3_:int = 0;
         var _loc4_:AmmoShareElement = null;
         trace("ammo share update:",param1 ? param1.length : "no daata",this._elemetns.length);
         this._ammoList = param1;
         var _loc2_:int = 0;
         while(_loc2_ < param1.length)
         {
            _loc3_ = 0;
            while(_loc3_ < this._elemetns.length)
            {
               _loc4_ = this._elemetns[_loc3_];
               trace("pre element update:",_loc4_,_loc4_.getData() ? _loc4_.getData().itemId : "no data",_loc4_.getData() ? _loc4_.getData().uid : "no data",param1[_loc2_].itemId,param1[_loc2_].dictId);
               if(Boolean(_loc4_.getData()) && (param1[_loc2_].dictId == _loc4_.getData().uid || param1[_loc2_].dictId == _loc4_.getData().dictId))
               {
                  trace("yes, element must be updated");
                  _loc4_.update(param1[_loc2_]);
               }
               _loc3_++;
            }
            _loc2_++;
         }
         this.reflow(null);
      }
      
      public function setSlots(param1:int = 0, param2:uint = 0) : void
      {
         trace("setSlots AS:",param1);
         this._slotsN = param1;
      }
      
      public function setWeapons(param1:Array) : void
      {
         var _loc3_:MovieClip = null;
         trace("set weapons::",param1,this._isShared);
         this["tx_gunName1"].textField.text = "";
         param1.length = 2;
         var _loc2_:String = "";
         var _loc4_:int = 1;
         var _loc5_:int = 0;
         while(_loc5_ < param1.length)
         {
            if(!this._isShared)
            {
               _loc3_ = this["tx_gunName" + (_loc5_ + 1).toString()];
            }
            else
            {
               _loc3_ = this["tx_gunName1"];
            }
            if(!(param1[_loc5_] is String))
            {
               _loc3_.tipData = param1[_loc5_];
            }
            if(!this._isShared)
            {
               if(param1[_loc5_] is String)
               {
                  _loc3_.textField.text = param1[_loc5_];
               }
               else
               {
                  _loc3_.textField.text = param1[_loc5_].name;
               }
            }
            else
            {
               _loc3_.x = _loc4_;
               _loc3_.y = -186;
               if(param1[_loc5_] is String)
               {
                  _loc3_.textField.text += _loc2_ + param1[_loc5_];
               }
               else
               {
                  _loc3_.textField.text += _loc2_ + param1[_loc5_].name;
               }
               _loc4_ += _loc3_.textField.textWidth;
            }
            _loc2_ = ", ";
            _loc5_++;
         }
         trace("final text ==",this["tx_gunName1"].test);
      }
      
      public function setShared(param1:Boolean) : void
      {
         this._isShared = param1;
         var _loc2_:uint = param1 ? 2 : 1;
         this.backgrounds.gotoAndStop(_loc2_);
      }
      
      public function getShared() : Boolean
      {
         return this._isShared;
      }
      
      public function closePopup() : void
      {
         this.cancel();
      }
      
      public function setMinimumAmmo(param1:uint, param2:uint) : void
      {
         this._min_slot_1 = param1;
         this._min_slot_2 = param2;
      }
      
      public function setData(param1:Array) : void
      {
         this._data = param1;
         addEventListener(Event.ENTER_FRAME,this.updateData);
         MainScene.stage.addChild(this);
      }
      
      protected function onResized() : void
      {
         if(parent)
         {
            parent.addChildAt(this._backSprite,parent.getChildIndex(this) - 1);
            this._backSprite.width = stage.stageWidth;
            this._backSprite.height = stage.stageHeight;
            this._backSprite.alpha = 0.7;
         }
      }
      
      protected function onAdded(param1:Event) : void
      {
         this.onResized();
         FocusManager.setFocus(this);
         FocusManager.setModalClip(this);
         addEventListener(Event.ENTER_FRAME,this.onRender);
      }
      
      protected function onRender() : void
      {
         var _loc2_:DisplayObjectContainer = null;
         var _loc3_:int = 0;
         var _loc4_:DisplayObject = null;
         var _loc1_:int = 0;
         while(_loc1_ < numChildren)
         {
            _loc2_ = this.getChildAt(_loc1_) as DisplayObjectContainer;
            if(_loc2_)
            {
               if(_loc2_.name == "items_container")
               {
                  _loc3_ = 0;
                  while(_loc3_ < _loc2_.numChildren)
                  {
                     _loc4_ = _loc2_.getChildAt(_loc3_);
                     _loc3_++;
                  }
               }
            }
            _loc1_++;
         }
         MainScene.layout.reset();
         removeEventListener(Event.ENTER_FRAME,this.onRender);
      }
      
      protected function config() : void
      {
         trace("ASconfig",this._items_container,this.btn_yes,this.btn_cancel,this.btn_close);
         this.btn_yes.addEventListener(ButtonEvent.CLICK,this.setAmmo);
         this.btn_cancel.addEventListener(ButtonEvent.CLICK,this.cancel);
         this.btn_close.addEventListener(ButtonEvent.CLICK,this.cancel);
         this.layoutData = new LayoutData();
         if(MainScene.stage)
         {
            MainScene.stage.addEventListener(Event.RESIZE,this.onResized);
         }
         this._items_container.name = "items_container";
         addChild(this._items_container);
         this._items_container.addContent(this.tx_gunName1);
         this._items_container.addContent(this.tx_gunName2);
         this._items_container.addContent(this.tx_pockets);
         this._items_container.width = width;
         this._items_container.height = height - 90;
         this._items_container.y = 30;
         trace("creat by AMmoSHAre");
         this.itemsList = new MovieClip();
         this.itemsList.owner = this;
         this.layoutData.alignV = "top";
         this.layoutData.alignH = "right";
         this.layoutData.offsetH = -10;
         this.layoutData.offsetV = 110;
         removeEventListener(Event.ENTER_FRAME,this.config);
         addEventListener(Event.CHANGE,this.onChange);
         addEventListener(SliderEvent.VALUE_CHANGE,this.onChange);
         LocalizationData.addButton(this.btn_yes,"refill_ammo_btn");
         LocalizationData.addButton(this.btn_cancel,"cancel");
         LocalizationData.addTextField(this.label,"refill_ammo_label");
         this.itemsList.visible = true;
         this.itemsList.x = -50;
         LocalizationData.addTextField(this.tx_pockets.textField,"pockets");
      }
      
      protected function clear() : void
      {
         this.parent.removeChild(this._backSprite);
         this.parent.removeChild(this);
         FocusManager.setModalClip(null);
         MainScene.activePop = null;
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
      
      protected function setAmmo(param1:ButtonEvent) : void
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
         this.trace_relocate(this._relocateArray);
         trace("AS::apply_profile_items");
         ExternalInterface.call("apply_profile_items",this._relocateArray);
         this.btn_yes.enabled = false;
         this.clear();
      }
      
      protected function cancel(param1:ButtonEvent = null) : void
      {
         var _loc3_:AmmoShareElement = null;
         trace("cancel::");
         var _loc2_:int = 0;
         while(_loc2_ < this._elemetns.length)
         {
            _loc3_ = this._elemetns[_loc2_];
            _loc3_.disable();
            _loc2_++;
         }
         this.clear();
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
            _loc4_ = this._targetID;
            _loc5_ = uint(_loc2_.dictId);
            _loc6_ = param1.index;
            _loc7_ = 100;
            _loc8_ = param1.slider.position;
            _loc9_ = uint(param1.slider.value_storage);
            if(_loc3_ != -1)
            {
               trace("prepare relocate:","target:",_loc6_,"count:",_loc8_,"name",_loc2_.name,param1.pair,_loc3_,_loc2_.itemId,param1.btnAutoBuy.selected);
               this._relocateArray.push({
                  "profile":_loc4_,
                  "id":_loc3_,
                  "dict_id":_loc5_,
                  "targetSlot":_loc6_,
                  "count":_loc8_,
                  "sourceSlot":_loc7_,
                  "count_in_inventory":_loc9_,
                  "auto_buy":param1.btnAutoBuy.selected
               });
            }
         }
      }
      
      private function onChange(param1:Event) : void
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
         this.tx_weigth.text = LocalizationData.getName("equipment_weight") + " " + Number(PlayerProfile.getWeightMax() - this.aviableWeight + _loc2_).toPrecision(2) + "/" + PlayerProfile.getWeightMax().toPrecision(2);
      }
      
      private function updateData(param1:Event) : void
      {
         removeEventListener(Event.ENTER_FRAME,this.updateData);
         this._setData(this._data);
      }
      
      private function _setData(param1:Array) : void
      {
         var _shift:uint;
         var _step1:int;
         var _step2:int;
         var current_index:uint;
         var _start_elements:Array;
         var st_index:uint;
         var ln:int;
         var pos_y:int;
         var group:uint;
         var getIndexOwned:Function;
         var _element:AmmoShareElement = null;
         var i:int = 0;
         var k:uint = 0;
         var index_iterator:int = 0;
         var new_index:uint = 0;
         var step_y:int = 0;
         var shift_y:int = 0;
         var j:uint = 0;
         var list:Array = null;
         var value:Array = param1;
         trace("ammo share setData st",value);
         this.tx_weigth.text = LocalizationData.getName("equipment_weight") + " " + PlayerProfile.getWeightCurrent().toPrecision(2) + "/" + PlayerProfile.getWeightMax().toPrecision(2);
         this._ammoList = value;
         if(this._elemetns.length)
         {
            this._elemetns.sortOn(["pair","index"],Array.NUMERIC);
         }
         if(value.length)
         {
            value.sortOn(["weapon_target","slot"],Array.NUMERIC);
         }
         _shift = 0;
         _step1 = 0;
         _step2 = 0;
         current_index = 0;
         trace("start elments");
         i = 0;
         while(i < this._elemetns.length)
         {
            trace("e:",i,this._elemetns[i],this._elemetns[i] ? this._elemetns[i].index : "no e");
            _element = this._elemetns[i];
            this._items_container.removeContent(_element);
            i++;
         }
         this._elemetns.length = 0;
         _start_elements = this._elemetns.concat();
         i = 0;
         while(i < value.length)
         {
            trace("incomValues:",i,value[i].weapon_target,value[i].slot,value[i].name);
            if(value[i].weapon_target != 3)
            {
               _element = null;
               if(value[i].slot != 0)
               {
                  k = 0;
                  while(k < _start_elements.length)
                  {
                     if(Boolean(_start_elements[k]) && _start_elements[k].index == value[i].slot)
                     {
                        trace("USE THAT ELEMENT",value[i].slot);
                        _element = _start_elements[k];
                        _start_elements.splice(k,1);
                     }
                     k++;
                  }
               }
               if(!_element)
               {
                  _element = new SrvAmmoShareElement();
                  _element.owner = this;
                  _element.slider.addEventListener(SliderEvent.VALUE_CHANGE,this.onChange);
               }
               _element.index = value[i].slot;
               this._elemetns[current_index] = _element;
               if(Boolean(value[i].weapon_target == 1) && Boolean(_step1) || Boolean(value[i].weapon_target == 2) && Boolean(_step2))
               {
                  trace("SET TOP TO TARG",_step1,_step2,value[i].weapon_target);
                  _element.topTarget = this._elemetns[current_index - 1];
               }
               else
               {
                  trace("SET TOP TO ZERO",_step1,_step2,value[i].weapon_target);
                  _element.topTarget = null;
               }
               trace("ammo share setData per ele:",value[i],value[i] ? value[i].weapon_target : "no trget",_element.index);
               if(value[i].weapon_target == 1)
               {
                  _step1++;
               }
               else if(value[i].weapon_target == 2)
               {
                  _step2++;
               }
               current_index += 1;
               _element.available = this._ammoBags;
               _element.group = 1;
               _element.pair = value[i].weapon_target;
               _element.y = 50 + 50 * i;
               this._items_container.addContent(_element);
            }
            i++;
         }
         st_index = _step1 + _step2;
         trace("post ammo elments");
         i = 0;
         while(i < this._elemetns.length)
         {
            _element = this._elemetns[i];
            trace("e:",i,this._elemetns[i],this._elemetns[i].index,this._elemetns[i].pair);
            if(_element.pair != 3 && this._elemetns[i].index == 0)
            {
               getIndexOwned = function(param1:int):Boolean
               {
                  var _loc3_:AmmoShareElement = null;
                  var _loc2_:uint = 0;
                  while(_loc2_ < _elemetns.length)
                  {
                     _loc3_ = _elemetns[_loc2_];
                     trace("CHECK NEW INDEX:",param1,_loc3_.index,_loc3_.name);
                     if(_loc3_.pair != 3 && param1 == _loc3_.index)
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
                  trace("GET NEX INDEX");
                  index_iterator++;
                  new_index = uint(this._ammo_indexes[index_iterator]);
               }
               trace("SET NEX INDEX",new_index);
               _element.index = new_index;
            }
            trace("e:",i,this._elemetns[i],this._elemetns[i].index,_element.name);
            i++;
         }
         ln = this._elemetns.length - 1;
         trace("delete unused -el:",this._elemetns,st_index);
         i = ln;
         while(i > st_index)
         {
            trace("get E:",i,this._elemetns[i]);
            _element = this._elemetns[i];
            if(_element.pair != 3)
            {
               this._items_container.removeContent(_element);
               this._elemetns.splice(i,1);
               trace("delete elemrnt ammo:",i);
            }
            i--;
         }
         trace("delete unused:",_start_elements);
         i = 0;
         while(i < _start_elements.length)
         {
            _element = _start_elements[i];
            trace("delete uneused el:",_element,i,_element.pair);
            if(Boolean(_element) && _element.pair != 3)
            {
               this._items_container.removeContent(_element);
               _start_elements.splice(i,1);
               i--;
            }
            i++;
         }
         trace("create items:");
         i = 0;
         while(i < this._slotsN)
         {
            _element = null;
            trace("add element item",this._slotsN,"index:",i + 13,st_index);
            k = 0;
            while(k < _start_elements.length)
            {
               trace("iterareD:",i,_start_elements[k] ? _start_elements[k].index : "no e",i + 13);
               if(Boolean(_start_elements[k]) && _start_elements[k].index == i + 13)
               {
                  trace("USE THAT ELEMENT");
                  _element = _start_elements[k];
                  break;
               }
               k++;
            }
            if(!_element)
            {
               _element = new SrvAmmoShareElement();
               _element.owner = this;
               _element.slider.addEventListener(SliderEvent.VALUE_CHANGE,this.onChange);
            }
            if(i)
            {
               _element.topTarget = this._elemetns[i - 1 + st_index];
            }
            else
            {
               _element.topTarget = null;
            }
            _element.pair = 3;
            _element.slider.shiftInterval = 8;
            _element.slider.renderer = "ItemBoxCell";
            this._elemetns[i + st_index] = _element;
            _element.y = i * 50;
            _element.index = i + 13;
            _element.group = 2;
            _element.available = this._pocketSize;
            this._items_container.addContent(_element);
            i++;
         }
         ln = int(this._elemetns.length);
         st_index += i;
         i = ln;
         while(i > st_index)
         {
            trace("delete elemrnt item:",i);
            _element = this._elemetns.pop();
            this._items_container.removeContent(_element);
            i--;
         }
         _start_elements.length = 0;
         trace("pre final elments");
         i = 0;
         while(i < this._elemetns.length)
         {
            trace("e:",i,this._elemetns[i],this._elemetns[i].index,this._elemetns[i].pair,this._elemetns[i].topTarget);
            i++;
         }
         this._elemetns.sortOn(["pair","index"],Array.NUMERIC);
         trace("final elments");
         i = 0;
         while(i < this._elemetns.length)
         {
            trace("e:",i,"|",this._elemetns[i],"|",this._elemetns[i].index,"|",this._elemetns[i].pair,"|",this._elemetns[i].topTarget);
            i++;
         }
         pos_y = -1;
         group = 0;
         this.tx_pockets.visible = false;
         this.tx_gunName1.visible = false;
         this.tx_gunName2.visible = false;
         i = 0;
         while(i < this._elemetns.length)
         {
            trace("data reflow",i,this._elemetns[i],_step1,_step2);
            _element = this._elemetns[i];
            if(_element)
            {
               step_y = 40;
               shift_y = 50;
               trace("elements is :",_element.pair,_element.index);
               if(i < _step1)
               {
                  if(group != 1)
                  {
                     pos_y += 1;
                     group = 1;
                     this.tx_gunName1.visible = true;
                     this.tx_gunName1.y = 0;
                  }
                  _element.y = i * step_y + 30;
               }
               else if(i < _step1 + _step2)
               {
                  if(group != 2)
                  {
                     pos_y += 1;
                     group = 2;
                     this.tx_gunName2.visible = true;
                     this.tx_gunName2.y = pos_y * step_y + i * shift_y;
                  }
                  _element.y = pos_y * step_y + i * shift_y + 30;
               }
               else
               {
                  if(group != 3)
                  {
                     pos_y += 1;
                     group = 3;
                     this.tx_pockets.visible = true;
                     this.tx_pockets.y = pos_y * step_y + i * shift_y;
                  }
                  _element.y = pos_y * step_y + i * shift_y + 30;
               }
            }
            i++;
         }
         trace("set elemnts pos");
         i = 0;
         while(i < value.length)
         {
            trace("set Ammo data:",value[i].slot);
            if(value[i].slot != 0)
            {
               j = 0;
               while(j < this._elemetns.length)
               {
                  _element = this._elemetns[j];
                  if(Boolean(_element) && Boolean(value[i].slot == _element.index) && !_element.updated)
                  {
                     if(Boolean(_element.getData()) && (value[i].dictId == _element.getData().uid || value[i].dictId == _element.getData().dictId))
                     {
                        trace("yes, element must be updated");
                        _element.update(value[i]);
                     }
                     else
                     {
                        _element.setData(value[i],true);
                     }
                  }
                  j++;
               }
            }
            i++;
         }
         i = 0;
         while(i < this._elemetns.length)
         {
            _element = this._elemetns[i];
            trace("check elemnt:",_element,_element ? _element.getData() : "null e");
            if(!_element.getData() && _element.pair != 3)
            {
               list = this.getAmmoList(_element.pair,true);
               trace("no elemnt data:",list.length,list[0]);
               if(Boolean(list.length) && Boolean(list[0]))
               {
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
         trace("ammo share setData end");
         this.reflow(null);
         this.onResized();
         this.btn_yes.enabled = false;
      }
   }
}


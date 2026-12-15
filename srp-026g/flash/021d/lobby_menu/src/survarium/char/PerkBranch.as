package survarium.char
{
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.utils.Dictionary;
   import scaleform.clik.controls.Button;
   import scaleform.clik.events.ButtonEvent;
   
   public class PerkBranch extends MovieClip
   {
      
      protected static const PERKS:uint = 35;
      
      protected static const UPGRADES:uint = 20;
      
      protected static var _perkDict:Dictionary = new Dictionary();
      
      public var background:MovieClip;
      
      public var icon:*;
      
      public var index:uint = 0;
      
      public var btn_add:Button;
      
      protected var propDict:Dictionary = new Dictionary();
      
      protected var _shift:int = 5;
      
      protected var _slots:Vector.<BranchSlot> = new Vector.<BranchSlot>();
      
      protected var _data:Object = new Object();
      
      protected var _unlock_function:Function;
      
      protected var _selectIndex:int = 0;
      
      protected var _lastIndex:int = -1;
      
      protected var _reset:Boolean = false;
      
      public function PerkBranch()
      {
         super();
         addEventListener(Event.RENDER,this.configUI);
      }
      
      public function get selectedIndex() : int
      {
         return this._lastIndex;
      }
      
      public function registerTryUnlock(param1:Function) : void
      {
         this._unlock_function = param1;
      }
      
      public function getDiff() : int
      {
         return this._data.opened - this._data.openedOrigin;
      }
      
      public function unlock(param1:int) : void
      {
         if(!this._data)
         {
            return;
         }
         this._data.openedOrigin = param1;
         this._data.opened = param1;
         this._selectIndex = param1;
         this._lastIndex = param1;
         this.setOpened(this._data.opened,true);
      }
      
      public function fillPerks(param1:Array) : void
      {
         var _loc3_:BranchSlotPerk = null;
         var _loc2_:int = 0;
         while(_loc2_ < this._slots.length)
         {
            if(this._slots[_loc2_] is BranchSlotPerk)
            {
               _loc3_ = this._slots[_loc2_] as BranchSlotPerk;
               if(Boolean(_loc3_.data.id) && _loc3_.index <= this._selectIndex)
               {
                  param1.push(uint(_loc3_.data.id));
               }
            }
            _loc2_++;
         }
      }
      
      public function selectPerks(param1:Array) : void
      {
         var _loc3_:BranchSlotPerk = null;
         var _loc4_:Boolean = false;
         var _loc5_:int = 0;
         var _loc6_:Object = null;
         var _loc7_:Object = null;
         var _loc2_:int = 0;
         while(_loc2_ < this._slots.length)
         {
            if(this._slots[_loc2_] is BranchSlotPerk)
            {
               _loc3_ = this._slots[_loc2_] as BranchSlotPerk;
               if(Boolean(_loc3_.data.perks) && Boolean(_loc3_.data.perks.length > 1) && Boolean(_loc3_.data.id))
               {
                  _loc3_.data = _loc3_.data.dataInit;
                  if(_loc3_.data.icon)
                  {
                     _loc3_.data.icon.gotoAndStop(_loc3_.data.id + PERKS);
                  }
                  _loc3_.setMode(BranchSlot.LOCK);
               }
            }
            _loc2_++;
         }
         _loc2_ = 0;
         while(_loc2_ < param1.length)
         {
            if(_perkDict[param1[_loc2_]])
            {
               _loc3_ = _perkDict[param1[_loc2_]];
               if(Boolean(_loc3_.data.perks) && _loc3_.data.perks.length > 1)
               {
                  _loc4_ = false;
                  _loc5_ = 0;
                  while(_loc5_ < _loc3_.data.perks.length)
                  {
                     if(_loc3_.data.perks[_loc5_].id == param1[_loc2_])
                     {
                        _loc4_ = true;
                        _loc6_ = _loc3_.data;
                        _loc7_ = new Object();
                        _loc7_.id = _loc6_.perks[_loc5_].id;
                        _loc7_.name = _loc6_.perks[_loc5_].name;
                        _loc7_.properties = _loc6_.properties;
                        _loc7_.item_description = _loc6_.perks[_loc5_].item_description;
                        _loc7_.perks = _loc6_.perks;
                        _loc7_.dataInit = _loc6_.dataInit;
                        _loc7_.color = _loc6_.color;
                        _loc7_.icon = _loc6_.perks[_loc5_].slotIcon;
                        _loc7_.icon.gotoAndStop(_loc7_.id);
                        _loc7_.defData = _loc7_;
                        _loc3_.data = _loc7_;
                        _loc3_.borderline.gotoAndStop(2 + _loc7_.color);
                        this.clearSubSlots(_loc3_);
                        _loc3_.setMode(BranchSlot.UNLOCK);
                     }
                     _loc5_++;
                  }
               }
            }
            _loc2_++;
         }
      }
      
      public function reset() : void
      {
         if(!this._data)
         {
            return;
         }
         this._reset = true;
         this._data.opened = this._data.openedOrigin;
         this._selectIndex = this._data.opened;
         this._lastIndex = this._data.opened;
         this.setOpened(this._data.opened);
         this._reset = false;
      }
      
      public function getData() : Object
      {
         return this._data;
      }
      
      public function reflow() : void
      {
         this.setOpened(this._data.opened);
      }
      
      public function setData(param1:Object) : void
      {
         var _loc5_:BranchSlot = null;
         var _loc6_:Object = null;
         var _loc7_:int = 0;
         var _loc8_:int = 0;
         var _loc9_:BranchSlotPerk = null;
         var _loc10_:MovieClip = null;
         var _loc11_:Object = null;
         var _loc12_:int = 0;
         var _loc13_:MovieClip = null;
         var _loc14_:MovieClip = null;
         var _loc15_:Object = null;
         var _loc16_:Array = null;
         var _loc17_:int = 0;
         var _loc18_:Object = null;
         this.propDict = new Dictionary();
         this._data = param1;
         if(param1.opened == undefined)
         {
            this._data.opened = 0;
         }
         this._data.openedOrigin = this._data.opened;
         var _loc2_:int = 55;
         var _loc3_:uint = 0;
         var _loc4_:int = 0;
         while(_loc4_ < param1.slots.length)
         {
            if(this._slots.length <= _loc4_ || !this._slots[_loc4_])
            {
               if(param1.slots[_loc4_].perks != undefined)
               {
                  _loc5_ = new BranchPerk();
               }
               else
               {
                  _loc5_ = new BranchSmall();
               }
               this._slots.push(_loc5_);
            }
            else
            {
               _loc5_ = this._slots[_loc4_];
            }
            addChild(_loc5_);
            _loc6_ = new Object();
            _loc6_.name = param1.slots[_loc4_].name;
            _loc6_.properties = param1.slots[_loc4_].properties;
            _loc5_.index = _loc4_;
            _loc7_ = 12;
            _loc8_ = 0;
            while(_loc8_ < _loc6_.properties.length)
            {
               _loc6_.properties[_loc8_].prop_value = Number(_loc6_.properties[_loc8_].prop_value).toFixed(2);
               _loc8_++;
            }
            if(_loc5_ is BranchSlotPerk)
            {
               _loc9_ = _loc5_ as BranchSlotPerk;
               _loc9_.main_slot.gotoAndStop(1);
               _loc10_ = new PerkIcon();
               _loc10_.name = "PerkIconZero";
               if(_loc10_.textfield)
               {
                  _loc10_.textfield.text = param1.slots[_loc4_].id;
               }
               _loc7_ = 72;
               _loc11_ = new Array();
               _loc12_ = 0;
               while(_loc12_ < param1.slots[_loc4_].perks.length)
               {
                  _loc11_[_loc12_] = new Object();
                  _loc11_[_loc12_].id = param1.slots[_loc4_].perks[_loc12_].id;
                  _loc13_ = new PerkIcon();
                  _loc13_.name = "PerkIcon2j" + _loc12_.toString();
                  _loc13_.gotoAndStop(_loc11_[_loc12_].id + PERKS);
                  if(_loc13_.textfield)
                  {
                     _loc13_.textfield.text = String(_loc11_[_loc12_].id);
                  }
                  _loc14_ = new PerkIcon();
                  _loc14_.name = "PerkIcon3j" + _loc12_.toString();
                  _loc14_.gotoAndStop(_loc11_[_loc12_].id + PERKS);
                  if(_loc14_.textfield)
                  {
                     _loc14_.textfield.text = String(_loc11_[_loc12_].id);
                  }
                  _loc11_[_loc12_].target = _loc9_;
                  _loc11_[_loc12_].color = param1.color;
                  _loc11_[_loc12_].icon = _loc13_;
                  _loc11_[_loc12_].slotIcon = _loc14_;
                  _loc11_[_loc12_].item_description = param1.slots[_loc4_].perks[_loc12_].item_description;
                  _loc11_[_loc12_].name = param1.slots[_loc4_].perks[_loc12_].name;
                  _perkDict[_loc11_[_loc12_].id] = _loc9_;
                  _loc12_++;
               }
               _loc6_.perks = _loc11_;
               _loc6_.color = param1.color;
               _loc6_.icon = _loc10_;
               _loc6_.defData = _loc6_;
               if(_loc6_.perks.length > 1)
               {
                  _loc15_ = new Object();
                  _loc6_.icon = null;
                  _loc15_.icon = null;
                  _loc15_.defData = _loc6_;
                  _loc15_.name = _loc6_.name;
                  _loc15_.properties = _loc6_.properties;
                  _loc15_.color = param1.color;
                  _loc15_.perks = _loc11_;
                  _loc15_.dataInit = _loc15_;
                  _loc6_.dataInit = _loc15_;
                  if(_loc9_.borderline)
                  {
                     _loc9_.borderline.gotoAndStop(2);
                  }
                  if(_loc9_.main_slot)
                  {
                     _loc9_.main_slot.gotoAndStop(1);
                  }
                  if(_loc9_.main_slot.perk_1_slot)
                  {
                     _loc9_.main_slot.perk_1_slot.index = _loc9_.index;
                     _loc9_.main_slot.perk_1_slot.setData(_loc6_.perks[0]);
                  }
                  if(_loc9_.main_slot.perk_2_slot)
                  {
                     _loc9_.main_slot.perk_2_slot.index = _loc9_.index;
                     _loc9_.main_slot.perk_2_slot.setData(_loc6_.perks[1]);
                  }
               }
               else if(_loc9_.main_slot)
               {
                  _loc9_.main_slot.gotoAndStop(2);
               }
               if(Boolean(param1.slots[_loc4_].perks) && param1.slots[_loc4_].perks.length == 1)
               {
                  _loc9_.data = _loc6_.perks[0];
               }
               else
               {
                  _loc9_.data = _loc6_;
               }
            }
            else
            {
               _loc16_ = _loc6_.properties;
               _loc17_ = 0;
               while(_loc17_ < _loc16_.length)
               {
                  _loc18_ = _loc16_[_loc17_];
                  if(this.propDict[_loc18_.prop_icon] == undefined)
                  {
                     this.propDict[_loc18_.prop_icon] = 0;
                  }
                  this.propDict[_loc18_.prop_icon] += Number(_loc18_.prop_value);
                  _loc18_.prop_value = this.propDict[_loc18_.prop_icon];
                  _loc17_++;
               }
               _loc5_.data = _loc6_;
               _loc3_++;
               (_loc5_ as BranchSlotCell).iconId = _loc3_ + UPGRADES * this.index;
            }
            _loc5_.x = _loc2_ + (_loc6_.perks ? 1 : 0);
            _loc2_ += _loc7_ + this._shift;
            this.background.width = _loc2_;
            _loc4_++;
         }
      }
      
      public function anyChanges() : Boolean
      {
         var _loc2_:BranchSlot = null;
         var _loc1_:int = 0;
         while(_loc1_ < this._slots.length)
         {
            _loc2_ = this._slots[_loc1_];
            if(_loc2_.unlocked || Boolean(_loc2_.data && _loc2_.data.perks && _loc2_.data.perks.length > 1) && Boolean(_loc2_.data.id != _loc2_.data.defData.id))
            {
               return true;
            }
            _loc1_++;
         }
         return false;
      }
      
      protected function configUI(param1:Event) : void
      {
         addEventListener(MouseEvent.CLICK,this.tryUnlockSlot);
         addEventListener(MouseEvent.MOUSE_MOVE,this.trySelectSlot);
         addEventListener(MouseEvent.ROLL_OUT,this.tryDeselectSlot);
         if(this.btn_add)
         {
            this.btn_add.addEventListener(ButtonEvent.CLICK,this.addPerk);
         }
      }
      
      protected function clearSubSlots(param1:BranchSlotPerk) : void
      {
      }
      
      protected function addPerk(param1:Event) : void
      {
         this._lastIndex = this._data.opened + 1;
         this._data.opened = this._lastIndex;
         this._selectIndex = this._lastIndex;
         this._unlock_function();
         this.setOpened(this._data.opened);
         (parent as CharWindow).checkButton();
      }
      
      protected function onDispatch(param1:Event = null) : void
      {
         if(this._lastIndex != this._data.opened || this._lastIndex != -1)
         {
            dispatchEvent(new Event(Event.CHANGE));
         }
         removeEventListener(Event.RENDER,this.onDispatch);
      }
      
      protected function setOpened(param1:int, param2:Boolean = false) : void
      {
         var _loc4_:BranchSlot = null;
         var _loc5_:Boolean = false;
         if(!this._data || !(parent as CharWindow))
         {
            return;
         }
         if(!param2)
         {
            addEventListener(Event.RENDER,this.onDispatch);
         }
         if(this._lastIndex == -1)
         {
            this._lastIndex = param1;
         }
         if(this._data.opened == this._slots.length || !(parent as CharWindow).points_aviable)
         {
            this.btn_add.enabled = false;
         }
         else
         {
            this.btn_add.enabled = true;
         }
         var _loc3_:int = 0;
         while(_loc3_ < this._slots.length)
         {
            _loc4_ = this._slots[_loc3_];
            _loc4_.mouseEnabled = true;
            _loc5_ = _loc4_ is BranchSlotPerk && Boolean(_loc4_.data.defData) && Boolean(_loc4_.data.defData.perks) && _loc4_.data.defData.perks.length > 1;
            if(_loc4_ is BranchSlotPerk && (this._reset || _loc3_ >= this._selectIndex) && _loc5_)
            {
               if(Boolean(_loc4_.data.defData) && _loc4_.data.defData != _loc4_.data)
               {
                  _loc4_.setMode(BranchSlot.LOCK);
               }
            }
            if(_loc3_ < this._data.openedOrigin)
            {
               _loc4_.setMode(BranchSlot.UNLOCK);
            }
            else if(_loc3_ < param1)
            {
               _loc4_.setMode(BranchSlot.OPEN);
            }
            else if(_loc3_ < this._data.opened + (parent as CharWindow).points_aviable)
            {
               _loc4_.setMode(BranchSlot.AVAILABLE);
            }
            else
            {
               _loc4_.setMode(BranchSlot.LOCK);
            }
            _loc3_++;
         }
      }
      
      protected function tryDeselectSlot(param1:MouseEvent = null) : void
      {
         this._data.opened = Math.max(this._selectIndex,this._data.openedOrigin);
         this._lastIndex = this._data.opened;
         this.setOpened(this._data.opened);
      }
      
      protected function trySelectSlot(param1:MouseEvent = null) : void
      {
         if(!param1.target)
         {
            return;
         }
         var _loc2_:Object = param1.target;
         if(_loc2_.name == "main_slot")
         {
            _loc2_ = _loc2_.parent;
         }
         if(!this._data || !(_loc2_ is BranchSlot))
         {
            return;
         }
         var _loc3_:int = Math.min(this._data.openedOrigin + this._data.opened - this._data.openedOrigin + (parent as CharWindow).points_aviable,Math.max(this._data.openedOrigin,_loc2_.index + 1));
         if(this._lastIndex == _loc3_)
         {
            return;
         }
         this._lastIndex = _loc3_;
         if(_loc2_.index < this._data.openedOrigin)
         {
            _loc3_ = this._selectIndex;
         }
         this.setOpened(_loc3_);
      }
      
      protected function tryUnlockSlot(param1:MouseEvent = null) : void
      {
         var _loc3_:BranchSlotPerk = null;
         var _loc4_:Object = null;
         var _loc5_:Object = null;
         if(!this._data)
         {
            return;
         }
         var _loc2_:Boolean = false;
         if(param1.target is BranchSlotPerk)
         {
            _loc3_ = param1.target as BranchSlotPerk;
            if(Boolean(_loc3_.data && _loc3_.enabled && !_loc3_.data.perks) && Boolean(_loc3_.data.target != _loc3_) && _loc3_.data.id != undefined)
            {
               _loc2_ = true;
               _loc4_ = new Object();
               _loc5_ = _loc3_.data.target;
               _loc4_.id = _loc3_.data.id;
               _loc4_.name = _loc3_.data.name;
               _loc4_.properties = _loc3_.data.properties;
               _loc4_.item_description = _loc3_.data.item_description;
               _loc4_.perks = _loc5_.data.perks;
               _loc4_.color = _loc3_.data.color;
               _loc4_.icon = _loc3_.data.slotIcon;
               _loc4_.dataInit = _loc5_.data.dataInit;
               _loc4_.defData = _loc5_.data.defData;
               _loc4_.target = _loc3_.data.target;
               _loc5_.setData(_loc4_);
               (parent as CharWindow).checkButton();
               if(_loc4_.target.main_slot)
               {
                  this.clearSubSlots(_loc5_ as BranchSlotPerk);
                  (_loc5_ as BranchSlotPerk).setMode(BranchSlot.UNLOCK);
                  if(_loc4_.icon)
                  {
                     _loc4_.icon.gotoAndStop(_loc4_.id);
                  }
                  if(_loc4_.target.borderline)
                  {
                     _loc4_.target.borderline.gotoAndStop(2 + _loc4_.color);
                  }
               }
               if(this._data.opened <= _loc5_.index)
               {
                  this._lastIndex = _loc5_.index + 1;
                  this._data.opened = this._lastIndex;
                  this._selectIndex = this._lastIndex;
                  this._unlock_function();
                  this.setOpened(this._data.opened);
                  this.trySelectSlot(param1);
                  (parent as CharWindow).checkButton();
               }
            }
         }
         if(!_loc2_)
         {
            if(this._data.opened == this._lastIndex)
            {
               return;
            }
            this._data.opened = this._lastIndex;
            this._selectIndex = this._lastIndex;
            this._unlock_function();
            this.setOpened(this._data.opened);
            this.trySelectSlot(param1);
            (parent as CharWindow).checkButton();
         }
      }
   }
}


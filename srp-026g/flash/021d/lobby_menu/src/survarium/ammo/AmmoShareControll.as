package survarium.ammo
{
   import flash.display.Sprite;
   import flash.events.Event;
   import scaleform.clik.interfaces.IDataProvider;
   import scaleform.gfx.MouseEventEx;
   import survarium.controls.GangShop;
   import survarium.controls.InventoryList;
   import survarium.controls.PlayerProfile;
   import survarium.core.Icon;
   import survarium.paperdoll.PaperDoll;
   
   public class AmmoShareControll extends Sprite
   {
      
      protected static var _itemsAutoBuy:Array = [];
      
      protected var _targetSlots:Array = new Array();
      
      protected var _targetId:int = -1;
      
      protected var _compassionItems:Array = new Array();
      
      protected var _inventory:InventoryList;
      
      protected var _shop:GangShop;
      
      protected var _slotsN:int = 0;
      
      protected var _slotsA:int = 0;
      
      protected var _totalAmmo1:Number = 0;
      
      protected var _totalAmmo2:Number = 0;
      
      protected var _activeIndex:int = -1;
      
      protected var _min_slot_1:uint;
      
      protected var _min_slot_2:uint;
      
      protected var _pdData:Array;
      
      protected var _softUpdate:Boolean = false;
      
      protected var _foundItems:Object;
      
      public function AmmoShareControll()
      {
         super();
      }
      
      public function setSlotTarget(param1:uint, param2:Array = null) : void
      {
         if(param2)
         {
            this._targetSlots.push({
               "weapon_slot":param1,
               "ammo_slots":param2
            });
         }
         else
         {
            this._targetSlots.push({
               "weapon_slot":param1,
               "ammo_slots":[]
            });
         }
      }
      
      public function registerShop(param1:GangShop) : void
      {
         this._shop = param1;
         if(this._shop)
         {
            this._shop.addEventListener(Event.CHANGE,this.update);
         }
      }
      
      public function registerInventory(param1:*) : void
      {
         this._inventory = param1;
         this._inventory.addEventListener(Event.CHANGE,this.update);
      }
      
      public function openSlots(param1:int, param2:int) : void
      {
         this._slotsN = param1;
         param2 = param2;
      }
      
      public function hideShareComponent() : void
      {
         var _loc1_:AmmoShare = AmmoShare.getInstance();
         if(Boolean(_loc1_) && Boolean(_loc1_.parent))
         {
            _loc1_.closePopup();
         }
      }
      
      public function fillItems(param1:Array) : void
      {
         _itemsAutoBuy = param1;
         var _loc2_:PlayerProfile = this.parent.parent as PlayerProfile;
         var _loc3_:AmmoShareLite = _loc2_.get_ammo_share();
         if(_loc3_.parent)
         {
            this.update();
         }
         _loc2_.checkbox_autobuy.selected = param1.length != 0;
      }
      
      public function setMinimumAmmo(param1:uint, param2:uint) : void
      {
         this._min_slot_1 = param1;
         this._min_slot_2 = param2;
      }
      
      public function reflow(param1:Event = null, param2:String = "null", param3:int = -2) : void
      {
         this._activeIndex = param3 != -2 ? param3 : (parent as PaperDoll).selectedIndex;
         var _loc4_:AmmoShareLite = AmmoShareLite.getInstance();
         _loc4_.activeIndex = this._activeIndex;
         _loc4_.reflowElements();
      }
      
      public function update(param1:Event = null, param2:String = "null") : String
      {
         trace("updateShareComponent::",param1 ? param1.target : "no_target",param2);
         if(Boolean(param1) && param1.target == this._inventory)
         {
            this._softUpdate = true;
         }
         else
         {
            this._softUpdate = false;
         }
         if(!hasEventListener(Event.RENDER))
         {
            addEventListener(Event.RENDER,this._update);
         }
         return "false";
      }
      
      public function updatePaperDollData(param1:IDataProvider, param2:Array) : void
      {
         if(this._pdData)
         {
            this._pdData.length = 0;
         }
         this._pdData = new Array();
         var _loc3_:uint = 0;
         while(_loc3_ < param1.length)
         {
            this._pdData[param1[_loc3_].slotId] = param1[_loc3_];
            _loc3_++;
         }
         _loc3_ = 0;
         while(_loc3_ < param2.length)
         {
            if(!this._pdData[param2[_loc3_].index])
            {
               this._pdData[param2[_loc3_].index] = {"index":param2[_loc3_].index};
            }
            else
            {
               this._pdData[param2[_loc3_].index].index = param2[_loc3_].index;
            }
            _loc3_++;
         }
      }
      
      protected function showShareComponent(param1:MouseEventEx = null) : void
      {
         var _loc9_:Object = null;
         var _loc10_:int = 0;
         var _loc11_:Object = null;
         trace("showShareComponent:",param1);
         this._activeIndex = (parent as PaperDoll).selectedIndex;
         var _loc2_:uint = this._min_slot_1;
         var _loc3_:uint = this._min_slot_2;
         if(!this._targetSlots.length)
         {
            return;
         }
         this._totalAmmo1 = 0;
         this._totalAmmo2 = 0;
         this._compassionItems.length = 0;
         this._inventory.forEachItem(this.findAviableItems);
         this._foundItems = new Object();
         this._shop.forEachItem(this.findAviableItems);
         var _loc4_:PlayerProfile = this.parent.parent as PlayerProfile;
         var _loc5_:AmmoShareLite = _loc4_.get_ammo_share();
         trace("setAmmoActiveIndex:",this._activeIndex,_loc5_.activeIndex);
         _loc5_.aviableWeight = PlayerProfile.getWeightMax() - PlayerProfile.getWeightCurrent();
         _loc5_.ammoBags = PlayerProfile.getAmmoBags();
         _loc5_.pocketSize = PlayerProfile.getPocketSize();
         trace("ammoShare::",_loc5_,"founded:",this._compassionItems,"shop:",this._shop);
         trace("calc_free_weight:",_loc5_.aviableWeight,PlayerProfile.getWeightCurrent());
         var _loc6_:int = 0;
         while(_loc6_ < this._targetSlots.length)
         {
            if(_loc6_ != 1)
            {
               _loc9_ = this._pdData[this._targetSlots[_loc6_].weapon_slot];
               if((Boolean(_loc9_)) && Boolean(_loc9_.id))
               {
                  if(this._targetSlots[_loc6_].ammo_slots.length)
                  {
                     _loc10_ = 0;
                     while(_loc10_ < this._targetSlots[_loc6_].ammo_slots.length)
                     {
                        _loc11_ = this._pdData[this._targetSlots[_loc6_].ammo_slots[_loc10_]];
                        if((Boolean(_loc11_)) && Boolean(_loc11_.id))
                        {
                           _loc5_.aviableWeight += _loc11_.condition_or_stack / _loc11_.clip_size * _loc11_.weight;
                        }
                        _loc10_++;
                     }
                  }
                  else
                  {
                     _loc5_.aviableWeight += _loc9_.weight * _loc9_.condition_or_stack;
                  }
               }
            }
            _loc6_++;
         }
         trace("calc_free_weight_end:",_loc5_.aviableWeight,PlayerProfile.getWeightCurrent());
         var _loc7_:Object = this._pdData[this._targetSlots[0].weapon_slot];
         var _loc8_:Object = this._pdData[this._targetSlots[1].weapon_slot];
         if(Boolean(_loc7_ && _loc7_.dictId != undefined) && Boolean(_loc8_) && _loc8_.dictId != undefined)
         {
            if(PaperDoll.isSame(_loc7_.dictId,_loc8_.dictId))
            {
               _loc5_.setShared(true);
            }
         }
         else
         {
            _loc5_.setShared(false);
         }
         _loc5_.setSlots(this._slotsN);
         _loc5_.setData(this._compassionItems,true,this._softUpdate);
         _loc5_.setMinimumAmmo(_loc2_,_loc3_);
         _loc5_.setProfileId(_loc4_.profileId);
      }
      
      protected function _update(param1:Event = null) : void
      {
         var _loc9_:Object = null;
         var _loc10_:int = 0;
         var _loc11_:Object = null;
         var _loc12_:Number = NaN;
         this._activeIndex = (parent as PaperDoll).selectedIndex;
         removeEventListener(Event.RENDER,this._update);
         if(!this._targetSlots || !this._pdData)
         {
            return;
         }
         var _loc2_:Number = PlayerProfile.getWeightMax() - PlayerProfile.getWeightCurrent();
         var _loc3_:Number = 0;
         var _loc4_:Number = 0;
         var _loc5_:int = 0;
         while(_loc5_ < this._targetSlots.length)
         {
            _loc9_ = this._pdData[this._targetSlots[_loc5_].weapon_slot];
            _loc10_ = 0;
            while(_loc10_ < this._targetSlots[_loc5_].ammo_slots.length)
            {
               _loc11_ = this._pdData[this._targetSlots[_loc5_].ammo_slots[_loc10_]];
               if(Boolean((_loc11_) && _loc11_.id) && Boolean(_loc9_) && PaperDoll.getPair(_loc11_.dictId,_loc9_.dictId))
               {
                  _loc12_ = Number(_loc11_.condition_or_stack);
                  _loc2_ += _loc12_;
                  _loc3_ += _loc12_;
               }
               if(_loc5_ == 0 && _loc10_ == this._targetSlots[_loc5_].ammo_slots.length - 1)
               {
                  _loc4_ = _loc3_;
               }
               _loc10_++;
            }
            _loc5_++;
         }
         var _loc6_:PlayerProfile = this.parent.parent as PlayerProfile;
         var _loc7_:AmmoShareLite = _loc6_.get_ammo_share();
         var _loc8_:Boolean = false;
         this.showShareComponent();
         if(parent)
         {
            if(parent["slotWpn1"].data)
            {
               parent["textField_ammo_1"].text = String(_loc4_) + "/" + String(this._totalAmmo1);
            }
            else
            {
               parent["textField_ammo_1"].text = "";
            }
            if(parent["slotWpn2"].data)
            {
               parent["textField_ammo_2"].text = String(_loc3_ - _loc4_) + "/" + String(_loc7_.getShared() ? this._totalAmmo1 : this._totalAmmo2);
            }
            else
            {
               parent["textField_ammo_2"].text = "";
            }
         }
         dispatchEvent(new Event(Event.CHANGE,true));
         trace("ammoASC:",this._totalAmmo1 + this._totalAmmo2,"sh:",_loc7_.getShared(),_loc4_,"mo:",this._totalAmmo1,this._totalAmmo2,_loc3_,_loc2_,_loc3_ / _loc2_ * 100,int(_loc3_ / _loc2_ * 100).toString() + "%","\n");
      }
      
      protected function findAviableItems(param1:Object = null) : void
      {
         var _loc4_:Boolean = false;
         var _loc5_:Object = null;
         var _loc6_:Boolean = false;
         var _loc7_:int = 0;
         var _loc8_:int = 0;
         var _loc9_:int = 0;
         var _loc10_:Sprite = null;
         var _loc11_:Number = NaN;
         var _loc12_:Boolean = false;
         var _loc13_:Object = null;
         var _loc14_:int = 0;
         var _loc15_:Object = null;
         if(!this._pdData)
         {
            return;
         }
         if(!param1.is_stack)
         {
            return;
         }
         var _loc2_:int = int(this._targetSlots.length);
         var _loc3_:int = 0;
         while(true)
         {
            if(_loc3_ >= _loc2_)
            {
               return;
            }
            _loc4_ = this._targetSlots[_loc3_].ammo_slots.length == 0;
            if(Boolean(this._pdData[this._targetSlots[_loc3_].weapon_slot].dictId) || _loc4_)
            {
               _loc5_ = this._pdData[this._targetSlots[_loc3_].weapon_slot];
               if(!_loc4_)
               {
                  this._targetId = _loc5_.dictId;
                  _loc6_ = PaperDoll.getPair(param1.dictId,this._targetId);
               }
               else
               {
                  this._targetId = _loc5_.index;
                  _loc6_ = PaperDoll.getSlotPair(param1.category,this._targetId);
               }
               if(_loc6_)
               {
                  _loc7_ = 0;
                  _loc8_ = 0;
                  while(_loc8_ < this._compassionItems.length)
                  {
                     if(this._compassionItems[_loc8_].dictId == param1.dictId)
                     {
                        if(this._compassionItems[_loc8_].canBuy == false && param1.canBuy == true || this._compassionItems[_loc8_].canBuy == undefined)
                        {
                           this._compassionItems[_loc8_].canBuy = param1.canBuy;
                        }
                        return;
                     }
                     _loc8_++;
                  }
                  _loc9_ = int(param1.condition_or_stack);
                  if(!_loc4_)
                  {
                     _loc14_ = 0;
                     while(_loc14_ < this._targetSlots[_loc3_].ammo_slots.length)
                     {
                        _loc15_ = this._pdData[this._targetSlots[_loc3_].ammo_slots[_loc14_]];
                        if((Boolean(_loc15_)) && Boolean(param1.id != undefined) && param1.id == _loc15_.id)
                        {
                           _loc7_ = int(this._targetSlots[_loc3_].ammo_slots[_loc14_]);
                           _loc9_ = int(_loc15_.condition_or_stack);
                           break;
                        }
                        _loc9_ = 0;
                        _loc14_++;
                     }
                     break;
                  }
                  if(Boolean(_loc5_) && Boolean(param1.id != undefined) && param1.id == _loc5_.id)
                  {
                     _loc7_ = int(this._targetSlots[_loc3_].weapon_slot);
                     _loc9_ = int(_loc5_.condition_or_stack);
                     break;
                  }
                  if(_loc3_ == _loc2_ - 1)
                  {
                     _loc7_ = 0;
                     break;
                  }
               }
            }
            _loc3_++;
         }
         if(!_loc4_ && Boolean(param1.condition_or_stack))
         {
            if(_loc3_ == 0)
            {
               this._totalAmmo1 += param1.condition_or_stack;
            }
            else
            {
               this._totalAmmo2 += param1.condition_or_stack;
            }
         }
         if(param1.clip_size == undefined)
         {
            param1.clip_size = 1;
         }
         if(param1.condition_or_stack == undefined)
         {
            param1.condition_or_stack = 0;
         }
         if(param1.id == undefined)
         {
            param1.id = -1;
         }
         if(param1.icon == undefined)
         {
            param1.icon = -1;
         }
         if(param1.icon)
         {
            _loc10_ = (param1.icon as Icon).clone();
         }
         else
         {
            _loc10_ = new Sprite();
         }
         _loc11_ = 1;
         if(param1.clips_in_bag)
         {
            _loc11_ = Number(param1.clips_in_bag);
         }
         else if(param1.quick_slot_item_size)
         {
            _loc11_ = 1 / param1.quick_slot_item_size;
         }
         _loc12_ = false;
         _loc14_ = 0;
         while(_loc14_ < _itemsAutoBuy.length)
         {
            _loc12_ = _itemsAutoBuy[_loc14_] == param1.id;
            if(_loc12_)
            {
               break;
            }
            _loc14_++;
         }
         _loc13_ = {
            "name":param1.name,
            "dictId":param1.dictId,
            "category":param1.category,
            "id":param1.id,
            "itemId":param1.id,
            "slotId":param1.slotId,
            "icon":_loc10_,
            "dragIcon":_loc10_,
            "is_stack":param1.is_stack,
            "condition_or_stack":param1.condition_or_stack,
            "item_description":param1.item_description,
            "start_stack":_loc9_,
            "properties":param1.properties,
            "clip_size":param1.clip_size,
            "weight":param1.weight,
            "slot":_loc7_,
            "weapon_target":Math.min(_loc3_ + 1,3),
            "cost":param1.cost,
            "dragEnabled":false,
            "clips_in_bag":_loc11_,
            "auto_buy":_loc12_,
            "lock_text":param1.lock_text,
            "lock_text2":param1.lock_text2,
            "canBuy":param1.canBuy
         };
         trace("control_add_item:",param1.name,param1.id,_loc13_.canBuy,"st:",_loc7_,"count:",_loc9_,"compare:",_loc4_,param1.dictId,_loc7_,_loc13_.weapon_target,"cl:",_loc13_.clips_in_bag,_loc13_.start_stack,_loc12_);
         this._compassionItems.push(_loc13_);
      }
   }
}


package survarium.paperdoll
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.text.TextField;
   import flash.utils.Dictionary;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.ListEvent;
   import scaleform.clik.interfaces.IDataProvider;
   import scaleform.clik.interfaces.IListItemRenderer;
   import scaleform.gfx.MouseEventEx;
   import survarium.ammo.AmmoShareControll;
   import survarium.controls.GangShop;
   import survarium.controls.InventoryList;
   import survarium.controls.PlayerProfile;
   import survarium.controls.ProfileList;
   import survarium.controls.SrvContextMenu;
   import survarium.data.LocalizationData;
   
   public class PaperDoll extends UIComponent
   {
      
      protected static var _slots:Array;
      
      protected static var _slotAgreements:Object = {
         "slotHead":[1],
         "slotMask":[2],
         "slotBody":[3],
         "slotBack":[7],
         "slotLegs":[4],
         "slotArms":[5],
         "slotFoot":[6],
         "slotWpn1":[8],
         "slotWpn1A1":[9],
         "slotWpn1A2":[9],
         "slotWpn2":[8],
         "slotWpn2A1":[9],
         "slotWpn2A2":[9],
         "slotQck1":[10],
         "slotQck2":[10],
         "slotQck3":[10],
         "slotQck4":[10],
         "slotQck5":[10],
         "slotQck6":[10],
         "slotWpn5":[9],
         "slotWpn6":[9],
         "slotWpn7":[9],
         "slotWpn8":[9]
      };
      
      protected static var _itemsAgreements:Dictionary = new Dictionary();
      
      public var current_relocate_object:Object;
      
      public var labelText:TextField;
      
      protected var _inventory:InventoryList;
      
      protected var _shop:GangShop;
      
      protected var _shareMode:Boolean = false;
      
      protected var _ammo_indexes:Array = [8,9,11,12,19,20,21,22];
      
      protected var _ammo1_indexes:Array = [8,9,11];
      
      protected var _ammo2_indexes:Array = [12,19,20];
      
      protected var _last_slot:PaperDollSlot;
      
      protected var _min_slot_1:uint;
      
      protected var _min_slot_2:uint;
      
      protected var _last_name:String = "slotWpn1";
      
      protected var _dataProvider:IDataProvider;
      
      protected var _slotNames:Array = ["slotHead","slotMask","slotBody","slotBack","slotLegs","slotArms","slotFoot","slotWpn1","slotWpn1A1","slotWpn1A2","slotWpn2","slotWpn2A1","slotWpn2A2","slotQck1","slotQck2","slotQck3","slotQck4","slotQck5","slotQck6","slotWpn5","slotWpn6","slotWpn7","slotWpn8"];
      
      protected var _slotTypes:Array = ["head","mask","torso","back","legs","hands","foot","weapon","ammo","ammo","weapon","ammo","ammo","slot","slot","slot","slot","slot","slot"];
      
      protected var _slotLabels:Array = ["pd_head","pd_mask","pd_torso","pd_back","pd_legs","pd_hands","pd_foot","pd_weapon","pd_ammo","pd_ammo","pd_weapon","pd_ammo","pd_ammo","pd_artifact","pd_artifact","pd_artifact","pd_artifact","pd_artifact","pd_artifact","pd_ammo","pd_ammo","pd_ammo","pd_ammo"];
      
      protected var _slotSearch:Array = ["slotWpn1","slotWpn2","slotHead","slotMask","slotBody","slotBack","slotLegs","slotArms","slotFoot"];
      
      protected var _slots_index:Array = ["slotWpn1","slotWpn2","slotQck1","slotQck2","slotQck3","slotQck4","slotQck5","slotQck6"];
      
      public var textField_ammo_1:TextField;
      
      public var textField_ammo_2:TextField;
      
      public var itemProfileList:ProfileList;
      
      public var back:*;
      
      public var share_ammo:AmmoShareControll;
      
      public var textFieldFaction:TextField;
      
      public var faction_icon:MovieClip;
      
      public var hintButton:Button;
      
      protected var _slotsN:int = 0;
      
      protected var _slotsA:int = 0;
      
      protected var _contextIndex:int = -1;
      
      public function PaperDoll()
      {
         super();
      }
      
      public static function getPair(param1:int, param2:int) : Boolean
      {
         var _loc3_:Boolean = false;
         if(Boolean(_itemsAgreements[param1] as Array) && (_itemsAgreements[param1] as Array).indexOf(param2) != -1)
         {
            return true;
         }
         if(Boolean(_itemsAgreements[param2] as Array) && (_itemsAgreements[param2] as Array).indexOf(param1) != -1)
         {
            return true;
         }
         return false;
      }
      
      public static function getSlotPair(param1:int, param2:int) : Boolean
      {
         if((_slotAgreements[_slots[param2].name] as Array).indexOf(param1) != -1)
         {
            return true;
         }
         return false;
      }
      
      public static function isSame(param1:int, param2:int) : Boolean
      {
         var _loc3_:Array = getList(param1);
         var _loc4_:Array = getList(param2);
         if(_loc3_.length != _loc4_.length)
         {
            return false;
         }
         var _loc5_:int = 0;
         while(_loc5_ < _loc3_.length)
         {
            if(_loc3_[_loc5_] != _loc4_[_loc5_])
            {
               return false;
            }
            _loc5_++;
         }
         return true;
      }
      
      public static function getList(param1:int) : Array
      {
         var _loc3_:Array = null;
         var _loc4_:String = null;
         var _loc5_:int = 0;
         var _loc2_:Array = new Array();
         if(_itemsAgreements[param1] != undefined)
         {
            _loc3_ = _itemsAgreements[param1];
            _loc5_ = 0;
            while(_loc5_ < _loc3_.length)
            {
               _loc2_.push(_loc3_[_loc5_]);
               _loc5_++;
            }
         }
         for(_loc4_ in _itemsAgreements)
         {
            if(_loc4_ != param1.toString())
            {
               _loc3_ = _itemsAgreements[_loc4_];
               if(_loc3_.indexOf(param1) != -1)
               {
                  _loc2_.push(int(_loc4_));
               }
            }
         }
         _loc2_.sort(Array.NUMERIC);
         return _loc2_;
      }
      
      override protected function initialize() : void
      {
         super.initialize();
         _slots = [];
         tabEnabled = tabChildren = false;
         this.textField_ammo_1.visible = false;
         this.textField_ammo_2.visible = false;
         this.faction_icon.gotoAndStop(1);
         this.faction_icon.visible = this.textFieldFaction.visible = false;
      }
      
      public function set active_faction_name(param1:String) : void
      {
         this.textFieldFaction.text = param1;
         this.hintButton.data = {"name":LocalizationData.getName("faction_equipped_text") + " " + param1};
      }
      
      public function set active_faction(param1:int) : void
      {
         if(param1 != 0)
         {
            this.faction_icon.gotoAndStop(param1 + 1);
         }
         else
         {
            this.faction_icon.gotoAndStop(1);
         }
      }
      
      public function get dataProvider() : IDataProvider
      {
         return this._dataProvider;
      }
      
      public function set dataProvider(param1:IDataProvider) : void
      {
         if(this._dataProvider == param1)
         {
            return;
         }
         if(this._dataProvider != null)
         {
            this._dataProvider.removeEventListener(Event.CHANGE,this.handleDataChange,false);
         }
         this._dataProvider = param1;
         if(this._dataProvider == null)
         {
            return;
         }
         this._dataProvider.addEventListener(Event.CHANGE,this.handleDataChange,false,0,true);
         this.share_ammo.updatePaperDollData(this._dataProvider,_slots);
         this.share_ammo.update(null,"paperdoll");
         invalidateData();
      }
      
      public function get selectedIndex() : int
      {
         return this._slots_index.indexOf(this._last_name);
      }
      
      public function getSlotAt(param1:int) : PaperDollSlot
      {
         return _slots[param1];
      }
      
      public function getSlot(param1:Object) : int
      {
         var _loc3_:uint = 0;
         var _loc4_:PaperDollSlot = null;
         var _loc5_:int = 0;
         var _loc2_:int = 0;
         while(_loc2_ < _slots.length)
         {
            _loc3_ = uint(param1.category);
            if((_slotAgreements[_slots[_loc2_].name] as Array).indexOf(_loc3_) != -1)
            {
               if(_loc3_ == 10 || _loc3_ == 11)
               {
                  _loc5_ = 13;
                  if(_loc5_ < _slots.length)
                  {
                     if(_slots[_loc5_].data != null)
                     {
                        _loc4_ = _slots[_loc5_];
                        return _loc5_;
                     }
                     _loc4_ = _slots[13];
                     return 13;
                  }
               }
               _loc4_ = _slots[_loc2_];
               if(_loc4_.highlighted)
               {
                  return _loc2_;
               }
            }
            _loc2_++;
         }
         return -1;
      }
      
      override public function toString() : String
      {
         return "[PaperDoll " + name + "]";
      }
      
      public function setFillArray(param1:Array) : void
      {
         this.share_ammo.fillItems(param1);
      }
      
      public function setMinimumAmmo(param1:uint, param2:uint) : void
      {
         this._min_slot_1 = param1;
         this._min_slot_2 = param2;
         this.share_ammo.setMinimumAmmo(this._min_slot_1,this._min_slot_2);
      }
      
      public function setItemsCompatibility(param1:Array) : void
      {
         var _loc3_:Object = null;
         var _loc2_:int = 0;
         while(_loc2_ < param1.length)
         {
            _loc3_ = param1[_loc2_];
            if(!_itemsAgreements[_loc3_.first_item_dict_id])
            {
               _itemsAgreements[_loc3_.first_item_dict_id] = new Array();
            }
            _itemsAgreements[_loc3_.first_item_dict_id].push(_loc3_.second_item_dict_id);
            _loc2_++;
         }
      }
      
      public function setSlotsRestrictions(param1:Array) : void
      {
         var _loc2_:String = null;
         var _loc3_:int = 0;
         var _loc4_:Object = null;
         for(_loc2_ in _slotAgreements)
         {
            _slotAgreements[_loc2_] = new Array();
         }
         _loc3_ = 0;
         while(_loc3_ < param1.length)
         {
            _loc4_ = param1[_loc3_];
            _slotAgreements[this._slotNames[_loc4_.slot_id]].push(_loc4_.category_id);
            _loc3_++;
         }
      }
      
      public function getPair(param1:int, param2:int) : Boolean
      {
         return PaperDoll.getPair(param1,param2);
      }
      
      public function registerInventory(param1:InventoryList) : void
      {
         this._inventory = param1;
      }
      
      public function registerShop(param1:GangShop) : void
      {
         this._shop = param1;
      }
      
      public function openSlots(param1:int, param2:int) : void
      {
         this.share_ammo.openSlots(param1,param2);
         this._slotsN = param1;
         this._slotsA = param2;
         invalidateData();
      }
      
      public function getWeaponComp(param1:int) : Boolean
      {
         var _loc3_:PaperDollSlot = null;
         var _loc2_:int = 0;
         while(_loc2_ < 2)
         {
            _loc3_ = _loc2_ == 0 ? _slots[7] : _slots[10];
            if(Boolean(_loc3_.data) && Boolean(_itemsAgreements[param1] as Array) && (_itemsAgreements[param1] as Array).indexOf(_loc3_.data.dictId) != -1)
            {
               return true;
            }
            _loc2_++;
         }
         return false;
      }
      
      public function selectAgeements(param1:int, param2:int, param3:Boolean = false, param4:Boolean = false) : void
      {
         var _loc7_:Boolean = false;
         var _loc8_:PaperDollSlot = null;
         var _loc9_:Boolean = false;
         trace("selectAgeements",param1,param2,param3);
         if(!enabled)
         {
            return;
         }
         var _loc5_:Boolean = false;
         var _loc6_:int = 0;
         while(_loc6_ < _slots.length)
         {
            _loc7_ = false;
            if(Boolean(_slotAgreements[_slots[_loc6_].name]) && Boolean((_slotAgreements[_slots[_loc6_].name] as Array).indexOf(param1) != -1) && Boolean(_slots[_loc6_].enabled))
            {
               if(param1 == 9 || param1 == 18 || param1 == 19 || param1 == 20 || param1 == 21)
               {
                  if(_loc6_ == 8 || _loc6_ == 9)
                  {
                     _loc8_ = _slots[7];
                  }
                  else if(_loc6_ == 11 || _loc6_ == 12)
                  {
                     _loc8_ = _slots[10];
                  }
                  _loc7_ = Boolean(_slots[7].data) && _slots[7].data.one_handed == false || Boolean(_slots[10].data) && _slots[10].data.one_handed == false;
                  trace("isSlotFilled::",_loc7_,param3);
                  if(Boolean(_loc8_.data) && Boolean(this.getPair(param2,_loc8_.data.dictId)) && (!_loc7_ || _loc7_ && param3))
                  {
                     _slots[_loc6_].highlighted = true;
                     trace("a");
                  }
                  else
                  {
                     _slots[_loc6_].highlighted_bad = true;
                     _slots[_loc6_].highlighted = true;
                  }
               }
               else
               {
                  trace("b");
                  _loc9_ = param1 == 8 || param1 == 13 || param1 == 14 || param1 == 15 || param1 == 16 || param1 == 17;
                  if((_loc9_) && !param4)
                  {
                     _loc7_ = Boolean(_slots[7].data) && _slots[7].data.one_handed == false || Boolean(_slots[10].data) && _slots[10].data.one_handed == false;
                     _loc5_ = Boolean(_slots[7].data) && _slots[7].data.dictId == param2 || Boolean(_slots[10].data) && _slots[10].data.dictId == param2;
                  }
                  if(!_slots[_loc6_].enabled)
                  {
                     _slots[_loc6_].highlighted_bad = true;
                  }
                  if(!_loc9_ || !_loc5_ && (!_loc7_ || _loc7_ && (param3 || _slots[_loc6_].data != null && _slots[_loc6_].data.one_handed == false)))
                  {
                     _slots[_loc6_].highlighted = true;
                  }
               }
            }
            _loc6_++;
         }
      }
      
      public function deselectAgeements() : void
      {
         var _loc1_:int = 0;
         while(_loc1_ < _slots.length)
         {
            if(Boolean(_slots[_loc1_].enabled) || _slots[_loc1_].highlighted_bad == true)
            {
               _slots[_loc1_].highlighted = false;
            }
            _loc1_++;
         }
      }
      
      public function clearSelection() : void
      {
         trace("PD:clearSelection");
         if(this._last_slot)
         {
            this._last_slot.selected = false;
            this._last_name = "";
         }
      }
      
      protected function handleDataChange(param1:Event) : void
      {
         invalidate(InvalidationType.DATA);
      }
      
      protected function updateSlotLabels(param1:String) : void
      {
         var _loc3_:PaperDollSlot = null;
         var _loc2_:uint = 0;
         while(_loc2_ < this._slotNames.length)
         {
            _loc3_ = getChildByName(this._slotNames[_loc2_]) as PaperDollSlot;
            _loc3_.label = LocalizationData.getName(this._slotLabels[_loc2_]);
            _loc2_++;
         }
      }
      
      override protected function configUI() : void
      {
         var _loc3_:PaperDollSlot = null;
         super.configUI();
         LocalizationData.addTextField(this.labelText,"paperdoll_label");
         LocalizationData.addCallback(this.updateSlotLabels,"sell");
         this.textField_ammo_1.mouseEnabled = false;
         this.textField_ammo_2.mouseEnabled = false;
         (getChildByName("slotWpn1A1") as Sprite).mouseEnabled = false;
         (getChildByName("slotWpn1A2") as Sprite).mouseEnabled = false;
         (getChildByName("slotWpn2A1") as Sprite).mouseEnabled = false;
         (getChildByName("slotWpn2A2") as Sprite).mouseEnabled = false;
         var _loc1_:uint = 0;
         while(_loc1_ < this._slotNames.length)
         {
            _loc3_ = getChildByName(this._slotNames[_loc1_]) as PaperDollSlot;
            _loc3_.index = _loc1_;
            _loc3_.owner = this;
            _loc3_.selected = false;
            _loc3_.label = LocalizationData.getName(this._slotLabels[_loc1_]);
            _slots.push(_loc3_);
            _loc3_.alpha = 1;
            trace("addEventListener",_loc3_.name);
            _loc3_.addEventListener(MouseEvent.CLICK,this.onMouseItemClick);
            _loc3_.addEventListener(ButtonEvent.CLICK,this.updateSelectedSlot);
            _loc3_.addEventListener(PaperDollSlot.DROP_IN,this.updateSelectedSlot);
            _loc3_.addEventListener(MouseEvent.ROLL_OVER,this.newItemOver);
            _loc3_.addEventListener(MouseEvent.ROLL_OUT,this.newItemOut);
            _loc3_.addEventListener(ButtonEvent.CLICK,this.newItemClick);
            _loc3_.addEventListener(PaperDollSlot.DROP_IN,this.newItemClick);
            _loc3_.iconIndex = this._slotTypes[_loc1_];
            _loc1_++;
         }
         var _loc2_:Array = [this._slotNames.indexOf("slotWpn1A1"),this._slotNames.indexOf("slotWpn1A2"),this._slotNames.indexOf("slotWpn2A1"),this._slotNames.indexOf("slotWpn2A2"),this._slotNames.indexOf("slotWpn5"),this._slotNames.indexOf("slotWpn6"),this._slotNames.indexOf("slotWpn7"),this._slotNames.indexOf("slotWpn8")];
         this.share_ammo.setSlotTarget(this._slotNames.indexOf("slotWpn1"),_loc2_);
         this.share_ammo.setSlotTarget(this._slotNames.indexOf("slotWpn2"),_loc2_);
         this.share_ammo.setSlotTarget(this._slotNames.indexOf("slotQck1"));
         this.share_ammo.setSlotTarget(this._slotNames.indexOf("slotQck2"));
         this.share_ammo.setSlotTarget(this._slotNames.indexOf("slotQck3"));
         this.share_ammo.setSlotTarget(this._slotNames.indexOf("slotQck4"));
         this.share_ammo.setSlotTarget(this._slotNames.indexOf("slotQck5"));
         this.share_ammo.setSlotTarget(this._slotNames.indexOf("slotQck6"));
         this.share_ammo.registerInventory(this._inventory);
         this.share_ammo.addEventListener(Event.CHANGE,this.updateQuickSlots);
      }
      
      protected function updateQuickSlots(param1:Event) : void
      {
         trace("updateQuickSlots");
         var _loc2_:int = 1;
         while(_loc2_ < 7)
         {
            if(_slots[_loc2_ + 12].data)
            {
               _slots[_loc2_ + 12].invalidateData();
            }
            _loc2_++;
         }
      }
      
      protected function sortAmmo() : void
      {
         var _loc6_:uint = 0;
         var _loc7_:Object = null;
         var _loc8_:Object = null;
         var _loc9_:int = 0;
         var _loc1_:int = -1;
         var _loc2_:int = -1;
         var _loc3_:int = 0;
         var _loc4_:int = 0;
         trace("traceIterateStart::",this._dataProvider);
         if(!this._dataProvider)
         {
            return;
         }
         var _loc5_:uint = 0;
         while(_loc5_ < this._dataProvider.length)
         {
            if(this._dataProvider[_loc5_].slotId == 7)
            {
               _loc1_ = int(_loc5_);
            }
            else if(this._dataProvider[_loc5_].slotId == 10)
            {
               _loc2_ = int(_loc5_);
            }
            if(_loc1_ != -1 && _loc2_ != -1)
            {
               break;
            }
            _loc5_++;
         }
         if(Boolean(_loc1_ != -1 && _loc1_ != -1) && Boolean(this._dataProvider[_loc1_]) && Boolean(this._dataProvider[_loc2_]) && isSame(this._dataProvider[_loc1_].dictId,this._dataProvider[_loc2_].dictId))
         {
            _loc6_ = 1;
         }
         else
         {
            _loc6_ = 2;
         }
         trace("prepare",_loc1_,_loc2_,_loc6_);
         _loc5_ = 0;
         while(_loc5_ < this._dataProvider.length)
         {
            if(!(_loc5_ == _loc1_ || _loc5_ == _loc2_))
            {
               _loc7_ = this._dataProvider[_loc5_];
               if(getSlotPair(_loc7_.category,8))
               {
                  _loc9_ = 0;
                  while(_loc9_ < _loc6_)
                  {
                     _loc8_ = _loc9_ == 0 ? this._dataProvider[_loc1_] : this._dataProvider[_loc2_];
                     if(_loc8_)
                     {
                        if(_loc8_)
                        {
                           if(this.getPair(_loc8_.dictId,_loc7_.dictId))
                           {
                              _loc7_.slotId = _loc9_ == 0 ? this._ammo1_indexes[_loc3_] : this._ammo2_indexes[_loc4_];
                              if(_loc9_ == 0)
                              {
                                 _loc3_++;
                              }
                              else
                              {
                                 _loc4_++;
                              }
                           }
                        }
                     }
                     _loc9_++;
                  }
               }
            }
            _loc5_++;
         }
      }
      
      override protected function draw() : void
      {
         var check_slot:Function;
         var newslots:Array = null;
         var newitems:IDataProvider = null;
         var isSlotFilled:Boolean = false;
         var slots:int = 0;
         var i:uint = 0;
         super.draw();
         if(isInvalid(InvalidationType.DATA))
         {
            newslots = new Array();
            this.sortAmmo();
            newitems = this._dataProvider;
            if(this._dataProvider != null)
            {
               check_slot = function(param1:PaperDollSlot, param2:PaperDollSlot):void
               {
                  if(Boolean(param1.data) && Boolean(param2.data) && isSame(param1.data.dictId,param2.data.dictId))
                  {
                     _shareMode = true;
                  }
                  else
                  {
                     _shareMode = false;
                  }
               };
               i = 0;
               while(i < newitems.length)
               {
                  newslots[newitems[i].slotId] = newitems[i];
                  i++;
               }
               i = 0;
               while(i < _slots.length)
               {
                  _slots[i].setData(newslots[i]);
                  (_slots[i] as PaperDollSlot).invalidateData();
                  i++;
               }
               i = 0;
               while(i < this._ammo_indexes.length)
               {
                  if(!newslots[this._ammo_indexes[i]])
                  {
                     trace("disableAmmoSlot::",this._ammo_indexes[i]);
                     _slots[this._ammo_indexes[i]].enabled = false;
                     _slots[this._ammo_indexes[i]].disabled = true;
                  }
                  else
                  {
                     _slots[this._ammo_indexes[i]].enabled = true;
                     _slots[this._ammo_indexes[i]].disabled = false;
                  }
                  _slots[this._ammo_indexes[i]].dragEnabled = false;
                  _slots[this._ammo_indexes[i]].mouseEnabled = false;
                  _slots[this._ammo_indexes[i]].mouseChildren = false;
                  i++;
               }
               check_slot(getChildByName("slotWpn1"),getChildByName("slotWpn2"));
               i = 3;
               while(i < this._ammo_indexes.length)
               {
                  _slots[this._ammo_indexes[i]].visible = !this._shareMode;
                  i++;
               }
               if(!this._last_slot || !this._last_slot.data)
               {
                  this.selectAvailableSlot();
               }
            }
            isSlotFilled = Boolean(_slots[7].data) || Boolean(_slots[10].data);
            _slots[7].doubleEnabled = !isSlotFilled;
            _slots[10].doubleEnabled = !isSlotFilled;
            slots = this._slotsN + this._slotsA;
            trace("PD:slots::",slots);
            i = 1;
            while(i < 7)
            {
               if(i > slots)
               {
                  if(_slots[i + 12].data)
                  {
                     _slots[i + 12].dropSlot();
                  }
                  _slots[i + 12].disabled = true;
                  _slots[i + 12].artifact = false;
                  _slots[i + 12].visible = false;
               }
               else
               {
                  _slots[i + 12].visible = true;
                  if(i > this._slotsN)
                  {
                     _slots[i + 12].artifact = true;
                     if(_slots[i + 12].data)
                     {
                        _slots[i + 12].dropSlot();
                     }
                     _slots[i + 12].disabled = true;
                     _slots[i + 12].enabled = false;
                  }
                  else
                  {
                     _slots[i + 12].artifact = false;
                     _slots[i + 12].disabled = false;
                     _slots[i + 12].enabled = true;
                  }
               }
               i++;
            }
         }
      }
      
      protected function onMouseItemClick(param1:MouseEventEx) : void
      {
         var _loc2_:PaperDollSlot = param1.currentTarget as PaperDollSlot;
         trace("onMouseItemClick:::",param1.target,param1.currentTarget,_loc2_,_loc2_ ? _loc2_.enabled : "nl",_loc2_ ? _loc2_.data : "nl");
         if(!_loc2_ || _loc2_.enabled == false || !_loc2_.data)
         {
            return;
         }
         if(param1.buttonIdx == 0)
         {
            return;
         }
         this._contextIndex = _loc2_.index;
         SrvContextMenu.show([{
            "name":LocalizationData.getName("sell"),
            "click_function":this.sellElement
         }]);
      }
      
      protected function sellElement(param1:Event = null) : void
      {
         var _loc2_:PaperDollSlot = _slots[this._contextIndex];
         if(Boolean(_loc2_) && Boolean(_loc2_.data))
         {
            this._inventory.sellItem(_loc2_.data.id);
         }
      }
      
      private function newItemOut(param1:MouseEvent) : void
      {
         var _loc2_:* = param1.target;
         trace("newItemOut::",_loc2_.name,_loc2_.enabled,_loc2_.visible,_loc2_.index);
         dispatchEvent(new ListEvent(ListEvent.ITEM_ROLL_OUT,true,false,param1.target.index,-1,-1,param1.target as IListItemRenderer,param1.target.data));
      }
      
      private function newItemOver(param1:MouseEvent) : void
      {
         var _loc2_:* = param1.target;
         trace("newItemOver::",_loc2_.name,_loc2_.enabled,_loc2_.visible,_loc2_.index);
         dispatchEvent(new ListEvent(ListEvent.ITEM_ROLL_OVER,true,false,param1.target.index,-1,-1,param1.target as IListItemRenderer,param1.target.data));
      }
      
      private function newItemClick(param1:Event) : void
      {
         var _loc2_:* = param1.target;
         trace("newItemClick::",_loc2_.name,_loc2_.enabled,_loc2_.visible,_loc2_.index);
         dispatchEvent(new ListEvent(ListEvent.ITEM_CLICK,true,false,param1.target.index,-1,-1,param1.target as IListItemRenderer,param1.target.data));
      }
      
      private function getSlotByName(param1:String) : int
      {
         var _loc2_:int = this._slotNames.indexOf(param1);
         if(_loc2_ == -1)
         {
            _loc2_ = 1;
         }
         return this._dataProvider[_loc2_];
      }
      
      private function selectAvailableSlot() : void
      {
         var _loc2_:int = 0;
         var _loc3_:int = 0;
         trace("PD:selectAvailableSlot",this._last_name,this._last_slot);
         this._last_name = "";
         var _loc1_:uint = 0;
         while(_loc1_ < this._slotSearch.length)
         {
            _loc2_ = this._slotNames.indexOf(this._slotSearch[_loc1_]);
            if(_slots[_loc2_].data != null)
            {
               if(this._last_slot)
               {
                  this._last_slot.selected = false;
               }
               this._last_slot = _slots[_loc2_];
               this._last_slot.selected = true;
               this._last_name = this._slotSearch[_loc1_];
               _loc3_ = this._slots_index.indexOf(this._last_name);
               dispatchEvent(new ListEvent(ListEvent.ITEM_CLICK,true,false,_loc2_,-1,-1,this._last_slot as IListItemRenderer,this._last_slot.data));
               break;
            }
            _loc1_++;
         }
         if(this._last_name == "" && Boolean(this._last_slot))
         {
            this._last_slot.selected = false;
         }
      }
      
      private function updateSelectedSlot(param1:Event = null) : void
      {
         var _loc4_:int = 0;
         trace("PD:updateSelectedSlot:",param1.type,param1.target.name,param1.target.data,param1.currentTarget,this._last_name);
         var _loc2_:PaperDollSlot = param1.currentTarget as PaperDollSlot;
         if(!_loc2_)
         {
            return;
         }
         var _loc3_:String = _loc2_.name;
         if(this._last_name != _loc3_)
         {
            _loc4_ = this._slots_index.indexOf(_loc3_);
            if(_loc4_ < 2 && !_loc2_.data && param1.type != PaperDollSlot.DROP_IN)
            {
               this._inventory.selectCategoty(_slotAgreements[_loc3_]);
               return;
            }
            this._last_name = _loc3_;
            if(this._last_slot)
            {
               this._last_slot.selected = false;
            }
            this._last_slot = _loc2_;
            _loc2_.selected = true;
            trace("updateSelectorSlot::",_loc4_,_loc2_.index);
            if(Boolean(_loc2_) && param1.type != PaperDollSlot.DROP_IN)
            {
               this._inventory.selectCategoty(_slotAgreements[_loc3_]);
            }
         }
         else if(Boolean(_loc2_) && param1.type != PaperDollSlot.DROP_IN)
         {
            this._inventory.selectCategoty(_slotAgreements[_loc3_]);
         }
      }
      
      private function moveSlotFake(param1:PaperDollSlot, param2:PaperDollSlot) : void
      {
         if(!param1.data)
         {
            return;
         }
         var _loc3_:PlayerProfile = this.parent as PlayerProfile;
         var _loc4_:uint = uint(param1.data.id);
         var _loc5_:uint = _loc3_.profileId;
         var _loc6_:uint = uint(param1.data.dictId);
         var _loc7_:uint = 100;
         var _loc8_:uint = param2.descriptor;
         var _loc9_:Object = {
            "profile":_loc5_,
            "id":_loc4_,
            "dict_id":_loc6_,
            "sourceSlot":_loc7_,
            "targetSlot":_loc8_,
            "count":param1.data.condition_or_stack as uint
         };
         PaperDollSlot.getRelocateArray().push(_loc9_);
      }
      
      private function moveSlot(param1:PaperDollSlot, param2:PaperDollSlot) : void
      {
         if(!param1.data)
         {
            return;
         }
         var _loc3_:PlayerProfile = this.parent as PlayerProfile;
         var _loc4_:uint = uint(param1.data.id);
         var _loc5_:uint = _loc3_.profileId;
         var _loc6_:uint = uint(param1.data.dictId);
         var _loc7_:uint = param1.descriptor;
         var _loc8_:uint = param2.descriptor;
         var _loc9_:Object = {
            "profile":_loc5_,
            "id":_loc4_,
            "dict_id":_loc6_,
            "sourceSlot":_loc7_,
            "targetSlot":_loc8_,
            "count":param1.data.condition_or_stack as uint
         };
         PaperDollSlot.getRelocateArray().push(_loc9_);
         param1.data = null;
      }
   }
}


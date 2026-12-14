package survarium.controls
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.text.TextField;
   import flash.utils.Dictionary;
   import scaleform.clik.constants.DirectionMode;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.controls.DragSlot;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.IndexEvent;
   import scaleform.clik.events.ListEvent;
   import scaleform.gfx.MouseEventEx;
   import survarium.Util;
   import survarium.ammo.AmmoShareLite;
   import survarium.core.Icon;
   import survarium.data.IconContainer;
   import survarium.data.LocalizationData;
   import survarium.data.PropertiesDescriptor;
   import survarium.paperdoll.PaperDoll;
   
   public class InventoryList extends FiltersWindow
   {
      
      public static const MAX_FREE_ITEMS_COUNT:uint = 1000;
      
      private var _players:Array;
      
      private var _inventoryItems:Array;
      
      private var _shopItems:Array;
      
      private var _inventoryItemsDict:Dictionary;
      
      private var _dragListener:Function;
      
      private var _newItemData:Object;
      
      private var _newItemsInfo:Array = new Array();
      
      private var _oldItems:Array = new Array();
      
      public var btn_fix:Button;
      
      public var btn_wear:Button;
      
      public var btn_sell:Button;
      
      public var diod_light:Sprite;
      
      public var tx_weight_label:TextField;
      
      public var tx_weight:TextField;
      
      public var tx_total_label:TextField;
      
      public var tx_total:TextField;
      
      public var item_compare:ItemCompare;
      
      public var textField:TextField;
      
      public var checkbox_all_traders:Button;
      
      public var _item_control:ItemCard;
      
      public var shop_lights:MovieClip;
      
      public var btnFilter:Button;
      
      public var sortTab:ButtonBar;
      
      protected var _cardItem:Object = null;
      
      protected var _activated:Boolean = false;
      
      protected var _propsDescriptor:PropertiesDescriptor;
      
      protected var _diodShift:uint = 52;
      
      protected var _activeItems:int = 1;
      
      public function InventoryList()
      {
         super();
         this.btn_fix.enabled = false;
         this.btn_sell.enabled = false;
         this.btn_wear.enabled = false;
         this.btn_fix.addEventListener(ButtonEvent.CLICK,this.fixElement);
         this.btn_wear.addEventListener(ButtonEvent.CLICK,this.wearElement);
         this.btn_sell.addEventListener(ButtonEvent.CLICK,this.sellElement);
         removeChild(btn_close2);
         removeChild(this.btn_wear);
         removeChild(this.btn_sell);
         removeChild(this.btn_fix);
         this.shop_lights.gotoAndStop(1);
         dragger1.mouseEnabled = false;
         dragger0.mouseEnabled = false;
         LocalizationData.addButton(this.btn_fix,"refill_ammo_btn");
         LocalizationData.addButton(this.btn_wear,"wear");
         LocalizationData.addButton(this.btn_sell,"sell");
         itemsTileList.addEventListener(ListEvent.ITEM_ROLL_OVER,this.newItemOver);
         itemsTileList.addEventListener(ListEvent.ITEM_ROLL_OUT,this.newItemOut);
         sellersTabPage.addEventListener(MouseEvent.MOUSE_UP,this.checkReskin);
         addEventListener(Event.ADDED,this.onAdded);
         optionControl.setCheckBox(this.checkbox_all_traders);
         optionControl.setShowBtn(this.btnFilter);
         optionControl.setSortTab(this.sortTab);
      }
      
      protected function checkReskin(param1:Event) : void
      {
         if(!sellersTabPage.enabled)
         {
            if(optionControl.checkbox_all_traders.selected)
            {
               optionControl.checkbox_all_traders.selected = false;
               optionControl.dispatchEvent(new ListEvent(ListEvent.INDEX_CHANGE));
            }
         }
      }
      
      protected function onAdded(param1:Event) : void
      {
      }
      
      public function set item_control(param1:ItemCard) : void
      {
         this._item_control = param1;
         this.item_compare = this._item_control.item_compare;
         this.item_compare.diff_1.visibe = false;
         this.item_compare.diff_2.visibe = false;
         this.item_compare.diff_3.visibe = false;
         this.item_compare.diff_3.visibe = false;
         this._item_control.addEventListener(Event.RESIZE,this.onCardResize);
         this._item_control.addEventListener(ItemCard.SELL,this.onCardSell);
         this._item_control.addEventListener(ItemCard.BUY,this.onCardBuy);
      }
      
      public function hasItem(param1:int) : Boolean
      {
         var _loc2_:int = int(this._inventoryItems.length);
         var _loc3_:uint = 0;
         while(_loc3_ < _loc2_)
         {
            if(this._inventoryItems[_loc3_].dictId == param1)
            {
               return true;
            }
            _loc3_++;
         }
         return false;
      }
      
      protected function onCardSell(param1:Event) : void
      {
         var _loc2_:Object = this._item_control.getItemData();
         trace("onCardSell",_loc2_.id);
         var _loc3_:Object = _itemDescriptor.getItemDescription(_loc2_.dictId);
         this._cardItem = {
            "id":_loc2_.id,
            "action":"sell",
            "name":_loc3_.name
         };
      }
      
      protected function onCardBuy(param1:Event) : void
      {
         var _loc2_:Object = this._item_control.getItemData();
         trace("onCardBuy",_loc2_.dictId);
         var _loc3_:int = 0;
         var _loc4_:uint = 0;
         while(_loc4_ < this._inventoryItems.length)
         {
            if(this._inventoryItems[_loc4_].dictId == _loc2_.dictId)
            {
               _loc3_++;
            }
            _loc4_++;
         }
         this._cardItem = {
            "id":this._item_control.getItemData().dictId,
            "action":"buy",
            "itemsAtStart":_loc3_
         };
      }
      
      protected function onCardResize(param1:Event = null) : void
      {
         if(this._item_control)
         {
            this._item_control.y = int(y + background.height - 210 - this._item_control.height);
         }
      }
      
      override public function set width(param1:Number) : void
      {
         super.width = param1;
         btn_close2.x = background.width - btn_close2.width - 4;
         this.btn_sell.x = btn_close2.x - this.btn_sell.width - 7;
         this.btn_wear.x = this.btn_sell.x - this.btn_wear.width - 7;
         this.btn_fix.x = this.btn_wear.x - this.btn_fix.width - 7;
      }
      
      override public function set height(param1:Number) : void
      {
         trace("setHe:",param1,optionControl.y,optionControl.mask_symbol.y,dragger2,dragger3);
         super.height = param1;
         dragger2.y = param1 - 210;
         dragger3.y = param1 - 210;
         trace("setHe:Fn",optionControl.y);
         btn_close2.y = this.btn_sell.y = this.btn_wear.y = this.btn_fix.y = background.height - this.btn_fix.height - 3 - 270;
         this.onFilterShowed();
         this.size();
      }
      
      override public function set y(param1:Number) : void
      {
         super.y = param1;
         this.onCardResize();
      }
      
      protected function size() : void
      {
         var _loc2_:* = undefined;
         trace("szd",width,height,x,y,getBounds(parent));
         var _loc1_:int = 0;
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
      
      override public function set visible(param1:Boolean) : void
      {
         super.visible = param1;
         parent["player_profile"].visible = param1;
         this._item_control.visible = param1;
         if(!this._activated)
         {
            this.shop_lights.gotoAndPlay(1);
            this._activated = true;
         }
      }
      
      private function deleteDoubleItems(param1:Array, param2:int) : void
      {
         var _loc3_:Object = new Object();
         var _loc4_:Object = new Object();
         var _loc5_:Array = new Array();
         var _loc6_:uint = 0;
         while(_loc6_ < param1.length)
         {
            if(_loc3_[param1[_loc6_].dictId] == true)
            {
               _loc4_[param1[_loc6_].dictId] = true;
            }
            else
            {
               _loc3_[param1[_loc6_].dictId] = true;
            }
            _loc6_++;
         }
         _loc6_ = 0;
         while(_loc6_ < param1.length)
         {
            if(_loc4_[param1[_loc6_].dictId] == true)
            {
               _loc5_.push(param1[_loc6_]);
               param1.splice(_loc6_,1);
               _loc6_--;
            }
            _loc6_++;
         }
         var _loc7_:Object = new Object();
         _loc6_ = 0;
         while(_loc6_ < _loc5_.length)
         {
            if(Boolean(_loc5_[_loc6_]) && (Boolean(param2 != -1 && _loc5_[_loc6_].seller == param2 || param2 == -1 && _loc5_[_loc6_].canBuy == true)) && !_loc7_[_loc5_[_loc6_].dictId])
            {
               _loc7_[_loc5_[_loc6_].dictId] = true;
               param1.push(_loc5_[_loc6_]);
               _loc5_.splice(_loc6_,1);
               _loc6_--;
            }
            _loc6_++;
         }
         _loc6_ = 0;
         while(_loc6_ < _loc5_.length)
         {
            if(Boolean(_loc5_[_loc6_]) && !_loc7_[_loc5_[_loc6_].dictId])
            {
               _loc7_[_loc5_[_loc6_].dictId] = true;
               param1.push(_loc5_[_loc6_]);
               _loc5_.splice(_loc6_,1);
               _loc6_--;
            }
            _loc6_++;
         }
      }
      
      public function setupShopItems(param1:Array) : void
      {
         var _loc3_:Object = null;
         var _loc4_:Array = null;
         var _loc5_:Object = null;
         trace("IL::setupShopItems",sellersTabPage.selectedIndex);
         this._shopItems = param1;
         if(visible)
         {
            this.shop_lights.gotoAndPlay(1);
         }
         else
         {
            this._activated = false;
         }
         var _loc2_:uint = 0;
         while(_loc2_ < param1.length)
         {
            _loc3_ = param1[_loc2_];
            this.fillModifiersDescription(_loc3_);
            _loc2_++;
         }
         if(mainTabBar.selectedIndex == 0)
         {
            _loc4_ = optionControl.filterList.getSelectedIndexes();
            _loc5_ = optionControl.getFilterOptions();
            this.ApplyInventoryFilter(_loc4_,inventoryTabPage.selectedIndex,sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id,_loc5_);
         }
      }
      
      public function create_item(param1:uint, param2:* = -1) : Object
      {
         var _loc5_:IconContainer = null;
         var _loc6_:Icon = null;
         var _loc3_:IconContainer = IconContainer.getInstance("factionItemIcons");
         var _loc4_:Object = _itemDescriptor.getItemDescription(param1);
         if(getCategory(_loc4_.category) == 1)
         {
            _loc5_ = IconContainer.getInstance("equipment");
         }
         else if(getCategory(_loc4_.category) == 2)
         {
            _loc5_ = IconContainer.getInstance("weapons");
         }
         else
         {
            _loc5_ = IconContainer.getInstance("consumables");
         }
         var _loc7_:int = param2;
         if(Boolean(_loc4_) && Boolean(_loc4_.sellers))
         {
            if((_loc4_.sellers as Array).length == 1)
            {
               _loc7_ = int(_loc4_.sellers[0].faction_id);
            }
            else
            {
               _loc7_ = -1;
            }
         }
         trace("IL::create_item::",param1,param2,_loc7_,_loc4_.sellers);
         if(_loc7_ != -1)
         {
            _loc6_ = _loc3_.getIcon(_loc7_ * 3 + 2);
         }
         else
         {
            _loc6_ = null;
         }
         if(_loc4_.one_handed == undefined)
         {
            _loc4_.one_handed = true;
         }
         var _loc8_:Object = new Object();
         _loc8_.is_weapon = getCategory(_loc4_.category) == 2;
         _loc8_.one_handed = _loc4_.one_handed;
         _loc8_.dictId = param1;
         _loc8_.factionId = _loc7_;
         _loc8_.faction_id = _loc7_;
         _loc8_.name = _loc4_.name;
         if(_loc4_.modifiers == undefined)
         {
            _loc4_.modifiers = [];
         }
         _loc8_.default_modifiers = _loc4_.modifiers;
         _loc8_.modifiers = _loc4_.modifiers;
         _loc8_.descriptor = 100;
         _loc8_.properties = _loc4_.item_properties;
         if(_loc4_.descr)
         {
            _loc8_.item_description = _loc4_.descr;
         }
         _loc8_.category = _loc4_.category;
         _loc8_.super_category = getCategory(_loc4_.category);
         _loc8_.iconId = _loc4_.icon;
         _loc8_.is_stack = _loc4_.is_stack;
         _loc8_.icon = _loc5_.getIcon(_loc4_.icon);
         _loc8_.dragIcon = _loc5_.getIcon(_loc4_.icon);
         _loc8_.messIcon = _loc5_.getIcon(_loc4_.icon);
         _loc8_.sellers = _loc4_.sellers;
         _loc8_.seller_icon = _loc6_;
         _loc8_.cost = _loc4_.cost;
         _loc8_.item_level = _loc4_.level;
         _loc8_.weight = _loc4_.weight;
         _loc8_.clip_size = _loc4_.clip_size;
         _loc8_.cost = _loc4_.cost;
         _loc8_.quick_slot_item_size = _loc4_.quick_slot_item_size;
         _loc8_.clips_in_bag = _loc4_.clips_in_bag;
         _loc8_.price = GangShop.getInstance().getItemPrice(param1);
         return _loc8_;
      }
      
      public function fillModifiersDescription(param1:Object) : void
      {
         var _loc7_:Object = null;
         var _loc8_:Object = null;
         var _loc9_:Number = NaN;
         var _loc10_:Object = null;
         var _loc11_:String = null;
         var _loc12_:String = null;
         var _loc13_:String = null;
         this._propsDescriptor = PropertiesDescriptor.getPropertiesDescriptor("properties");
         var _loc2_:Array = param1.modifiers;
         if(!_loc2_)
         {
            return;
         }
         var _loc3_:String = "";
         var _loc4_:Object = new Object();
         var _loc5_:String = param1.name;
         var _loc6_:uint = 0;
         while(_loc6_ < _loc2_.length)
         {
            _loc7_ = _loc2_[_loc6_].props;
            for each(_loc8_ in _loc7_)
            {
               if(_loc4_[_loc8_.prop_id] == undefined)
               {
                  _loc4_[_loc8_.prop_id] = {
                     "prop_id":_loc8_.prop_id,
                     "prop_value":0
                  };
               }
               _loc9_ = Number(_loc8_.prop_value);
               if(_loc9_ != Number(_loc8_.prop_value))
               {
                  _loc9_ = Util.stringToNumber(_loc8_.prop_value);
               }
               _loc4_[_loc8_.prop_id].prop_value += _loc9_;
            }
            _loc6_++;
         }
         for each(_loc8_ in _loc4_)
         {
            _loc10_ = this._propsDescriptor.getPropertyDescription(_loc8_.prop_id);
            if(_loc10_)
            {
               if(_loc10_.postfix == undefined)
               {
                  _loc10_.postfix = "";
               }
               _loc11_ = _loc10_.modifier_type == 0 ? _loc10_.postfix : "%";
               _loc12_ = _loc8_.prop_value >= 0 ? "+" : "";
               if(_loc10_.modifier_type == undefined)
               {
                  _loc10_.modifier_type = 2;
                  _loc10_.modifier_type = _loc8_.modifier_type;
               }
               _loc9_ = _loc10_.modifier_type == 0 ? Number(_loc8_.prop_value) : _loc8_.prop_value * 100;
               _loc13_ = _loc10_.direction == 0 && _loc8_.prop_value < 0 || _loc10_.direction == 1 && _loc8_.prop_value > 0 ? "green" : "red";
               _loc3_ += _loc10_.prop_name + ": " + Util.styledChar(_loc12_ + _loc9_ + _loc11_,_loc13_) + "\n";
            }
         }
         param1.modifiersHint = _loc3_;
      }
      
      public function setupInventoryData(param1:Array) : void
      {
         var foundSold:Boolean;
         var i:uint;
         var pp:PlayerProfile;
         var supper:Array;
         var filterOptions:Object;
         var item:Object = null;
         var p:Array = param1;
         var trace_relocate:Function = function(param1:Array):void
         {
            trace("trace_relocate",param1.length);
            var _loc2_:int = 0;
            while(_loc2_ < param1.length)
            {
               trace("items is:",param1[_loc2_].profile,param1[_loc2_].id,param1[_loc2_].dict_id,param1[_loc2_].sourceSlot,param1[_loc2_].targetSlot,param1[_loc2_].count);
               _loc2_++;
            }
         };
         trace("setupInventoryData",this._cardItem);
         this._inventoryItems = p;
         this._inventoryItemsDict = new Dictionary();
         foundSold = false;
         i = 0;
         while(i < this._inventoryItems.length)
         {
            item = this.create_item(this._inventoryItems[i].dictId,this._inventoryItems[i].faction_id);
            item.id = this._inventoryItems[i].id;
            item.condition_or_stack = this._inventoryItems[i].condition_or_stack;
            if(this._inventoryItems[i].one_handed != undefined)
            {
               item.one_handed = this._inventoryItems[i].one_handed;
            }
            item.modifiers = (this._inventoryItems[i].modifiers as Array).concat(item.default_modifiers);
            this.fillModifiersDescription(item);
            trace("setupInvItem::",this._inventoryItems[i].dictId,item.name,"faction:",this._inventoryItems[i].faction_id,this._inventoryItems[i].sellers);
            this._inventoryItems[i].modificators = [{
               "prop_id":1,
               "prop_value":1
            },{
               "prop_id":2,
               "prop_value":2
            }];
            this._inventoryItemsDict[item.id] = item;
            this._inventoryItems[i] = item;
            if(this._cardItem)
            {
               trace("_cardItem.action",this._cardItem.action,this._cardItem.id," == ",this._inventoryItems[i].id);
               if(this._cardItem.action == "buy" && this._cardItem.id == this._inventoryItems[i].dictId)
               {
                  if(this._cardItem.itemsAtStart == 0)
                  {
                     Message.showMessage(35,"ok",LocalizationData.getName("bought") + " " + this._inventoryItems[i].name);
                     this._cardItem = null;
                  }
                  else
                  {
                     --this._cardItem.itemsAtStart;
                  }
               }
               else if(this._cardItem.action == "sell" && this._cardItem.id == this._inventoryItems[i].id)
               {
                  foundSold = true;
               }
            }
            i++;
         }
         if(Boolean(!foundSold) && Boolean(this._cardItem) && this._cardItem.action == "sell")
         {
            Message.showMessage(34,"ok",LocalizationData.getName("sold") + " " + this._cardItem.name);
         }
         this._cardItem = null;
         pp = parent["player_profile"];
         pp.fillEquippedItems();
         supper = optionControl.filterList.getSelectedIndexes();
         filterOptions = optionControl.getFilterOptions();
         this.ApplyInventoryFilter(supper,inventoryTabPage.selectedIndex,sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id,filterOptions);
         dispatchEvent(new Event(Event.CHANGE));
      }
      
      override public function forEachItem(param1:Function) : void
      {
         var _loc2_:uint = 0;
         while(_loc2_ < this._inventoryItems.length)
         {
            if(param1(this._inventoryItems[_loc2_]))
            {
               break;
            }
            _loc2_++;
         }
      }
      
      override public function fillSellers(param1:Array) : void
      {
         trace("fillSellersFromGangShop::",param1);
         var _loc2_:Array = param1.concat();
         _loc2_.length = Math.min(4,_loc2_.length);
         _loc2_.unshift({
            "faction_id":0,
            "name":LocalizationData.getName("non_faction_items")
         });
         sellersTabPage.dataProvider = new DataProvider(_loc2_);
         sellersTabPage.invalidate(InvalidationType.ALL);
         sellersTabPage.buttonWidth = 80;
         sellersTabPage.width = _loc2_.length * sellersTabPage.buttonWidth + 30;
         var _loc3_:int = this.checkbox_all_traders.textField.x + this.checkbox_all_traders.textField.textWidth - 10;
         var _loc4_:Number = _loc3_ + sellersTabPage.width;
         sellersTabPage.x = (background.width - _loc4_) / 2 - 15 + _loc3_;
         if(sellersTabPage.selectedIndex != -1)
         {
            this.ApplyInventoryFilter(null,inventoryTabPage.selectedIndex,sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id);
         }
      }
      
      public function tryAutoFill(param1:Object) : void
      {
         var _loc5_:Array = null;
         var _loc6_:Object = null;
         var _loc7_:Sprite = null;
         var _loc2_:PaperDoll = parent["player_profile"].profileItems;
         var _loc3_:PlayerProfile = parent["player_profile"];
         var _loc4_:int = _loc2_.getSlot(param1);
         if(_loc4_ != -1)
         {
            if(!param1.is_stack)
            {
               _loc5_ = [{
                  "profile":_loc3_.profileId,
                  "id":param1.id,
                  "dict_id":param1.dictId,
                  "sourceSlot":100,
                  "targetSlot":_loc4_,
                  "count":1
               }];
               _loc3_._relocateFunction(_loc5_);
            }
            else
            {
               _loc6_ = new Object();
               _loc6_.count = param1.condition_or_stack;
               _loc6_.profile = _loc3_.profileId;
               _loc6_.id = param1.id;
               _loc6_.dict_id = param1.dictId;
               _loc6_.sourceSlot = 100;
               _loc6_.targetSlot = _loc4_;
               _loc6_.name = param1.name;
               _loc6_.onOK = _loc3_._relocateFunction;
               _loc6_.is_stack = param1.is_stack;
               _loc6_.weight = param1.weight;
               if(param1.clip_size != undefined)
               {
                  _loc6_.clip_size = param1.clip_size;
               }
               _loc7_ = param1.messIcon;
               _loc6_.icon = _loc7_;
               Message.showMessage(1,"askr",_loc6_,true);
            }
         }
      }
      
      public function get_ammo_share() : AmmoShareLite
      {
         return null;
      }
      
      public function registerRelocateItem(param1:Object) : void
      {
         this._newItemsInfo.push(param1);
         var _loc2_:uint = 0;
         while(_loc2_ < this._inventoryItems.length)
         {
            if(this._inventoryItems[_loc2_].dictId == param1.uid)
            {
               this._oldItems.push(this._inventoryItems[_loc2_].id);
            }
            _loc2_++;
         }
      }
      
      public function selectCategoty(param1:Array) : void
      {
         var _loc4_:DataProvider = null;
         var _loc5_:uint = 0;
         var _loc6_:uint = 0;
         var _loc7_:Array = null;
         var _loc8_:uint = 0;
         var _loc9_:uint = 0;
         trace("selectCategoty::",param1);
         if(!param1)
         {
            return;
         }
         var _loc2_:uint = optionControl.filterList.getDataProviderCount();
         var _loc3_:uint = 0;
         while(_loc3_ < _loc2_)
         {
            _loc4_ = optionControl.filterList.getDataProvider(_loc3_);
            _loc5_ = 0;
            while(_loc5_ < _loc4_.length)
            {
               _loc6_ = 0;
               while(_loc6_ < param1.length)
               {
                  if(_loc4_[_loc5_].sucat == param1[_loc6_])
                  {
                     trace("foundCategoryAtProvider",_loc3_);
                     itemsTileList.selectedIndex = -1;
                     optionControl.checkbox_all_traders.selected = true;
                     inventoryTabPage.selectedIndex = _loc3_ + 1;
                     optionControl.filterList.setDataProvider(_loc3_);
                     optionControl.filterList.deselectAll();
                     _loc7_ = [];
                     _loc8_ = 0;
                     while(_loc8_ < _loc4_.length)
                     {
                        _loc9_ = 0;
                        while(_loc9_ < param1.length)
                        {
                           if(_loc4_[_loc8_].sucat == param1[_loc9_])
                           {
                              _loc7_.push(_loc8_);
                           }
                           _loc9_++;
                        }
                        _loc8_++;
                     }
                     optionControl.filterList.selectPart(_loc7_,_loc3_);
                     optionControl.show();
                     this.onFilterShowed();
                     return;
                  }
                  _loc6_++;
               }
               _loc5_++;
            }
            _loc3_++;
         }
      }
      
      public function getItemData(param1:uint) : Object
      {
         return _itemDescriptor.getItemDescription(param1);
      }
      
      public function getInventoryItem(param1:uint) : Object
      {
         if(this._inventoryItemsDict[param1] == null)
         {
            stackTrace("Wrong itemId " + param1);
         }
         return this._inventoryItemsDict[param1];
      }
      
      public function getItemCount(param1:uint) : uint
      {
         var _loc2_:uint = 0;
         while(_loc2_ < this._inventoryItems.length)
         {
            if(this._inventoryItems[_loc2_].dictId == param1)
            {
               return this._inventoryItems[_loc2_].condition_or_stack;
            }
            _loc2_++;
         }
         return 0;
      }
      
      public function setPrimaryItem(param1:Object) : void
      {
         if(!param1)
         {
            return;
         }
         trace("setPrimaryItem",this._item_control,this.item_compare);
         this.item_compare.setPrimaryWeapon(param1);
         this._item_control.setItemData(param1);
         if(param1)
         {
            this.btn_sell.enabled = true;
            if(param1.is_stack)
            {
               this.btn_wear.enabled = false;
            }
            else
            {
               this.btn_wear.enabled = true;
            }
         }
         else
         {
            this.btn_wear.enabled = false;
            this.btn_sell.enabled = false;
         }
         if(Boolean(param1) && Boolean(param1.sellers as Array) && (param1.sellers as Array).length == 1)
         {
         }
      }
      
      protected function newItemOut(param1:ListEvent) : void
      {
         this.item_compare.setSecondaryWeapon(null);
      }
      
      protected function newItemOver(param1:ListEvent) : void
      {
         this.item_compare.setSecondaryWeapon(param1.itemData);
      }
      
      override protected function onNewIndex(param1:ListEvent) : void
      {
         var _loc2_:PaperDoll = null;
         if(param1.index != -1)
         {
            _loc2_ = parent["player_profile"].profileItems;
            _loc2_.clearSelection();
            this.setPrimaryItem(param1.itemData);
         }
      }
      
      protected function fixElement(param1:Event) : void
      {
      }
      
      protected function wearElement(param1:Event) : void
      {
         var _loc3_:Object = null;
         var _loc2_:* = itemsTileList.getRendererAt(itemsTileList.selectedIndex,itemsTileList.scrollPosition);
         if(Boolean(_loc2_) && Boolean(_loc2_.data))
         {
            _loc3_ = _loc2_.data;
            this.tryAutoFill(_loc3_);
         }
      }
      
      protected function buyElement(param1:Event = null) : void
      {
         var _loc3_:Object = null;
         var _loc4_:PlayerProfile = null;
         var _loc2_:* = itemsTileList.getRendererAt(itemsTileList.selectedIndex,itemsTileList.scrollPosition);
         if(Boolean(_loc2_) && Boolean(_loc2_.data))
         {
            _loc3_ = _loc2_.data;
            if(_loc3_.descriptor == 200 && !_loc3_.canBuy)
            {
               return;
            }
            _loc4_ = parent["player_profile"];
            GangShop.buyFunction(_loc4_.profileId,_loc3_.id,_loc3_.dictId,_loc3_.descriptor,100,_loc3_.count,_loc3_.cost,_loc3_.seller);
         }
      }
      
      public function sellItem(param1:uint) : void
      {
         var _loc2_:Object = this._inventoryItemsDict[param1];
         this.sellObject(_loc2_);
      }
      
      protected function sellObject(param1:Object) : void
      {
         var _loc2_:Object = param1;
         trace("Try to Sell pr:" + " uid:" + _loc2_.dictId + " cnt:" + _loc2_.condition_or_stack + " iss:" + _loc2_.is_stack + " price:" + int(GangShop.getInstance().getItemPrice(_loc2_.dictId)) + " jj:" + _loc2_.id);
         var _loc3_:Object = new Object();
         if(!_loc2_.is_stack)
         {
            _loc3_.count = 1;
         }
         else
         {
            _loc3_.count = int(_loc2_.condition_or_stack);
         }
         _loc3_.price = GangShop.getInstance().getItemPrice(_loc2_.dictId) / 2;
         _loc3_.id = _loc2_.id;
         _loc3_.uid = _loc2_.dictId;
         _loc3_.sell = true;
         _loc3_.name = _loc2_.name;
         _loc3_.is_stack = _loc2_.is_stack;
         _loc3_.weight = _loc2_.weight;
         if(_loc2_.clip_size)
         {
            _loc3_.clip_size = _loc2_.clip_size;
         }
         _loc3_.icon = (_loc2_.icon as Icon).clone();
         Message.showMessage(1,"asks",_loc3_,true);
      }
      
      protected function sellElement(param1:Event = null) : void
      {
         var _loc2_:* = itemsTileList.getRendererAt(itemsTileList.selectedIndex,itemsTileList.scrollPosition);
         if(!_loc2_ || !_loc2_.data)
         {
            return;
         }
         this.sellObject(_loc2_.data);
      }
      
      override protected function configureInventoryTab() : void
      {
         super.configureInventoryTab();
         sellersTabPage.addEventListener(IndexEvent.INDEX_CHANGE,this.changeInventoryFilterFromSeller);
         sellersTabPage.doubleClickEnabled = true;
         sellersTabPage.container.doubleClickEnabled = true;
         sellersTabPage.container.addEventListener(MouseEvent.DOUBLE_CLICK,this.onBtnSelectAllClick);
         mainTabBar.addEventListener(IndexEvent.INDEX_CHANGE,this.changeActiveItems);
         mainTabBar.selectedIndex = 1;
         itemsTileList.addEventListener(MouseEvent.CLICK,this.onMouseItemClick);
         itemsTileList.addEventListener(ListEvent.ITEM_DOUBLE_CLICK,this.onItemDoubleClick);
         trace("configureInventoryTab::",this.btnFilter);
         this.btnFilter.addEventListener(ButtonEvent.CLICK,this.onFilterShowed);
         this.diod_light.y += 1;
         this.diod_light.x = inventoryTabPage.x + inventoryTabPage.selectedIndex * 96 - this._diodShift;
         this.diod_light.alpha = 0.8;
         this.diod_light.mouseEnabled = false;
         setChildIndex(this.diod_light,getChildIndex(sellersTabPage) - 1);
         inventoryTabPage.y = 70;
         inventoryTabPage.x = 2;
         inventoryTabPage.buttonWidth = 96;
         itemsTileList.y = 222;
         itemsTileList.x = 15;
         sellersTabPage.y = 148;
         itemsTileList.columnWidth = 185;
         itemsTileList.rowHeight = 133;
         this.onFilterShowed();
         this.shop_lights.mouseEnabled = false;
         this.shop_lights.mouseChildren = false;
         this.shop_lights.x = 3;
         this.shop_lights.y -= 2;
         sellersTabPage.doubleClickEnabled = true;
         doubleClickEnabled = true;
         this.btnFilter.x = 28;
         this.checkbox_all_traders.x = 28;
         sellersTabPage.enabled = false;
         this.checkbox_all_traders.selected = true;
         optionControl.filterList.direction = DirectionMode.VERTICAL;
         optionControl.filterList.columnWidth = 155;
         optionControl.filterList.validateNow();
         optionControl.filterList2.rowHeight = optionControl.filterList.rowHeight;
         this.textField.defaultTextFormat = this.textField.getTextFormat();
         LocalizationData.addTextField(this.textField,"sort");
      }
      
      private function onItemDoubleClick(param1:ListEvent) : void
      {
         trace("onItemDoubleClick::DOUBLE_CLICK");
         if(this._activeItems == 1)
         {
            this.sellElement();
         }
         else
         {
            this.buyElement();
         }
      }
      
      private function onBtnSelectAllClick(param1:MouseEvent) : void
      {
         trace("onBtnSelectAllClick::DOUBLE_CLICK");
         optionControl.checkbox_all_traders.selected = true;
         optionControl.dispatchEvent(new ListEvent(ListEvent.INDEX_CHANGE));
      }
      
      protected function onFilterShowed(param1:Event = null) : void
      {
         var _loc2_:int = itemsTileList.rowHeight * (optionControl.enabled ? 4 : 5);
         itemsTileList.height = _loc2_;
         trace("onFilterShowed::",_loc2_);
         scrollBar.setSize(scrollBar.width,_loc2_);
         scrollBar.setActualSize(scrollBar.width,_loc2_);
         itemsTileList.y = 222 + (optionControl.enabled ? itemsTileList.rowHeight - 17 : 0);
         scrollBar.y = itemsTileList.y;
      }
      
      protected function onMouseItemClick(param1:MouseEventEx) : void
      {
         var _loc2_:DragSlot = param1.target as DragSlot;
         trace("onMouseItemClick:::",itemsTileList.selectedIndex,param1.target,param1.currentTarget,_loc2_);
         if(!_loc2_ || _loc2_.enabled == false || _loc2_.dragEnabled == false)
         {
            return;
         }
         if(param1.buttonIdx == 0)
         {
            return;
         }
         if(this._activeItems == 1)
         {
            SrvContextMenu.show([{
               "name":LocalizationData.getName("sell"),
               "click_function":this.sellElement
            }]);
         }
         else
         {
            SrvContextMenu.show([{
               "name":LocalizationData.getName("buy"),
               "click_function":this.buyElement
            }]);
         }
      }
      
      protected function changeActiveItems(param1:Event) : void
      {
         this._activeItems = mainTabBar.selectedIndex;
         this.changeInventoryFilterFromFilters(null);
      }
      
      protected function changeInventoryFilterFromSeller(param1:Event) : void
      {
         itemsTileList.selectedIndex = -1;
         itemsTileList.validateNow();
         this.changeInventoryFilterFromFilters(null);
      }
      
      override protected function changeInventoryFilterFromFilters(param1:Event) : void
      {
         var _loc2_:Array = optionControl.filterList.getSelectedIndexes();
         var _loc3_:Object = optionControl.getFilterOptions();
         var _loc4_:Boolean = Boolean(_loc3_.allTraders);
         trace("fromFilter",sellersTabPage.selectedIndex,_loc4_,sellersTabPage.mouseEnabled);
         if(_loc4_ && sellersTabPage.mouseEnabled)
         {
            sellersTabPage.enabled = false;
         }
         else if(!_loc4_ && !sellersTabPage.mouseEnabled)
         {
            sellersTabPage.enabled = true;
         }
         if(sellersTabPage.dataProvider[sellersTabPage.selectedIndex])
         {
            this.ApplyInventoryFilter(_loc2_,inventoryTabPage.selectedIndex,sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id,_loc3_);
         }
         scrollBar.setSize(scrollBar.width,itemsTileList.height);
         scrollBar.setActualSize(scrollBar.width,itemsTileList.height);
      }
      
      override protected function changeInventoryFilter(param1:Event) : void
      {
         this.diod_light.x = inventoryTabPage.x + inventoryTabPage.selectedIndex * inventoryTabPage.buttonWidth - this._diodShift;
         super.changeInventoryFilter(param1);
         var _loc2_:Array = optionControl.filterList.getSelectedIndexes();
         var _loc3_:Object = optionControl.getFilterOptions();
         this.ApplyInventoryFilter(_loc2_,inventoryTabPage.selectedIndex,sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id,_loc3_);
      }
      
      protected function ApplyInventoryFilter(param1:Array = null, param2:uint = 0, param3:int = 0, param4:Object = null) : void
      {
         var currentItems:Array;
         var filteredItems:Array;
         var l:uint;
         var fullCheck:Boolean;
         var sellerId:int = 0;
         var i:uint = 0;
         var j:uint = 0;
         var cat:int = 0;
         var paperDoll:PaperDoll = null;
         var categoryes:Array = param1;
         var category:uint = param2;
         var seller:int = param3;
         var options:Object = param4;
         var isEnabled:Function = function(param1:Object):Boolean
         {
            if(Boolean(param1.is_stack) && param1.condition_or_stack == 0)
            {
               return false;
            }
            return true;
         };
         var isStacked:Function = function(param1:Object):Boolean
         {
            if(Boolean(param1.is_stack) && Boolean(param1.condition_or_stack == 0) && param1.descriptor != 200)
            {
               return false;
            }
            return true;
         };
         var isSeller:Function = function(param1:Object, param2:int):Boolean
         {
            var _loc3_:int = 0;
            if(param2 != -1)
            {
               return param2 == seller;
            }
            if(param1.sellers is Array)
            {
               _loc3_ = 0;
               while(_loc3_ < param1.sellers.length)
               {
                  if(seller == param1.sellers[_loc3_].faction_id)
                  {
                     return true;
                  }
                  _loc3_++;
               }
            }
            return false;
         };
         var checkBaseOptions:Function = function(param1:Object):Boolean
         {
            var _loc2_:Boolean = options.weapons == 2 || getCategory(param1.category) != 2 || (param1.one_handed && options.weapons == 0 || param1.one_handed == false && options.weapons == 1);
            return (options.allTraders || isSeller(param1,param1.faction_id)) && _loc2_ && Boolean(isStacked(param1)) && (!options.onlyEnabled || Boolean(isEnabled(param1)));
         };
         var showWeapons:Boolean = category == 2;
         optionControl.showWeaponsSort(showWeapons);
         currentItems = this._activeItems == 0 ? this._shopItems : this._inventoryItems;
         trace("ApplyInventoryFilter",currentItems ? currentItems.length : "no_items");
         if(currentItems == null)
         {
            return;
         }
         filteredItems = new Array();
         l = currentItems.length;
         if(category == 0)
         {
            i = 0;
            while(i < l)
            {
               if(checkBaseOptions(currentItems[i]))
               {
                  filteredItems.push(currentItems[i]);
               }
               i++;
            }
            if(this._activeItems == 0)
            {
               sellerId = options.allTraders ? -1 : seller;
               this.deleteDoubleItems(filteredItems,sellerId);
               filteredItems.sortOn(["buy_value",options.sortFirst,"super_category","category",options.sortSecond,"factionId"],Array.NUMERIC);
            }
            else
            {
               filteredItems.sortOn([options.sortFirst,"super_category","category",options.sortSecond,"factionId"],Array.NUMERIC);
            }
            itemsTileList.dataProvider = new DataProvider(filteredItems);
            return;
         }
         fullCheck = !(categoryes == null || categoryes.length == 0);
         if(fullCheck)
         {
            i = 0;
            while(i < l)
            {
               j = 0;
               while(j < categoryes.length)
               {
                  cat = int(categoryes[j]);
                  if(cat == -13)
                  {
                     paperDoll = parent["player_profile"].profileItems;
                     if(paperDoll.getWeaponComp(this._inventoryItems[i].dictId) && Boolean(checkBaseOptions(this._inventoryItems[i])))
                     {
                        filteredItems.push(this._inventoryItems[i]);
                        break;
                     }
                  }
                  else if(cat == currentItems[i].category && Boolean(checkBaseOptions(currentItems[i])))
                  {
                     filteredItems.push(currentItems[i]);
                     break;
                  }
                  j++;
               }
               i++;
            }
         }
         else
         {
            i = 0;
            while(i < l)
            {
               if(category == getCategory(currentItems[i].category) && Boolean(checkBaseOptions(currentItems[i])))
               {
                  filteredItems.push(currentItems[i]);
               }
               i++;
            }
         }
         if(this._activeItems == 0)
         {
            sellerId = options.allTraders ? -1 : seller;
            this.deleteDoubleItems(filteredItems,sellerId);
         }
         if(this._activeItems == 0)
         {
            filteredItems.sortOn(["buy_value",options.sortFirst,"super_category","category",options.sortSecond,"factionId"],Array.NUMERIC);
         }
         else
         {
            filteredItems.sortOn([options.sortFirst,"super_category","category",options.sortSecond,"factionId"],Array.NUMERIC);
         }
         itemsTileList.dataProvider = new DataProvider(filteredItems);
      }
   }
}


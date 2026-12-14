package survarium.controls
{
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.utils.Dictionary;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.TileList;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.ListEvent;
   import survarium.core.Icon;
   import survarium.data.IconContainer;
   import survarium.data.LocalizationData;
   import survarium.paperdoll.PaperDoll;
   
   public class GangShop extends FiltersWindow
   {
      
      public static var buyFunction:Function;
      
      private static var id:GangShop;
      
      public static const NEW_ITEMS_COUNT_CHANGED:String = "newItemsCountChanged";
      
      protected static var _sellers:Array = new Array();
      
      protected var _inventory:InventoryList;
      
      protected var _reputationContainer:QuestWindow;
      
      protected var _levels:Array = [];
      
      protected var _names:Array = [[],[],[],[],[],[],[]];
      
      protected var _items:Array = [];
      
      protected var _reputations:Array = [];
      
      protected var _currentItems:Array;
      
      protected var _currentProgress:Array = [0,0,0,0,0,0];
      
      protected var _unlockedLevel:Array = [0,0,0,0,0,0];
      
      protected var _itemsDict:Dictionary = new Dictionary();
      
      public var btn_buy:Button;
      
      protected var _factionBonus:Array = [];
      
      protected var _new_objects:Array = [];
      
      protected var _newItems:uint = 0;
      
      protected var disabled:Array = ["","","","",""];
      
      public function GangShop()
      {
         super();
         id = this;
      }
      
      public static function getInstance() : GangShop
      {
         return id;
      }
      
      public static function getSellerName(param1:uint) : String
      {
         var _loc2_:String = "noSuchSeller";
         var _loc3_:int = 0;
         while(_loc3_ < _sellers.length)
         {
            if(_sellers[_loc3_].faction_id == param1)
            {
               _loc2_ = _sellers[_loc3_].name;
               break;
            }
            _loc3_++;
         }
         return _loc2_;
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         this.btn_buy.addEventListener(ButtonEvent.CLICK,this.onBuyItem);
         LocalizationData.addButton(this.btn_buy,"buy");
      }
      
      override public function set width(param1:Number) : void
      {
         super.width = param1;
         btn_close2.x = param1 - 4 - btn_close2.width;
         this.btn_buy.x = btn_close2.x - 7 - this.btn_buy.width;
      }
      
      override public function set height(param1:Number) : void
      {
         super.height = param1;
         btn_close2.y = this.btn_buy.y = background.height - this.btn_buy.height - 3;
      }
      
      public function setFactionBonus(param1:Array) : void
      {
         this._factionBonus = param1;
         invalidateData();
      }
      
      override public function forEachItem(param1:Function) : void
      {
         var _loc3_:uint = 0;
         var _loc2_:uint = 0;
         while(_loc2_ < this._items.length)
         {
            if(this._items[_loc2_])
            {
               _loc3_ = 0;
               while(_loc3_ < this._items[_loc2_].length)
               {
                  if(param1(this._items[_loc2_][_loc3_]))
                  {
                     return;
                  }
                  _loc3_++;
               }
            }
            _loc2_++;
         }
      }
      
      public function setInventory(param1:InventoryList) : void
      {
         this._inventory = param1;
      }
      
      public function setupShopItems(param1:Array) : void
      {
         var objects:Array;
         var i:uint;
         var k:uint;
         var obj:Object = null;
         var seller:int = 0;
         var descrData:Object = null;
         var p:Array = param1;
         var getSellerName:Function = function(param1:int):String
         {
            if(!_sellers)
            {
               return "name";
            }
            var _loc2_:uint = 0;
            while(_loc2_ < _sellers.length)
            {
               if(_sellers.faction_id == param1)
               {
                  return _sellers.name;
               }
               _loc2_++;
            }
            return "name";
         };
         var noSeller:Function = function(param1:Array, param2:uint):Boolean
         {
            var _loc3_:uint = 0;
            while(_loc3_ < param1.length)
            {
               if(param1[_loc3_].faction_id == param2)
               {
                  return false;
               }
               _loc3_++;
            }
            return true;
         };
         trace("setupShopItems::",p.length);
         objects = [];
         i = 0;
         while(i < p.length)
         {
            obj = this.createItem(p[i].dictId);
            seller = p[i].faction_id != undefined ? int(p[i].faction_id) : int(p[i].seller);
            if(p[i].one_handed != undefined)
            {
               obj.one_handed = p[i].one_handed;
            }
            obj.level = p[i].level;
            obj.seller = seller;
            obj.faction_id = seller;
            obj.modifiers = obj.default_modifiers;
            if(!this._items[seller])
            {
               this._items[seller] = [];
            }
            trace("setupShopItem::",p[i].dictId,"faction:",p[i].faction_id,p[i].seller,"mods::",obj.modifiers,"cost::",p[i].cost);
            this._items[seller].push(obj);
            obj.cost = p[i].cost;
            obj.price = obj.cost;
            obj.canBuy = true;
            obj.buy_value = !obj.canBuy;
            obj.condition_or_stack = p[i].condition_or_stack;
            obj.count = 0;
            objects[i] = obj;
            i++;
         }
         k = 0;
         while(k < objects.length)
         {
            seller = int(objects[k].seller);
            descrData = _itemDescriptor.getItemDescription(objects[k].dictId);
            descrData.cost = objects[k].cost;
            if(descrData.sellers == undefined)
            {
               descrData.sellers = [{
                  "name":getSellerName(seller),
                  "faction_id":seller,
                  "label":"some label"
               }];
            }
            else if(noSeller(descrData.sellers,seller))
            {
               descrData.sellers.push({
                  "name":getSellerName(seller),
                  "faction_id":seller,
                  "label":"some label"
               });
            }
            objects[k].sellers = descrData.sellers;
            k++;
         }
      }
      
      private function OnNewRender(param1:Event) : void
      {
         trace("onRender::");
         removeEventListener(param1.type,this.OnNewRender);
         this.setupShopItems(this._new_objects);
      }
      
      public function setupLevelData(param1:Array) : void
      {
         var _loc4_:uint = 0;
         var _loc5_:uint = 0;
         var _loc6_:String = null;
         var _loc7_:uint = 0;
         var _loc2_:uint = param1.length;
         var _loc3_:uint = 0;
         while(_loc3_ < _loc2_)
         {
            _loc4_ = uint(param1[_loc3_].faction_id);
            _loc5_ = uint(param1[_loc3_].level);
            _loc6_ = param1[_loc3_].name;
            _loc7_ = uint(param1[_loc3_].reputation);
            this._names[_loc4_][_loc5_] = _loc6_;
            if(!this._reputations[_loc4_])
            {
               this._reputations[_loc4_] = [];
            }
            this._reputations[_loc4_][_loc5_] = _loc7_;
            _loc3_++;
         }
      }
      
      public function setupShopDataLevel(param1:uint, param2:Array, param3:uint, param4:String, param5:uint) : void
      {
         var i:uint;
         var k:uint;
         var objects:Array = null;
         var obj:Object = null;
         var descrData:Object = null;
         var supper:Array = null;
         var traders:int = 0;
         var seller:uint = param1;
         var p:Array = param2;
         var level:uint = param3;
         var name:String = param4;
         var reputation:uint = param5;
         var getSellerName:Function = function(param1:int):String
         {
            var _loc2_:uint = 0;
            while(_loc2_ < sellersTabPage.dataProvider.length)
            {
               if(sellersTabPage.dataProvider[_loc2_].faction_id == param1)
               {
                  return sellersTabPage.dataProvider[_loc2_].name;
               }
               _loc2_++;
            }
            return "name";
         };
         var noSeller:Function = function(param1:Array, param2:uint):Boolean
         {
            var _loc3_:uint = 0;
            while(_loc3_ < param1.length)
            {
               if(param1[_loc3_].faction_id == param2)
               {
                  return false;
               }
               _loc3_++;
            }
            return true;
         };
         objects = new Array();
         if(!this._levels[seller])
         {
            this._levels[seller] = new Array();
         }
         trace("setupShopDataLevel:",seller,level,"items::",p.length,name,reputation);
         this._names[seller][level] = name;
         if(!this._reputations[seller])
         {
            this._reputations[seller] = [];
         }
         this._reputations[seller][level] = reputation;
         if(!p.length)
         {
            if(seller == 4 && level == 10)
            {
               this.setupShopItems(this._new_objects);
            }
            return;
         }
         this._items[seller] = new Array();
         i = 0;
         while(i < p.length)
         {
            obj = p[i];
            obj.level = level;
            obj.seller = seller;
            this._new_objects.push(obj);
            i++;
         }
         if(seller == 4 && level == 10)
         {
            this.setupShopItems(this._new_objects);
         }
      }
      
      public function getNewItems() : uint
      {
         return this._newItems;
      }
      
      public function unclockItem() : void
      {
         if(this._newItems > 0)
         {
            --this._newItems;
         }
      }
      
      public function setPlayerProgress(param1:uint, param2:uint, param3:uint, param4:String) : void
      {
         var _loc7_:uint = 0;
         var _loc8_:Object = null;
         var _loc9_:Boolean = false;
         trace("setPlayerProgress",param1,param2,param3,param4,"trade::",isInvalid(InvalidationType.DATA));
         this._unlockedLevel[param1] = param2;
         this._currentProgress[param1] = param3;
         if(param4 != "")
         {
            this.disabled[param1] = param4;
         }
         else
         {
            this.disabled[param1] = "";
         }
         var _loc5_:uint = 0;
         if(!isInvalid(InvalidationType.DATA))
         {
            this._newItems = 0;
         }
         var _loc6_:uint = this._newItems;
         if(this._items[param1])
         {
            _loc7_ = 0;
            while(_loc7_ < this._items[param1].length)
            {
               _loc8_ = this._items[param1][_loc7_];
               _loc9_ = this._unlockedLevel[param1] >= _loc8_.level;
               if(_loc8_.canBuy == false && _loc9_)
               {
                  trace("updateItemCanBuy_onProgress:: item_level",_loc8_.name,_loc8_.level,_loc5_,"unlocked_level:",this._unlockedLevel[param1]);
                  _loc5_++;
                  _loc8_.isNew = true;
               }
               _loc8_.canBuy = _loc9_;
               _loc8_.buy_value = !_loc8_.canBuy;
               _loc8_.lock_text = "item_sell_precondition_faction_" + param1;
               _loc8_.lock_text2 = this._names[param1][_loc8_.level];
               _loc7_++;
            }
         }
         trace("totalNewItems::",this._newItems);
         this._newItems += _loc5_;
         if(_loc6_ != _loc5_)
         {
            dispatchEvent(new Event(NEW_ITEMS_COUNT_CHANGED));
         }
         invalidateData();
      }
      
      public function getItemSeller(param1:int) : uint
      {
         var _loc5_:uint = 0;
         var _loc2_:uint = uint.MAX_VALUE;
         var _loc3_:uint = 0;
         trace("getItemSeller",this._items.length);
         var _loc4_:uint = 0;
         while(_loc4_ < this._items.length)
         {
            if(this._items[_loc4_])
            {
               _loc5_ = 0;
               while(_loc5_ < this._items[_loc4_].length)
               {
                  if(this._items[_loc4_][_loc5_].dictId == param1)
                  {
                     if(this._items[_loc4_][_loc5_].cost < _loc2_)
                     {
                        _loc2_ = uint(this._items[_loc4_][_loc5_].cost);
                        _loc3_ = uint(this._items[_loc4_][_loc5_].seller);
                     }
                  }
                  _loc5_++;
               }
            }
            _loc4_++;
         }
         return _loc3_;
      }
      
      public function onPlayerMoneyUpdate(param1:Event = null) : void
      {
         itemsTileList.invalidate(InvalidationType.ALL);
      }
      
      public function registerReputationsContainer(param1:QuestWindow) : void
      {
         this._reputationContainer = param1;
      }
      
      public function registerBuyFunction(param1:Function) : void
      {
         buyFunction = param1;
      }
      
      public function getItemPrice(param1:uint) : uint
      {
         if(this._itemsDict[param1])
         {
            return this._itemsDict[param1].cost;
         }
         return 0;
      }
      
      override public function fillSellers(param1:Array) : void
      {
         _sellers = param1;
         parent["inventory_list"].fillSellers(param1);
         LocalizationData.addCallback(this.onLocalSeller,"non_faction_items");
      }
      
      public function selectTrader(param1:int) : void
      {
      }
      
      public function callTrader() : void
      {
      }
      
      public function getAciveSeller() : int
      {
         return sellersTabPage.selectedIndex != -1 ? uint(sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id) : 0;
      }
      
      override protected function onNewIndex(param1:ListEvent) : void
      {
         if(param1.itemData)
         {
            if(PlayerInfo.genericMoney >= param1.itemData.cost)
            {
               this.btn_buy.enabled = true;
            }
            else
            {
               this.btn_buy.enabled = false;
            }
         }
         else
         {
            this.btn_buy.enabled = false;
         }
      }
      
      override protected function draw() : void
      {
         var _loc1_:Array = null;
         var _loc2_:* = undefined;
         var _loc3_:IconContainer = null;
         var _loc4_:int = 0;
         var _loc5_:uint = 0;
         var _loc6_:String = null;
         var _loc7_:int = 0;
         var _loc8_:int = 0;
         var _loc9_:IconContainer = null;
         var _loc10_:int = 0;
         var _loc11_:int = 0;
         var _loc12_:int = 0;
         var _loc13_:int = 0;
         var _loc14_:int = 0;
         var _loc15_:String = null;
         var _loc16_:String = null;
         var _loc17_:Array = null;
         var _loc18_:int = 0;
         var _loc19_:Boolean = false;
         var _loc20_:uint = 0;
         var _loc21_:Object = null;
         var _loc22_:Object = null;
         var _loc23_:Icon = null;
         super.draw();
         if(Boolean(isInvalid(InvalidationType.DATA)) && Boolean(this._reputations) && Boolean(this._reputationContainer))
         {
            _loc1_ = new Array();
            for(_loc2_ in this._reputations)
            {
               _loc6_ = "";
               _loc7_ = 0;
               while(_loc7_ < _sellers.length)
               {
                  if(_sellers[_loc7_].faction_id == _loc2_)
                  {
                     _loc6_ = _sellers[_loc7_].name;
                     break;
                  }
                  _loc7_++;
               }
               _loc8_ = 0;
               _loc7_ = 0;
               while(_loc7_ < this._factionBonus.length)
               {
                  if(this._factionBonus[_loc7_].faction_id == _loc2_)
                  {
                     _loc8_ = int(this._factionBonus[_loc7_].bonus);
                     break;
                  }
                  _loc7_++;
               }
               _loc9_ = IconContainer.getInstance("factionIconsBig");
               if(_loc6_)
               {
                  _loc10_ = int(this._unlockedLevel[_loc2_]);
                  _loc11_ = int(this._reputations[_loc2_][_loc10_]);
                  if(this._reputations[_loc2_][_loc10_ + 1] == undefined)
                  {
                     _loc12_ = int(this._reputations[_loc2_][_loc10_]);
                     _loc13_ = int(this._reputations[_loc2_][_loc10_]);
                  }
                  else
                  {
                     _loc12_ = this._reputations[_loc2_][_loc10_ + 1] - _loc11_;
                     _loc13_ = int(this._reputations[_loc2_][_loc10_ + 1]);
                  }
                  _loc14_ = _loc13_ == _loc11_ ? _loc13_ : int(this._currentProgress[_loc2_] - _loc11_);
                  _loc15_ = "";
                  if(this.disabled[_loc2_] != "")
                  {
                     _loc15_ = this.disabled[_loc2_];
                  }
                  else
                  {
                     _loc15_ = this._names[_loc2_][_loc10_];
                  }
                  _loc16_ = "";
                  _loc17_ = this._names[_loc2_];
                  _loc18_ = 0;
                  while(_loc18_ < _loc17_.length)
                  {
                     if(_loc10_ == _loc18_)
                     {
                        _loc16_ += this.styledChar(_loc17_[_loc18_],"current") + "\n";
                     }
                     else
                     {
                        _loc16_ += _loc17_[_loc18_] + "\n";
                     }
                     _loc18_++;
                  }
                  _loc19_ = this.disabled[_loc2_] == "";
                  trace("addRepItem::",_loc14_ / _loc12_ * 100,_loc6_,"reputation_progress::",this._currentProgress[_loc2_],"Level::",_loc10_,"cur::",_loc14_,"tot",_loc12_,"prev",_loc11_,this._names[_loc2_][_loc10_],"|",this._reputations[_loc2_][0],"unl::",this._reputations[_loc2_][_loc10_],"unl_nxt::",this._reputations[_loc2_][_loc10_ + 1],this._currentProgress[_loc2_],"::",this._currentProgress[_loc2_] / this._reputations[_loc2_][_loc10_] * 100);
                  _loc1_.push({
                     "faction_bonus":(_loc8_ == 0 ? "" : (_loc8_ > 0 ? "+" : "") + _loc8_.toString()),
                     "faction_hint":_loc16_,
                     "faction_progress":(_loc19_ ? int(_loc14_ / _loc12_ * 100) : 0),
                     "faction_label":String(String(Math.min(this._currentProgress[_loc2_],_loc13_)) + "/" + String(_loc13_)),
                     "faction_name":_loc6_,
                     "faction_icon":_loc2_,
                     "faction_status":_loc15_,
                     "faction_enabled":_loc19_,
                     "faction_color_state":(_loc19_ ? 10477451 : 15101265)
                  });
               }
            }
            this._reputationContainer.setFactionProgress(_loc1_);
            _loc3_ = IconContainer.getInstance("factionItemIcons");
            _loc5_ = 0;
            while(_loc5_ < this._items.length)
            {
               _loc20_ = 0;
               while(_loc20_ < this._items[_loc5_].length)
               {
                  _loc21_ = this._items[_loc5_][_loc20_];
                  _loc22_ = _itemDescriptor.getItemDescription(_loc21_.dictId);
                  _loc21_.sellers = _loc22_.sellers;
                  _loc23_ = _loc3_.getIcon(_loc21_.faction_id * 3 + 2);
                  _loc21_.seller_icon = _loc23_;
                  _loc20_++;
               }
               _loc5_++;
            }
            if(this._inventory)
            {
               this._inventory.setupShopItems(this.getAllItems());
            }
         }
      }
      
      protected function styledChar(param1:String, param2:String) : String
      {
         param1 = param1.split("<").join("&lt;");
         return "<" + param2 + ">" + param1 + "</" + param2 + ">";
      }
      
      protected function onBuyItem(param1:Event) : void
      {
         var _loc3_:Object = null;
         var _loc4_:PlayerProfile = null;
         trace("onBuyItem");
         var _loc2_:* = itemsTileList.getRendererAt(itemsTileList.selectedIndex,itemsTileList.scrollPosition);
         if(Boolean(_loc2_) && Boolean(_loc2_.data))
         {
            _loc3_ = _loc2_.data;
            _loc4_ = parent["player_profile"];
            GangShop.buyFunction(_loc4_.profileId,_loc3_.id,_loc3_.dictId,_loc3_.descriptor,100,_loc3_.count,_loc3_.cost,_loc3_.seller);
         }
      }
      
      override protected function configureInventoryTab() : void
      {
         super.configureInventoryTab();
         doubleClickEnabled = true;
         sellersTabPage.addEventListener(ListEvent.INDEX_CHANGE,this.changeSellerFilter);
         itemsTileList.addEventListener(ListEvent.ITEM_DOUBLE_CLICK,this.onBuyItem);
         this.btn_buy.enabled = false;
         this._items[0] = [];
      }
      
      protected function getAllItems() : Array
      {
         var _loc1_:Array = [];
         trace("getAllItemsSt::",this._items.length);
         var _loc2_:uint = 0;
         while(_loc2_ < this._items.length)
         {
            _loc1_ = _loc1_.concat(this._items[_loc2_]);
            _loc2_++;
         }
         trace("getAllItems::",_loc1_.length);
         return _loc1_;
      }
      
      protected function getItemsBySellers(param1:int) : Array
      {
         return this._items[param1];
      }
      
      override protected function changeInventoryFilterFromFilters(param1:Event) : void
      {
         var _loc2_:Array = optionControl.filterList.getSelectedIndexes();
         this.ApplyInventoryFilter(_loc2_,inventoryTabPage.selectedIndex,this._currentItems,itemsTileList);
      }
      
      protected function changeSellerFilter(param1:Event) : void
      {
         var _loc3_:Array = null;
         var _loc4_:int = 0;
         itemsTileList.selectedIndex = -1;
         var _loc2_:uint = sellersTabPage.selectedIndex != -1 ? uint(sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id) : 0;
         ExternalInterface.call("trader_changed",_loc2_);
         if(this._items[_loc2_])
         {
            _loc3_ = optionControl.filterList.getSelectedIndexes();
            _loc4_ = sellersTabPage.selectedIndex + 1;
            this._currentItems = this.getItemsBySellers(_loc4_);
            this.ApplyInventoryFilter(_loc3_,inventoryTabPage.selectedIndex,this._currentItems,itemsTileList);
         }
      }
      
      override protected function changeInventoryFilter(param1:Event) : void
      {
         super.changeInventoryFilter(param1);
         var _loc2_:Array = optionControl.filterList.getSelectedIndexes();
         this.ApplyInventoryFilter(_loc2_,inventoryTabPage.selectedIndex,this._currentItems,itemsTileList);
      }
      
      protected function ApplyInventoryFilter(param1:Array, param2:int, param3:Array, param4:TileList) : void
      {
         var _loc9_:uint = 0;
         var _loc10_:int = 0;
         var _loc11_:PaperDoll = null;
         var _loc12_:uint = 0;
      }
      
      protected function onLocalSeller(param1:String) : void
      {
         parent["inventory_list"].fillSellers(_sellers);
      }
      
      protected function createItem(param1:int) : Object
      {
         var _loc4_:IconContainer = null;
         var _loc2_:Object = new Object();
         _loc2_.dictId = param1;
         var _loc3_:Object = _itemDescriptor.getItemDescription(param1);
         if(getCategory(_loc3_.category) == 1)
         {
            _loc4_ = IconContainer.getInstance("equipment");
         }
         else if(getCategory(_loc3_.category) == 2)
         {
            _loc4_ = IconContainer.getInstance("weapons");
         }
         else
         {
            _loc4_ = IconContainer.getInstance("consumables");
         }
         if(!_loc4_)
         {
            return null;
         }
         if(_loc3_.modifiers == undefined)
         {
            _loc3_.modifiers = [];
         }
         _loc2_.default_modifiers = _loc3_.modifiers;
         _loc2_.is_weapon = getCategory(_loc3_.category) == 2;
         _loc2_.one_handed = _loc3_.one_handed;
         _loc2_.name = _loc3_.name;
         _loc2_.item_level = _loc3_.level;
         if(_loc3_.descr)
         {
            _loc2_.item_description = _loc3_.descr;
         }
         _loc2_.properties = _loc3_.item_properties;
         _loc2_.descriptor = 200;
         _loc2_.category = _loc3_.category;
         _loc2_.iconId = _loc3_.icon;
         _loc2_.icon = _loc4_.getIcon(_loc3_.icon);
         _loc2_.dragIcon = _loc4_.getIcon(_loc3_.icon);
         _loc2_.is_stack = _loc3_.is_stack;
         _loc2_.weight = _loc3_.weight;
         _loc2_.clip_size = _loc3_.clip_size;
         _loc2_.clips_in_bag = _loc3_.clips_in_bag;
         _loc2_.quick_slot_item_size = _loc3_.quick_slot_item_size;
         this._itemsDict[param1] = _loc2_;
         return _loc2_;
      }
   }
}


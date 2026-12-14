package survarium.controls
{
   import fl.transitions.easing.Strong;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.external.*;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import scaleform.clik.controls.Button;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.DragEvent;
   import scaleform.clik.events.IndexEvent;
   import scaleform.clik.layout.LayoutData;
   import scaleform.clik.motion.Tween;
   import survarium.ammo.AmmoShareLite;
   import survarium.core.Icon;
   import survarium.data.IconContainer;
   import survarium.data.LocalizationData;
   import survarium.paperdoll.PaperDoll;
   
   public class PlayerProfile extends MovieClip
   {
      
      private static var _ammoBags:uint = 10;
      
      private static var _pocketSize:uint = 5;
      
      private static var _weightC:Number = 0;
      
      private static var _weightM:Number = 0;
      
      public var layoutData:LayoutData;
      
      public var money_icon:MovieClip;
      
      public var _relocateFunction:Function;
      
      public var profileId:uint;
      
      public var profileItems:PaperDoll;
      
      public var _body:MovieClip;
      
      public var weight:TextField;
      
      public var btn_fix:Button;
      
      public var btn_apply:Button;
      
      public var btn_cancel:Button;
      
      public var btn_show_ammo:Button;
      
      public var tx_weight_label:TextField;
      
      public var tx_weight:TextField;
      
      public var tx_total_label:TextField;
      
      public var tx_total:TextField;
      
      public var checkbox_autobuy:Button;
      
      public var checkbox_autorepair:Button;
      
      public var ammo_container:MovieClip;
      
      public var armor_indicator:LabelDiffIndicator;
      
      public var isolation_indicator:LabelDiffIndicator;
      
      public var speed_indicator:LabelDiffIndicator;
      
      public var weight_indicator:LabelDiffIndicator;
      
      public var toast:MovieClip;
      
      private var _ammo_share:AmmoShareLite = new AmmoShareLite();
      
      private var _profiles:Array;
      
      private var _inventory:InventoryList;
      
      private var _iconContainer_profile:IconContainer;
      
      private var _tween:Tween;
      
      public function PlayerProfile()
      {
         super();
         addEventListener(Event.RENDER,this.init);
         this.toast.mouseEnabled = false;
         this.toast.visible = false;
      }
      
      public static function getAmmoBags() : uint
      {
         return _ammoBags;
      }
      
      public static function getPocketSize() : uint
      {
         return _pocketSize;
      }
      
      public static function getWeightCurrent() : Number
      {
         return _weightC;
      }
      
      public static function getWeightMax() : Number
      {
         return _weightM;
      }
      
      override public function set enabled(param1:Boolean) : void
      {
         this.profileItems.enabled = param1;
         this.btn_show_ammo.enabled = param1;
         this.profileItems.mouseChildren = param1;
         if(this.btn_show_ammo.selected && param1 == false)
         {
            this.onAmmoButton();
         }
      }
      
      override public function set x(param1:Number) : void
      {
         super.x = int(param1 * MainScene.scaleFactor) / MainScene.scaleFactor;
      }
      
      override public function set y(param1:Number) : void
      {
         super.y = int(param1 * MainScene.scaleFactor) / MainScene.scaleFactor;
      }
      
      public function get_ammo_share() : AmmoShareLite
      {
         return this._ammo_share;
      }
      
      public function registerIconContainerProfile(param1:IconContainer) : void
      {
         this._iconContainer_profile = param1;
      }
      
      public function registerInventory(param1:InventoryList) : void
      {
         this._inventory = param1;
         this.profileItems.registerInventory(this._inventory);
      }
      
      public function registerRelocateFunction(param1:Function) : void
      {
         trace("PP:registerRelocateFunction");
         this._relocateFunction = param1;
      }
      
      public function updateAmmoBags(param1:uint) : void
      {
         _ammoBags = param1;
      }
      
      public function updatePocketSize(param1:uint) : void
      {
         _pocketSize = param1;
      }
      
      public function setupProfiles(param1:Array) : void
      {
         this._profiles = param1;
         if(parent["statusPanel"])
         {
            parent["statusPanel"].setupProfiles(param1);
         }
      }
      
      public function updateSlots(param1:uint, param2:uint) : void
      {
         this.profileItems.openSlots(param2,param1);
      }
      
      public function updateWeight(param1:Number, param2:Number) : void
      {
         _weightC = param1;
         _weightM = param2;
         this.weight_indicator.maximum = _weightM;
         this.weight_indicator.value = _weightC;
         this.weight_indicator.compare = _weightC;
         this.profileItems.share_ammo.update(null,"player_profile");
      }
      
      public function selectProfile(param1:uint) : void
      {
         trace("TES_selectProfile",param1);
         parent["statusPanel"].selectProfile(param1);
      }
      
      public function onDrag(param1:DragEvent) : void
      {
         if(param1 == null || param1.dragData == null)
         {
            return;
         }
         if(param1.type == "dragStart")
         {
            this.profileItems.selectAgeements(param1.dragData.category,param1.dragData.dictId,param1.dragData.one_handed);
         }
         else
         {
            this.profileItems.deselectAgeements();
         }
      }
      
      public function fillAutoBuyItems(param1:Array) : void
      {
         this.profileItems.setFillArray(param1);
      }
      
      public function fillEquippedItems() : void
      {
         var _loc2_:uint = 0;
         var _loc3_:uint = 0;
         var _loc4_:Object = null;
         var _loc1_:DataProvider = this.profileItems.dataProvider as DataProvider;
         if(_loc1_)
         {
            _loc2_ = _loc1_.length;
            _loc3_ = 0;
            while(_loc3_ < _loc2_)
            {
               _loc4_ = this._inventory.getInventoryItem(_loc1_[_loc3_].id);
               if((Boolean(_loc4_)) && !_loc4_.is_stack)
               {
                  _loc4_.equipped = true;
               }
               _loc3_++;
            }
         }
      }
      
      public function fillProfileItems(param1:Object) : void
      {
         var _loc10_:uint = 0;
         var _loc11_:Object = null;
         var _loc12_:Object = null;
         var _loc13_:IconContainer = null;
         var _loc14_:Icon = null;
         var _loc15_:int = 0;
         var _loc16_:Sprite = null;
         var _loc17_:Sprite = null;
         trace("fillProfileItems",param1.items.length);
         this.profileId = param1.profileId;
         var _loc2_:int = 6;
         if(param1["slots"])
         {
            _loc2_ = int(param1["slots"]);
         }
         var _loc3_:DataProvider = this.profileItems.dataProvider as DataProvider;
         if(_loc3_)
         {
            _loc10_ = 0;
            while(_loc10_ < _loc3_.length)
            {
               _loc11_ = this._inventory.getInventoryItem(_loc3_[_loc10_].id);
               if((Boolean(_loc11_)) && !_loc11_.is_stack)
               {
                  _loc11_.equipped = false;
               }
               _loc10_++;
            }
         }
         var _loc4_:Array = param1.items;
         var _loc5_:Array = new Array();
         var _loc6_:Array = [0,0,0];
         var _loc7_:IconContainer = IconContainer.getInstance("factionItemIcons");
         var _loc8_:uint = 0;
         while(_loc8_ < _loc4_.length)
         {
            _loc12_ = this._inventory.getInventoryItem(_loc4_[_loc8_].itemId);
            if(!_loc12_.is_stack)
            {
               trace("equippedIs::",_loc4_[_loc8_].itemId);
               _loc12_.equipped = true;
            }
            if(!_loc12_)
            {
               trace("failed_to_get_item:",_loc4_[_loc8_].itemId);
            }
            else
            {
               if(FiltersWindow.getCategory(_loc12_.category) == 1)
               {
                  _loc13_ = IconContainer.getInstance("equipment");
               }
               else if(FiltersWindow.getCategory(_loc12_.category) == 2)
               {
                  _loc13_ = IconContainer.getInstance("weapons");
               }
               else
               {
                  _loc13_ = IconContainer.getInstance("consumables");
               }
               _loc15_ = int(_loc12_.faction_id);
               _loc14_ = _loc7_.getIcon(_loc15_ * 3 + 2);
               _loc16_ = _loc13_.getIcon(_loc12_.iconId);
               _loc17_ = _loc13_.getIcon(_loc12_.iconId);
               _loc5_.push({
                  "is_weapon":FiltersWindow.getCategory(_loc12_.category) == 2,
                  "one_handed":_loc12_.one_handed,
                  "id":_loc4_[_loc8_].itemId,
                  "faction_id":_loc15_,
                  "source":"paperdoll",
                  "item_level":_loc12_.item_level,
                  "name":_loc12_.name,
                  "cost":_loc12_.cost,
                  "dictId":_loc12_.dictId,
                  "properties":_loc12_.properties,
                  "slotId":_loc4_[_loc8_].slotId,
                  "icon":_loc16_,
                  "item_description":_loc12_.item_description,
                  "dragIcon":_loc16_,
                  "messIcon":_loc17_,
                  "category":_loc12_.category,
                  "count":_loc12_.count,
                  "condition":_loc12_.condition,
                  "is_stack":_loc12_.is_stack,
                  "condition_or_stack":_loc4_[_loc8_].condition_or_stack,
                  "inventory_count":_loc12_.condition_or_stack,
                  "weight":_loc12_.weight,
                  "clip_size":_loc12_.clip_size,
                  "sellers":_loc12_.sellers,
                  "seller_icon":_loc14_,
                  "quick_slot_item_size":_loc12_.quick_slot_item_size,
                  "modifiers":_loc12_.modifiers,
                  "default_modifiers":_loc12_.default_modifiers,
                  "modifiersHint":_loc12_.modifiersHint
               });
               trace("PlayerProfileAddItem::",_loc12_.name,_loc4_[_loc8_].itemId,_loc4_[_loc8_].slotId,_loc4_[_loc8_].condition_or_stack,"icon::",_loc12_.iconId);
               if(!_loc12_.is_stack)
               {
                  if(Boolean(_loc12_.sellers as Array) && (_loc12_.sellers as Array).length == 1)
                  {
                     _loc6_[_loc12_.sellers[0].faction_id] += 1;
                  }
                  else
                  {
                     _loc6_[0] += 1;
                  }
               }
            }
            _loc8_++;
         }
         var _loc9_:Number = 0;
         _loc8_ = 0;
         while(_loc8_ < _loc6_.length)
         {
            if(_loc6_[_loc8_] > _loc6_[_loc9_])
            {
               _loc9_ = _loc8_;
            }
            else if(_loc6_[_loc8_] == _loc6_[_loc9_])
            {
               _loc9_ = 0;
            }
            _loc8_++;
         }
         this.profileItems.dataProvider = new DataProvider(_loc5_);
         this._inventory.itemsTileList.dataProvider.invalidate();
      }
      
      public function fillPlayerData(param1:Object) : void
      {
         this.armor_indicator.value = param1.armor;
         this.isolation_indicator.value = param1.isolation;
         this.speed_indicator.value = param1.speed;
      }
      
      protected function onLocal(param1:String = "") : void
      {
         this.tx_weight_label.text = LocalizationData.getName("equipment_weight");
         this.ammo_container.tx_total_label.text = LocalizationData.getName("equipment_cost");
         this.btn_show_ammo.label = LocalizationData.getName("show_ammo");
         this.weight_indicator.label = LocalizationData.getName("equipment_weight");
         this.armor_indicator.label = "Броня";
         this.isolation_indicator.label = "Изоляция";
         this.speed_indicator.label = "Скорость";
         this.speed_indicator.postfix = "%";
         this.speed_indicator.prefix = "+";
         this.weight_indicator.postfix = LocalizationData.getName("postfix_weight");
      }
      
      private function init(param1:Event) : void
      {
         trace("PlayerProfileInit");
         LocalizationData.addCallback(this.onLocal,"equipment_weight");
         LocalizationData.addButton(this.ammo_container.btn_cancel,"cancel");
         LocalizationData.addButton(this.ammo_container.btn_apply,"refill_ammo_btn");
         LocalizationData.addButton(this.checkbox_autobuy,"auto_button_hint");
         this.checkbox_autorepair.visible = false;
         this.checkbox_autorepair.enabled = false;
         removeEventListener(Event.RENDER,this.init);
         this._ammo_share.autoBuyCheckBox = this.checkbox_autobuy;
         this.ammo_container.addChildAt(this._ammo_share,4);
         this._ammo_share.x = 10;
         this._ammo_share.y = 5;
         this._ammo_share.acceptButton = this.ammo_container.btn_apply;
         this._ammo_share.cancelButton = this.ammo_container.btn_cancel;
         this.tx_weight_label.autoSize = TextFieldAutoSize.LEFT;
         this.ammo_container.tx_total_label.autoSize = TextFieldAutoSize.LEFT;
         this._ammo_share.updateFunction = this.onTotalUpdate;
         this.btn_show_ammo.addEventListener(ButtonEvent.CLICK,this.onAmmoButton);
         this.ammo_container.shift = -550;
         this.ammo_container.addEventListener(Event.CLOSE,this.onAmmoButtonSwitch);
         this.armor_indicator.visible = false;
         this.isolation_indicator.visible = false;
         this.speed_indicator.visible = false;
      }
      
      private function onAmmoButtonSwitch(param1:Event) : void
      {
         if(this.btn_show_ammo.selected == true)
         {
            this.btn_show_ammo.selected = false;
            this.onAmmoButton();
         }
      }
      
      private function onAmmoButton(param1:Event = null) : void
      {
         trace("onAmmoButton",this.btn_show_ammo.selected,LocalizationData.getName("hide_ammo"),LocalizationData.getName("show_ammo"));
         if(this.btn_show_ammo.selected)
         {
            ExternalInterface.call("sound_play",10);
            this.btn_show_ammo.label = LocalizationData.getName("hide_ammo");
            if(this._tween)
            {
               this._tween.reset();
               this._tween.paused = true;
            }
            stage.focus = this.ammo_container;
            this._tween = new Tween(250,this.ammo_container,{"shift":0},{"ease":Strong.easeOut});
         }
         else
         {
            ExternalInterface.call("sound_play",9);
            this.btn_show_ammo.label = LocalizationData.getName("show_ammo");
            if(this._tween)
            {
               this._tween.reset();
               this._tween.paused = true;
            }
            stage.focus = this;
            this._tween = new Tween(250,this.ammo_container,{"shift":-550},{"ease":Strong.easeOut});
         }
      }
      
      private function onTotalUpdate(param1:String) : void
      {
         this.ammo_container.tx_total.text = param1;
      }
      
      private function changeIndexByFilter(param1:IndexEvent) : void
      {
         if(param1.index == 0)
         {
            this.profileItems.share_ammo.reflow(null,"playerProfile",4);
         }
         else
         {
            this.profileItems.share_ammo.reflow(null,"playerProfile",-1);
         }
      }
   }
}


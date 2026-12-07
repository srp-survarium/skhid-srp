package survarium.controls
{
   import flash.events.Event;
   import flash.external.*;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.data.DataProvider;
   import survarium.Util;
   import survarium.data.ItemData;
   import survarium.interfaces.IItemFactory;
   import survarium.interfaces.IPlayerProfile;
   
   public class PlayerProfileBase extends UIComponent implements IPlayerProfile
   {
      
      public var profileItems:*;
      
      protected var _inventory:IItemFactory;
      
      protected var _ammoBags:int;
      
      protected var _pocketSize:int;
      
      protected var _profileId:int;
      
      protected var _profiles:Array;
      
      // The profiles on the stage (the player's own, another player's window): an item's card
      // finds the kit its item is worn in among them (ArmourSet.kitOf).
      public static const shown:Array = [];
      
      public function PlayerProfileBase()
      {
         super();
         addEventListener(Event.RENDER,this.init);
         addEventListener(Event.ADDED_TO_STAGE,this.onShown);
         addEventListener(Event.REMOVED_FROM_STAGE,this.onHidden);
      }
      
      private function onShown(event:Event) : void
      {
         if(shown.indexOf(this) == -1)
         {
            shown.push(this);
         }
      }
      
      private function onHidden(event:Event) : void
      {
         var at:int = shown.indexOf(this);
         if(at != -1)
         {
            shown.splice(at,1);
         }
      }
      
      // Whether the kit shown wears the item `itemId`.
      public function wears(itemId:uint) : Boolean
      {
         var items:DataProvider = this.profileItems != null ? this.profileItems.dataProvider as DataProvider : null;
         for(var i:uint = 0; items != null && i < items.length; i++)
         {
            if(items[i] != null && items[i].itemId == itemId)
            {
               return true;
            }
         }
         return false;
      }
      
      // The dictionary ids of what the kit shown wears, slot by slot as the kit lists them.
      public function wornDicts() : Array
      {
         var items:DataProvider = this.profileItems != null ? this.profileItems.dataProvider as DataProvider : null;
         var dicts:Array = [];
         for(var i:uint = 0; items != null && i < items.length; i++)
         {
            if(items[i] != null)
            {
               dicts.push(uint(items[i].dictId));
            }
         }
         return dicts;
      }
      
      public function get profileId() : int
      {
         return this._profileId;
      }
      
      public function registerInventory(inventory:IItemFactory) : void
      {
         _inventory = inventory;
      }
      
      public function updateAmmoBags(ammoBags:uint) : void
      {
         _ammoBags = ammoBags;
      }
      
      public function getAmmoBags() : uint
      {
         return this._ammoBags;
      }
      
      public function updatePocketSize(pocketSize:uint) : void
      {
         _pocketSize = pocketSize;
      }
      
      public function getPocketSize() : uint
      {
         return this._pocketSize;
      }
      
      public function updateSlots(artifactSlots:uint, itemSlots:uint) : void
      {
         this.profileItems.openSlots(itemSlots,artifactSlots);
      }
      
      public function setupProfiles(profiles:Array) : void
      {
         _profiles = profiles;
      }
      
      protected function getItemData(item:Object) : ItemData
      {
         return this._inventory.createItemData(item);
      }
      
      protected function handleUnresolvedItem(item:Object) : void
      {
      }
      
      public function fillProfileItems(profile:Object) : void
      {
         trace("PPB:fillProfileItems",profile.items.length,this.profileItems,this._inventory);
         _profileId = profile.profileId;
         var items:Array = profile.items;
         var profileItemList:Array = new Array();
         var count:uint = items.length;
         var i:uint = 0;
         var item:Object;
         var baseData:ItemData;
         var itemData:ItemData;
         while(i < count)
         {
            item = items[i];
            Util.logObject(item);
            baseData = this.getItemData(item);
            if(!baseData)
            {
               this.handleUnresolvedItem(item);
            }
            else
            {
               itemData = this.createItem(item,baseData);
               profileItemList.push(itemData);
               trace("PPB:PlayerProfileAddItem::",baseData.name,"count:",itemData.value,itemData.cost,items[i].itemId,items[i].slotId,items[i].condition_or_stack,"icon::",baseData.iconId);
            }
            i++;
         }
         if(profile.item_slots != undefined)
         {
            this.profileItems.openSlots(profile.item_slots,profile.artifact_slots);
         }
         this.profileItems.dataProvider = new DataProvider(profileItemList);
         trace("PPB:invalidateItems");
      }
      
      protected function createItem(item:Object, baseData:ItemData) : ItemData
      {
         trace("PPB:createItem::",item,baseData);
         var itemData:ItemData = baseData.clone();
         // a weapon's own name (item-names.md: ItemNames.stampViewed, stampOwn)
         if(item.srpName != null)
         {
            itemData.name = String(item.srpName);
         }
         if(item.enabled != undefined)
         {
            itemData.enabled = item.enabled;
         }
         else
         {
            itemData.enabled = true;
         }
         itemData.value = itemData.isStack ? item.condition_or_stack : baseData.value;
         itemData.slotId = item.slotId;
         return itemData;
      }
      
      // The pockets of the kit shown, another player's (the information window), before its items.
      public function showKitPockets(rules:PocketRules) : void
      {
         this.profileItems.showKitPockets(rules);
      }

      protected function init(event:Event) : void
      {
         removeEventListener(Event.RENDER,this.init);
      }
   }
}


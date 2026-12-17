package survarium.data
{
   import survarium.Util;
   import survarium.constants.SuperCategory;
   import survarium.core.Icon;
   import survarium.item.WeaponParts;
   import survarium.upgrade.ReticleChoice;
   
   public class ItemData
   {
      
      public var superCategory:uint;
      
      public var category:uint;
      
      public var value:uint;
      
      public var count:uint;
      
      public var dictId:uint;
      
      public var itemId:uint;
      
      public var iconId:uint;
      
      public var factionId:uint;
      
      public var descriptor:uint;
      
      public var cost:uint;
      
      
      public var price:uint;
      
      // Preserve the native grade for crafting prices, tank effects and copies.
      public var itemLevel:uint;

      public function get equipmentLevel() : uint
      {
         if(superCategory == SuperCategory.UPGRADES)
         {
            return 0;
         }
         return Util.equipmentLevel(itemLevel);
      }
      
      public var matchMakingLevel:uint;
      
      public var clipSize:uint;
      
      public var itemSize:Number = 0;
      
      public var quickSlotItemSize:Number = 0;
      
      public var requiredBags:Number = 0;
      
      public var clipsInBag:Number = 0;
      
      public var sellerLevel:uint;
      
      public var slotId:uint;
      
      public var slotTarget:uint;
      
      public var weaponTarget:uint;
      
      public var index:uint;
      
      public var type:uint;
      
      public var weight:Number = 0;
      
      public var rank:uint;
      
      
      public var camoAvailable:uint;
      
      public var decalAvailable:uint;
      
      public var upgradesAvailable:uint;
      
      public var modifierUpgraded:uint;
      
      
      public var dragEnabled:Boolean = false;
      
      public var isWeapon:Boolean = false;
      
      
      public var showed:Boolean = false;
      
      public var isNew:Boolean = false;
      
      public var enabled:Boolean;
      
      public var isStack:Boolean = false;
      
      public var oneHanded:Boolean = false;
      
      public var buyable:Boolean = false;
      
      public var buyValue:Boolean = false;
      
      public var canBuy:Boolean = false;
      
      public var equipped:Boolean = false;
      
      
      
      public var fromBundle:Boolean = false;
      
      public var name:String;

      // the dictionary's name; `name` is the account's own for a renamed item (item-names.md)
      public var stockName:String;
      
      public var itemDescription:String;
      
      public var modifiersDescription:String;
      
      public var tipText:String;
      
      public var lockText:String;
      
      public var unlockLevelLabel:String;
      
      public var modifiers:Array;
      
      public var modifiersDefault:Array;

      // Fitted parts travel as modifications, separate from the kit's three records.
      public var parts:WeaponParts;
      
      public var properties:Array;
      
      public var sellers:Array;
      
      public var ammoText:String;
      
      protected var _upgrades:Array;
      
      public var camoItem:int;
      
      public var decalItem:Array;
      
      public var additionalSlots:Array;

      // a collimator scope's reticle (the exe's srp_reticle, parsed once: InventoryList); null for an
      // item without the choice
      public var reticle:ReticleChoice;

      // A9 supplies the exact copy for a packed kit that only names its type.
      public var secondSightItem:uint;
      
      public var content:Array;
      
      public var icon:Icon;
      
      public var dragIcon:Icon;
      
      public var messIcon:Icon;
      
      public var sellerIcon:Icon;

      // Which drawing of the item this is (lobby-prediction.md, "A kit change draws what differs"):
      // the inventory gives an item a new stamp when it makes it and when its entry changed, and a
      // copy has its original's. What shows an item (a paper doll cell) draws it again only for
      // another stamp.
      public var stamp:uint;

      private static var _stamps:uint = 0;

      public function ItemData()
      {
         super();
      }

      public function restamp() : void
      {
         this.stamp = ++_stamps;
      }
      
      public function set upgrades(value:Array) : void
      {
         _upgrades = value;
      }
      
      public function get upgrades() : Array
      {
         return this._upgrades;
      }

      public function get hasUpgrades() : Boolean
      {
         return this.parts != null || (this._upgrades != null && this._upgrades.length > 0);
      }
      
      public function clone() : ItemData
      {
         var itemData:ItemData = new ItemData();
         var origin:ItemData = this as ItemData;
         trace("ItemDataClone::",origin,origin.icon,origin.dragIcon,origin.messIcon,origin.sellerIcon);
         if(origin.icon)
         {
            itemData.icon = origin.icon.clone();
         }
         if(origin.dragIcon)
         {
            itemData.dragIcon = origin.dragIcon.clone();
         }
         if(origin.messIcon)
         {
            itemData.messIcon = origin.messIcon.clone();
         }
         if(origin.sellerIcon)
         {
            itemData.sellerIcon = origin.sellerIcon.clone();
         }
         itemData.stamp = origin.stamp;
         itemData.name = origin.name;
         itemData.decalItem = origin.decalItem;
         itemData.stockName = origin.stockName;
         itemData.camoItem = origin.camoItem;
         itemData.upgrades = origin.upgrades;
         itemData.ammoText = origin.ammoText;
         itemData.superCategory = origin.superCategory;
         itemData.category = origin.category;
         itemData.value = origin.value;
         itemData.count = origin.count;
         itemData.dictId = origin.dictId;
         itemData.itemId = origin.itemId;
         itemData.iconId = origin.iconId;
         itemData.factionId = origin.factionId;
         itemData.descriptor = origin.descriptor;
         itemData.cost = origin.cost;
         itemData.price = origin.price;
         itemData.itemLevel = origin.itemLevel;
         itemData.clipSize = origin.clipSize;
         itemData.itemSize = origin.itemSize;
         itemData.quickSlotItemSize = origin.quickSlotItemSize;
         itemData.requiredBags = origin.requiredBags;
         itemData.clipsInBag = origin.clipsInBag;
         itemData.modifierUpgraded = origin.modifierUpgraded;
         itemData.sellerLevel = origin.sellerLevel;
         itemData.slotId = origin.slotId;
         itemData.slotTarget = origin.slotTarget;
         itemData.weaponTarget = origin.weaponTarget;
         itemData.index = origin.index;
         itemData.type = origin.type;
         itemData.weight = origin.weight;
         itemData.rank = origin.rank;
         itemData.camoAvailable = origin.camoAvailable;
         itemData.decalAvailable = origin.decalAvailable;
         itemData.upgradesAvailable = origin.upgradesAvailable;
         itemData.isWeapon = origin.isWeapon;
         itemData.showed = origin.showed;
         itemData.isNew = origin.isNew;
         itemData.enabled = origin.enabled;
         itemData.isStack = origin.isStack;
         itemData.oneHanded = origin.oneHanded;
         itemData.buyable = origin.buyable;
         itemData.buyValue = origin.buyValue;
         itemData.canBuy = origin.canBuy;
         itemData.equipped = origin.equipped;
         itemData.name = origin.name;
         itemData.itemDescription = origin.itemDescription;
         itemData.modifiersDescription = origin.modifiersDescription;
         itemData.tipText = origin.tipText;
         itemData.lockText = origin.lockText;
         itemData.unlockLevelLabel = origin.unlockLevelLabel;
         itemData.modifiers = origin.modifiers;
         itemData.modifiersDefault = origin.modifiersDefault;
         itemData.parts = origin.parts;
         itemData.properties = origin.properties;
         itemData.sellers = origin.sellers;
         itemData.equipped = origin.equipped;
         itemData.fromBundle = origin.fromBundle;
         itemData.additionalSlots = origin.additionalSlots;
         itemData.reticle = origin.reticle;
         itemData.secondSightItem = origin.secondSightItem;
         return itemData;
      }
   }
}


package survarium.upgrade
{
   import fl.transitions.easing.Strong;
   import flash.display.DisplayObject;
   import flash.display.Sprite;
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import flash.geom.Rectangle;
   import survarium.player.LocalPlayerProfile;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import flash.utils.Dictionary;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.DragSlot;
   import scaleform.clik.controls.ScrollBar;
   import scaleform.clik.motion.Tween;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.DragEvent;
   import scaleform.gfx.MouseEventEx;
   import survarium.controls.InventoryList;
   import survarium.core.Icon;
   import survarium.data.IconContainer;
   import survarium.data.ItemData;
   import survarium.data.ItemDescriptor;
   import survarium.data.LocalizationData;
   import survarium.data.AttachmentStats;
   import survarium.data.PairedReload;
   import survarium.item.WeaponParts;
   import survarium.data.PartExcludes;
   import survarium.data.ModuleKinds;
   import survarium.data.SecondSights;
   import survarium.data.Guesses;
   import survarium.constants.ItemPlace;
   import survarium.constants.CosmeticSlot;
   import survarium.constants.ItemCategory;
   import survarium.constants.ItemDictId;
   import survarium.range.RangeEntry;
   import survarium.range.RangeLaunch;
   import survarium.range.RangeSandbox;
   import survarium.range.DeskMode;

   public class UpgradeWindow extends UIComponent
   {
      
      protected static var _itemsAgreements:Dictionary = new Dictionary();

      // What goes on each weapon, by the dictionary's items_compatibility pairs: the shop's scopes
      // and the muzzle devices and grips (the modules table's fits, docs/notes/attachments.md).
      public static var attachmentPairs:Dictionary = new Dictionary();

      // items_compatibility pairs a skin with the items it fits. The reverse index opens
      // Appearance even for pieces that cannot take regular paint (e.g. the Sniper gloves).
      public static var ownCamouflages:Dictionary = new Dictionary();
      private static var skinHosts:Dictionary = new Dictionary();

      // ModuleKinds by dict id: CosmeticSlot.MUZZLE or GRIP
      protected static var _moduleSlots:Dictionary;

      // SecondSights by weapon dict id: {optic dict id: its sides mask (SightPlace.bit)}
      protected static var _secondSights:Dictionary;

      public static var stockScopes:Dictionary = new Dictionary();
      
      public static var instance:UpgradeWindow;
      
      public static var hostDictId:int = -1;
      
      public static var textSizes:Dictionary = new Dictionary();
      
      public var item_compare:*;
      
      public var infoDescr:TextField;
      
      public var btnAccept:Button;
      
      public var btnCancel:Button;
      
      public var acceptDecalPosition:Button;
      
      public var cancelDecalPosition:Button;
      
      public var decalControl:MovieClip;
      
      public var container:MovieClip;
      
      public var infoContainer:MovieClip;
      
      public var dropSlots:MovieClip;
      
      public var decalSlot1:UpgradeSlot;
      
      public var decalSlot2:UpgradeSlot;
      
      public var decalSlot:UpgradeSlot;
      
      public var camoSlot:UpgradeSlot;

      // a weapon's muzzle device and grip (the attachments page; the scope is camoSlot)
      public var muzzleSlot:UpgradeSlot;

      public var gripSlot:UpgradeSlot;

      public var secondSightSlot:UpgradeSlot;

      // The side switch takes the place of the camera hint.
      public var previewHint:PreviewHint = new PreviewHint();
      public var placement:SecondSightPanel;

      // Slots 7 to 13 are fitted attachments on the original weapon.
      public static const PART_FIRST:int = 7;
      public static const PART_LAST:int = 13;
      // the paired magazine, whose four reloads PairedReload shows
      private static const PAIRED_MAG:int = 2682;
      public var partSlots:Array = [];

      // What a part stands in the way of, by gun (PartExcludes, made by
      // srp-lobby-tables from the server's rule, a thing at a time): rows
      // {part, thing, slot, needs}, the thing in that upgrade slot held only without the part, or
      // (needs) only with it.
      private static var _partBlocks:Dictionary;

      private static function partBlocks(base:int) : Array
      {
         var row:Object = null;
         if(!_partBlocks)
         {
            _partBlocks = new Dictionary();
            for each(row in PartExcludes.excludes)
            {
               addPartBlock(row,false);
            }
            for each(row in PartExcludes.needs)
            {
               addPartBlock(row,true);
            }
         }
         return Boolean(_partBlocks[base]) ? _partBlocks[base] as Array : [];
      }

      private static function addPartBlock(row:Object, needs:Boolean) : void
      {
         if(!_partBlocks[row.set])
         {
            _partBlocks[row.set] = [];
         }
         _partBlocks[row.set].push({part:int(row.part),thing:int(row.thing),slot:int(row.slot),needs:needs});
      }

      // What stands in the way of the item `dictId` going into the upgrade slot `slot` of the weapon
      // the window shows, as its slots show it: the card's line saying it, null for nothing. A part goes
      // on only without what it excludes (partBlocks), a module or paint only without the part that
      // excludes it; a part leaves its slot (`dictId` 0, or another part) only without what needs it;
      // no part changes while the kits are locked (waiting for a match, in one: the server's
      // busy_body_fit). The server refuses each of them: nothing is sent (takes).
      public function inTheWay(slot:int, dictId:int) : String
      {
         var block:Object = null;
         if(!WeaponParts.hasSlots(hostDictId))
         {
            return null;
         }
         if(slot >= PART_FIRST && this._sandbox == null && LocalPlayerProfile.kitsLocked)
         {
            return LocalizationData.getName("st_srp_parts_locked");
         }
         for each(block in partBlocks(hostDictId))
         {
            var partSlot:int = WeaponParts.slotOf(block.part);
            var worn:Boolean = this.heldIn(partSlot) == block.part;
            var held:Boolean = this.heldIn(block.slot) == block.thing;
            if(block.needs)
            {
               if(slot == partSlot && dictId != block.part && worn && held)
               {
                  return LocalizationData.format(dictId == 0 ? "st_srp_stays_with" : "st_srp_not_with",itemName(block.thing));
               }
            }
            else if(dictId == block.part && slot == partSlot && !worn && held)
            {
               return LocalizationData.format("st_srp_not_with",itemName(block.thing));
            }
            else if(dictId == block.thing && slot == block.slot && worn)
            {
               return LocalizationData.format("st_srp_not_with",itemName(block.part));
            }
         }
         return null;
      }

      // The dict id of what a slot of the window shows (the upgrade slot `slot`), 0 for nothing.
      private function heldIn(slot:int) : int
      {
         var shown:UpgradeSlot = null;
         var item:Object = null;
         if(this._sandbox != null)
         {
            return this._sandbox.dictIn(slot);
         }
         for each(shown in this._slots)
         {
            if(shown.index == slot && Boolean(shown.data))
            {
               item = inventoryItem(uint(shown.data.itemId));
               return Boolean(item) ? int(item.dictId) : 0;
            }
         }
         return 0;
      }

      private static function itemName(dictId:int) : String
      {
         var description:Object = ItemDescriptor.getItemDescriptor("InventoryItems").getItemDescription(dictId);
         return Boolean(description) ? String(description.name) : String(dictId);
      }

      // Why an item of the list goes into none of the weapon's slots that would take it (inTheWay of
      // each), null when one takes it as it stands or none would at all (the pairs: greyed).
      public function blockedWhy(item:Object) : String
      {
         var slot:UpgradeSlot = null;
         var why:String = null;
         var reason:String = null;
         for each(slot in this._slots)
         {
            if(!this.holdsHere(slot,int(item.category),int(item.dictId)))
            {
               continue;
            }
            reason = this.inTheWay(slot.index,int(item.dictId));
            if(reason == null)
            {
               return null;
            }
            why = reason;
         }
         return why;
      }

      // The card's line of what stands in the way while the window is open on a weapon: of the item in
      // a slot of the window (its card, cardSlot), what keeps it there; of an item of the list, what
      // keeps it out of the slot chosen, else of every slot that would take it. Null for nothing.
      public static function cardBlock(item:Object) : String
      {
         var slot:UpgradeSlot = null;
         if(!instance || !instance.visible || hostDictId < 0 || !item)
         {
            return null;
         }
         slot = instance.cardSlot;
         if(Boolean(slot) && Boolean(slot.data) && uint(slot.data.itemId) == uint(item.itemId))
         {
            return instance.inTheWay(slot.index,0);
         }
         return Boolean(instance._chosenSlot) ? instance.inTheWay(instance._chosenSlot.index,int(item.dictId)) : instance.blockedWhy(item);
      }

      // A part a fitted thing needs, or any while the kits are locked, stays in its slot
      // (UpgradeSlot.kept: no drop button, no drag out); its card says why (cardBlock).
      public function keepNeededParts() : void
      {
         var slot:UpgradeSlot = null;
         for each(slot in this.partSlots)
         {
            slot.kept = Boolean(slot.data) && this.inTheWay(slot.index,0) != null;
         }
      }

      // Resolve the part dictionary IDs from the confirmed item. The same
      // owned attachment may be shared by multiple weapons, like a grip.
      private static function fitted(item:Object) : Array
      {
         var upgrades:Array = kitUpgrades(item.upgrades as Array,uint(item.secondSightItem));
         if(!item.parts) return upgrades;
         var part:Object = null;
         for(var slot:int = PART_FIRST; slot <= PART_LAST; slot++)
         {
            var held:int = item.parts.inSlot(slot);
            part = held != 0 ? inventoryItemOf(held) : null;
            if(part)
            {
               upgrades.push({id:uint(part.itemId),param:slot});
            }
         }
         return upgrades;
      }

      protected var _slotAgreements:Object = {
         3:[ItemCategory.CAMOUFLAGES],
         0:[ItemCategory.DECALS],
         1:[ItemCategory.DECALS],
         2:[ItemCategory.DECALS]
      };
      
      protected var _upgrades:Array;
      
      protected var _data:ItemData;
      
      protected var _slots:Array = new Array();
      
      protected var _inventory:InventoryList;
      
      protected var _iconContainerBig:IconContainer;
      
      protected var _selectedItem:DragSlot;
      
      protected var _hasChanges:Boolean = false;
      
      protected var editData:Object = null;

      // A weapon's window has two pages, its attachments (the scope) and its appearance (the decals and
      // the camouflage), turned by the arrows either side of the title.
      // A slot's item hovered (cardItem, cardSlot): the lobby shows its card beside the slot; left: hidden.
      public static const SHOW_CARD:String = "upgradeShowCard";

      public static const HIDE_CARD:String = "upgradeHideCard";

      public var cardItem:Object = null;

      public var cardSlot:UpgradeSlot = null;

      public static const PAGE_ATTACHMENTS:int = 0;

      public static const PAGE_APPEARANCE:int = 1;

      // The title bar (the movie's): 180 wide from x 5. The arrows (PageArrow, 21 wide) 2 in from its
      // ends, from y 6.5 (the bar is 5 to 32 above its line); the title 124 wide between them (33 to 157).
      protected static const TITLE_WIDTH:Number = 176;

      protected static const TITLE_WIDTH_BETWEEN_ARROWS:Number = 124;

      protected static const PAGE_PREV_X:Number = 7;

      protected static const PAGE_NEXT_X:Number = 162;

      protected static const PAGE_ARROW_Y:Number = 6.5;

      // the line above armour's camouflage (the bar's lines are at 35 and 525.95), a thin shape
      protected static const SEPARATOR_Y:Number = 352;

      protected static const SEPARATOR_MAX_HEIGHT:Number = 5;
      
      // A weapon's decals: two, as armour's (the server's WEAPON_DECAL_SLOTS). A weapon's upgrades
      // come packed into at most three records, the weapon kit (docs/notes/weapon-kit.md, exe patch
      // 68): kitUpgrades gives the window their slots.
      protected static const WEAPON_DECALS:int = 2;
      
      // A helmet's decal slots (the server's HELMET_DECAL_SLOTS).
      protected static const HELMET_DECALS:int = 1;

      // each slot's place as the movie has it (armour's window): [x, y, scaleX, scaleY] by slot
      protected var _slotPlaces:Dictionary;

      protected var _page:int = PAGE_ATTACHMENTS;

      // the weapon's attachment slots, in their order on the page (scope, muzzle device, grip)
      protected var _attachmentSlots:Array = [];

      protected var _hasAppearance:Boolean = false;

      // the page setData was asked to open on, or -1
      protected var _openOn:int = -1;

      protected var _pagePrev:PageArrow;

      protected var _pageNext:PageArrow;

      protected var _separator:DisplayObject;
      private var _frameArt:DisplayObject;
      private var _frameHeight:Number;
      // The movie draws the footer strip and its top rule separately
      // from both the window background and the Confirm button.
      private var _footerYs:Dictionary = new Dictionary();
      private var _footer:DisplayObject;
      private var _footerHeight:Number;
      private var _footerButtonWidth:Number;
      // The desk's footer has one more button, and both are wide enough for Take in every language.
      private static const DESK_BUTTON_ROW:Number = 38;
      private static const DESK_BUTTON_WIDTH:Number = 160;
      private static const ROWS:int = 4;
      private var _rowHeight:Number;
      private var _scroll:ScrollBar;
      // TileListSmoothR moves the inventory by 20 scrollbar units per row.
      private static const ROW_STEPS:int = 20;
      private static const NEXT_SLOT:Number = 11;
      private var _rowLayer:Sprite = new Sprite();
      private var _rowMask:Sprite = new Sprite();
      private var _scrollTween:Tween;
      private var _attachmentsExtra:Number = 0;

      // set while onItemDropped empties the slot an item is moved from: no drop is sent for it
      private var _moving:Boolean = false;

      // the attachment slot last clicked (its kind listed: onItemMouseClicked), null none: what the
      // inventory shows dim (greyed) and where a double click puts an optic first (slotFor)
      protected var _chosenSlot:UpgradeSlot = null;

      // The slots showing an attachment bought from the list (buyInto) whose attach waits for its buy's
      // answer: the item's guessed id by slot. The account's updates before that answer leave such a
      // slot as it is; the attach going out hands it to them, the buy refused empties it (boughtTold).
      protected var _buying:Dictionary = new Dictionary();

      // the side the second sight's slot shows its optic on (SightPlace): the kit's (kit_side), a
      // toggle's press at once, the left for an optic put in the empty slot (the server's default)
      protected var _side:int = SightPlace.LEFT;

      // The shooting range's sandbox shown (openSandbox), null for the workshop of an owned item. Its
      // strip below the model (SandboxPanel), and the line a weapon with nothing that fits shows.
      protected var _sandbox:RangeSandbox = null;

      public var sandboxPanel:SandboxPanel;

      // The desk's Take above the footer's Back, in the same look: what the strip's button does,
      // without leaving the column (sizePane places both).
      public var deskTake:Button;

      // The owned workshop's "Go to shooting range" and its round (showRangeStrip); never in the
      // sandbox.
      public var rangeStrip:RangeStrip;

      // Its round, as the sandbox holds one: chosen for the item `_rangeItem` while the window shows
      // it, from the rounds the weapon takes (`_rangeRounds`, ascending), first the chosen kit's
      // round for it (kitRound). Changes nothing of the account.
      protected var _rangeItem:uint = 0;

      protected var _rangeRounds:Array = [];

      protected var _rangeRound:int = 0;

      protected var _nothingFits:TextField;

      // Keep every slot's label above the Confirm button at 527.
      protected static const ATTACHMENTS_BOTTOM:Number = 521;

      // the least room between one attachment slot's label and the next one's square when the page is
      // full (four slots)
      protected static const ATTACHMENTS_MIN_GAP:Number = 6;

      // A filled attachment slot's square (its border at setTransitionSize's filled size, 105, and its
      // lines) from the slot's origin at scale 1, and its label's bottom (the label is under the
      // square): an empty one's border is smaller and tweens to it, so the places are laid out by the
      // filled one.
      protected static const SQUARE_LEFT:Number = -16.5;

      protected static const SQUARE_TOP:Number = 4;

      protected static const SQUARE_SIZE:Number = 107;

      protected static const LABEL_BOTTOM:Number = 136;

      public function UpgradeWindow()
      {
         super();
      }
      
      public static function addCompatibility(weaponDictId:int, scopeDictId:int) : Boolean
      {
         var attachments:Array = null;
         var weapons:Array = null;
         var camouflage:int = isCamouflage(scopeDictId) ? scopeDictId : (isCamouflage(weaponDictId) ? weaponDictId : -1);
         if(camouflage >= 0)
         {
            weapons = ownCamouflages[camouflage] as Array;
            if(!weapons)
            {
               weapons = new Array();
               ownCamouflages[camouflage] = weapons;
            }
            var host:int = camouflage == scopeDictId ? weaponDictId : scopeDictId;
            weapons.push(host);
            skinHosts[host] = true;
            return true;
         }
         if(attachmentSlot(scopeDictId) >= 0)
         {
            attachments = attachmentPairs[weaponDictId] as Array;
            if(!attachments)
            {
               attachments = new Array();
               attachmentPairs[weaponDictId] = attachments;
            }
            if(attachments.indexOf(scopeDictId) == -1)
            {
               attachments.push(scopeDictId);
            }
            return true;
         }
         if(scopeDictId == ItemDictId.SCOPE_LEUPOLD || scopeDictId == ItemDictId.SCOPE_PSO_1 || scopeDictId == ItemDictId.SCOPE_GIPERON || scopeDictId == ItemDictId.SCOPE_EOTECH_552 || scopeDictId == ItemDictId.SCOPE_WALTHER_COMP2)
         {
            stockScopes[weaponDictId] = scopeDictId;
            return true;
         }
         return false;
      }
      
      // A camouflage item, by the items' dictionary (set before the pairs: lobby_menu's init).
      protected static function isCamouflage(dictId:int) : Boolean
      {
         var items:ItemDescriptor = ItemDescriptor.getItemDescriptor("InventoryItems");
         return Boolean(items) && items.categoryOf(dictId) == ItemCategory.CAMOUFLAGES;
      }

      // A camouflage that is some weapons' or an armour piece's own (ownCamouflages).
      public static function isOwnCamouflage(dictId:int) : Boolean
      {
         return dictId in ownCamouflages;
      }

      private static function hasCamouflageSlot(item:Object) : Boolean
      {
         return int(item.camoAvailable) > 0 || int(item.dictId) in skinHosts;
      }

      public static function camouflageGoesOn(item:Object, camouflageDictId:int) : Boolean
      {
         var hosts:Array = ownCamouflages[camouflageDictId] as Array;
         return hosts ? hosts.indexOf(int(item.dictId)) != -1 : int(item.camoAvailable) > 0;
      }

      public static function isWeaponCategory(category:int) : Boolean
      {
         return category == ItemCategory.ASSAULT_RIFLES || category == ItemCategory.SNIPER_RIFLES || category == ItemCategory.SHOTGUNS || category == ItemCategory.SUBMACHINE_GUNS || category == ItemCategory.MACHINE_GUNS || category == ItemCategory.PISTOLS;
      }
      
      // The weapon's slot an attachment goes in: a shop scope the scope's (CosmeticSlot.CAMOUFLAGE), a
      // muzzle device MUZZLE, a grip GRIP (ModuleKinds, made of the modules' dict ids); -1 for what is
      // none of them.
      public static function attachmentSlot(dictId:int) : int
      {
         var row:Object = null;
         var partSlot:int = WeaponParts.slotOf(dictId);
         if(partSlot >= PART_FIRST) return partSlot;
         if(dictId >= ItemDictId.SHOP_SCOPE_FIRST && dictId <= ItemDictId.SHOP_SCOPE_LAST)
         {
            return CosmeticSlot.CAMOUFLAGE;
         }
         if(!_moduleSlots)
         {
            _moduleSlots = new Dictionary();
            for each(row in ModuleKinds.muzzle)
            {
               _moduleSlots[row.dict] = CosmeticSlot.MUZZLE;
            }
            for each(row in ModuleKinds.grip)
            {
               _moduleSlots[row.dict] = CosmeticSlot.GRIP;
            }
         }
         return dictId in _moduleSlots ? int(_moduleSlots[dictId]) : -1;
      }

      // The filter an item is listed under: a muzzle device's and a grip's own (their category is the
      // scopes'), any other item's its category.
      public static function filterCategory(item:Object) : int
      {
         var slot:int = int(item.category) == ItemCategory.SCOPES ? attachmentSlot(int(item.dictId)) : -1;
         if(slot >= PART_FIRST)
         {
            return ItemCategory.OTHER_ATTACHMENTS;
         }
         return slot == CosmeticSlot.MUZZLE ? ItemCategory.MUZZLE_DEVICES : (slot == CosmeticSlot.GRIP ? ItemCategory.GRIPS : int(item.category));
      }

      public static function hasAttachments(weaponDictId:int) : Boolean
      {
         return Boolean(attachmentPairs[weaponDictId]) || takesSecondSight(weaponDictId);
      }

      // The optics a weapon takes as its second sight (SecondSights), by optic dict id: each one's
      // sides mask (SightPlace.bit). Null for a weapon with none.
      protected static function secondSightsOf(weaponDictId:int) : Object
      {
         var row:Object = null;
         if(!_secondSights)
         {
            _secondSights = new Dictionary();
            for each(row in SecondSights.fits)
            {
               if(!_secondSights[row.weapon])
               {
                  _secondSights[row.weapon] = {};
               }
               _secondSights[row.weapon][row.optic] = int(row.sides);
            }
         }
         return _secondSights[weaponDictId];
      }

      // The sides of the weapon's offset rail an optic goes on as its second sight (SightPlace.bit of
      // each), 0 when it is none of the weapon's second sights.
      public static function secondSightSides(weaponDictId:int, opticDictId:int) : int
      {
         var optics:Object = secondSightsOf(weaponDictId);
         return Boolean(optics) && opticDictId in optics ? int(optics[opticDictId]) : 0;
      }

      public static function takesSecondSight(weaponDictId:int) : Boolean
      {
         return Boolean(secondSightsOf(weaponDictId));
      }

      // Whether an attachment goes in that slot of the weapon: the second sight's by SecondSights,
      // any other slot's by the items_compatibility pairs and the attachment's own slot.
      public static function slotTakes(weaponDictId:int, slot:int, attachmentDictId:int) : Boolean
      {
         if(slot == CosmeticSlot.SECOND_SIGHT)
         {
            return secondSightSides(weaponDictId,attachmentDictId) != 0;
         }
         return pairFits(weaponDictId,attachmentDictId) && attachmentSlot(attachmentDictId) == slot;
      }

      // Whether something of that slot (attachmentSlot, or the second sight) goes on the weapon.
      public static function takesSlot(weaponDictId:int, slot:int) : Boolean
      {
         var attachment:int = 0;
         if(slot == CosmeticSlot.SECOND_SIGHT)
         {
            return takesSecondSight(weaponDictId);
         }
         for each(attachment in attachmentPairs[weaponDictId] as Array)
         {
            if(attachmentSlot(attachment) == slot)
            {
               return true;
            }
         }
         return false;
      }

      public static function isUpgradeable(item:Object) : Boolean
      {
         var category:int = int(item.category);
         if(isWeaponCategory(category)) return hasAttachments(int(item.dictId)) || hasAppearance(item);
         return category >= ItemCategory.HELMETS && category <= ItemCategory.BOOTS && hasAppearance(item);
      }

      public static function hasAppearance(item:Object) : Boolean
      {
         return hasCamouflageSlot(item) || int(item.decalAvailable) > 0;
      }

      // Whether the inventory lists an item: while the window is open for a weapon, a scope, muzzle
      // device or grip only where it fits that weapon (the owner, 2026-11-22: "you don't even see
      // attachments you cannot put on the weapon"); while it is open for any item, a camouflage that
      // is some weapons' own only for those weapons (the owner, 2026-12-06: "only that camo + all
      // generic ones are shown"); anything else as always.
      public static function listsItem(item:Object) : Boolean
      {
         if(!instance || !instance.visible || !instance._data)
         {
            return true;
         }
         if(int(item.category) == ItemCategory.CAMOUFLAGES)
         {
            return camouflageGoesOn(instance._data,int(item.dictId));
         }
         return !(hostDictId >= 0 && int(item.category) == ItemCategory.SCOPES) || fits(hostDictId,int(item.dictId));
      }

      // Whether the inventory lists a shop entry beside the owned items: while the window is open for a
      // weapon, an attachment the shop sells that fits it (the owner, 2026-12-05: "it should show all
      // attachments, even the ones that are not bought but can be placed on the weapon"), as the
      // shop's own tile with its price; a double click or a drop buys it into a slot (buyInto).
      public static function offersToBuy(item:Object) : Boolean
      {
         return Boolean(instance) && instance.visible && hostDictId >= 0 && Boolean(item) && int(item.descriptor) == ItemPlace.SHOP && int(item.category) == ItemCategory.SCOPES && fits(hostDictId,int(item.dictId));
      }

      // Whether an attachment goes on the weapon in any of its slots: the items_compatibility pairs
      // (scopes, muzzle devices, grips) or as its second sight (SecondSights).
      public static function fits(weaponDictId:int, attachmentDictId:int) : Boolean
      {
         return pairFits(weaponDictId,attachmentDictId) || secondSightSides(weaponDictId,attachmentDictId) != 0;
      }

      protected static function pairFits(weaponDictId:int, attachmentDictId:int) : Boolean
      {
         var attachments:Array = attachmentPairs[weaponDictId] as Array;
         return Boolean(attachments) && attachments.indexOf(attachmentDictId) != -1;
      }

      public static function weaponsFor(attachmentDictId:int) : Array
      {
         var weaponKey:String = null;
         var row:Object = null;
         var weapons:Array = new Array();
         if(attachmentDictId in ownCamouflages)
         {
            weapons = (ownCamouflages[attachmentDictId] as Array).concat();
            weapons.sort(Array.NUMERIC);
            return weapons;
         }
         for(weaponKey in attachmentPairs)
         {
            if((attachmentPairs[weaponKey] as Array).indexOf(attachmentDictId) != -1)
            {
               weapons.push(int(weaponKey));
            }
         }
         for each(row in SecondSights.fits)
         {
            if(int(row.optic) == attachmentDictId && weapons.indexOf(int(row.weapon)) == -1)
            {
               weapons.push(int(row.weapon));
            }
         }
         weapons.sort(Array.NUMERIC);
         return weapons;
      }
      
      // An attachment the inventory shows dim while the window is open for a weapon: one that does not
      // go in the attachment slot last chosen (a click on it: onItemMouseClicked), or, none chosen, on
      // the weapon at all.
      // Either way also one a fitted thing stands in the way of (inTheWay), and its card says what
      // (cardBlock).
      public static function greyed(item:Object) : Boolean
      {
         if(!instance || !instance.visible || hostDictId < 0 || !item)
         {
            return false;
         }
         if(item.category == ItemCategory.CAMOUFLAGES)
         {
            return instance.blockedWhy(item) != null;
         }
         if(item.category != ItemCategory.SCOPES)
         {
            return false;
         }
         if(Boolean(instance._chosenSlot))
         {
            return !slotTakes(hostDictId,instance._chosenSlot.index,int(item.dictId)) || instance.inTheWay(instance._chosenSlot.index,int(item.dictId)) != null;
         }
         return !fits(hostDictId,int(item.dictId)) || instance.blockedWhy(item) != null;
      }

      // A double click on an owned item of the inventory while the window is open
      // (InventoryList.onItemDoubleClick): the item goes where a drop puts it (put), into the first
      // slot shown that takes it and is empty, else the first that takes it (a decal over the first
      // decal when both are full). False, and nothing done, when no slot shown takes it, the window
      // already holds it or a decal's place is being edited (the slots locked: lockControls).
      public static function attach(item:Object) : Boolean
      {
         var slot:UpgradeSlot = null;
         if(!instance || !instance.visible || !instance._data || !item || instance.decalControl.visible)
         {
            return false;
         }
         if(instance._sandbox != null)
         {
            return instance.sandboxPick(item);
         }
         slot = instance.slotFor(item);
         if(slot == null)
         {
            return false;
         }
         instance.put(slot,uint(item.itemId));
         return true;
      }

      // The weapon the window is open for (its item id), 0 when it is open for none.
      public static function openWeapon() : uint
      {
         return Boolean(instance) && instance.visible && hostDictId >= 0 && Boolean(instance._data) && !instance.decalControl.visible && instance._sandbox == null ? uint(instance._data.itemId) : 0;
      }

      // The window's slot a double click on an owned item would put it in (slotFor), -1 for none:
      // what the exe's lobby character makes ahead of that click (srp_near_modules,
      // docs/notes/lobby-dress.md, "The attachments window").
      public static function nearSlot(item:Object) : int
      {
         var slot:UpgradeSlot = openWeapon() != 0 && Boolean(item) ? instance.slotFor(item) : null;
         return Boolean(slot) ? int(slot.index) : -1;
      }

      // A double click on a shop entry of the list while the window is open (offersToBuy): bought into
      // the slot a double click on an owned one would take (slotFor), as buyInto. False, and nothing
      // done, when the entry is no such attachment or no slot shown takes it.
      public static function buyAttachment(item:Object) : Boolean
      {
         var slot:UpgradeSlot = null;
         if(!offersToBuy(item) || !instance._data || instance.decalControl.visible)
         {
            return false;
         }
         if(instance._sandbox != null)
         {
            return instance.sandboxPick(item);
         }
         slot = instance.slotFor(item);
         if(slot == null)
         {
            return false;
         }
         instance.buyInto(slot,item);
         return true;
      }

      // A weapon's upgrades by its logical slots (decals 0 and 1, camouflage 2, scope 3, muzzle 4,
      // grip 5, second sight 6): the records as they come (the decals), the weapon kit's record (exe
      // patch 68 gives its object kit_own, the kit's own slot, and kit_camo, kit_muzzle, kit_grip,
      // kit_second, the dict ids it names, 0 none, and kit_side, the second sight's side; it reads and
      // checks the record) as its own item in its own slot, and each dict id it names as the
      // inventory's item of that id, the lowest not already one of the weapon's (a second sight may be
      // the scope's own optic: two items of one dict id). The second sight's entry has its side too
      // ("side", SightPlace's). docs/notes/weapon-kit.md.
      public static function kitUpgrades(upgrades:Array, secondItem:uint = 0) : Array
      {
         var out:Array = [];
         var i:int = 0;
         var upgrade:Object = null;
         var named:Array = null;
         var k:int = 0;
         var item:Object = null;
         var used:Array = null;
         var entry:Object = null;
         if(!upgrades)
         {
            return out;
         }
         while(i < upgrades.length)
         {
            upgrade = upgrades[i];
            i++;
            if(!upgrade || upgrade.kit_own == undefined)
            {
               out.push(upgrade);
               continue;
            }
            used = [];
            if(uint(upgrade.id) != 0)
            {
               out.push(kitEntry(uint(upgrade.id),int(upgrade.kit_own),upgrade));
               used.push(uint(upgrade.id));
            }
            named = [[CosmeticSlot.DECAL_3,int(upgrade.kit_camo)],[CosmeticSlot.MUZZLE,int(upgrade.kit_muzzle)],[CosmeticSlot.GRIP,int(upgrade.kit_grip)],[CosmeticSlot.SECOND_SIGHT,int(upgrade.kit_second)]];
            k = 0;
            while(k < named.length)
            {
               // The packed kit names only the second sight's type. Prefer A9's actual
               // inventory item when several copies have different saved reticles.
               if(named[k][0] == CosmeticSlot.SECOND_SIGHT && named[k][1] && secondItem)
               {
                  item = inventoryItem(secondItem);
                  if(item && (item.dictId != named[k][1] || used.indexOf(secondItem) >= 0))
                  {
                     item = null;
                  }
               }
               else
               {
                  item = named[k][1] != 0 ? inventoryItemOf(named[k][1],used) : null;
               }
               if(Boolean(item))
               {
                  out.push(kitEntry(uint(item.itemId),named[k][0],upgrade));
                  used.push(uint(item.itemId));
               }
               k++;
            }
         }
         return out;
      }

      // One of kitUpgrades' entries: an item in a slot; the second sight's with its side.
      protected static function kitEntry(itemId:uint, slot:int, kit:Object) : Object
      {
         var entry:Object = {
            "id":itemId,
            "param":slot
         };
         if(slot == CosmeticSlot.SECOND_SIGHT)
         {
            entry.side = SightPlace.sideOf(uint(kit.kit_side));
         }
         return entry;
      }

      // The inventory's item of a dictionary id (a kit names its camouflage, muzzle device, grip and
      // second sight so), the lowest whose item id is not in `except`.
      public static function inventoryItemOf(dictId:int, except:Array = null) : Object
      {
         if(!instance || !instance._inventory)
         {
            return null;
         }
         return instance._inventory.getInventoryItemOf(dictId,except);
      }

      public static function inventoryItem(itemId:uint) : Object
      {
         if(!instance || !instance._inventory)
         {
            return null;
         }
         return instance._inventory.getInventoryItem(itemId);
      }
      
      // The chosen kit's weapons (slots 1 and 2) by dictionary id, for a sight's card (weapon_scopes.md).
      public static function kitWeapons() : Array
      {
         return Boolean(instance) && Boolean(instance._inventory) ? instance._inventory.kitWeaponDicts() : [];
      }

      public static function wearers(item:Object) : Array
      {
         var wearer:Object = null;
         if(!item || !item.slotTarget)
         {
            return null;
         }
         wearer = inventoryItem(uint(item.slotTarget));
         return Boolean(wearer) ? [wearer.name] : null;
      }
      
      // What a weapon holds in one of its slots (CosmeticSlot.CAMOUFLAGE the scope, MUZZLE, GRIP) as the
      // inventory's item; null for none. Its records are the weapon kit's (kitUpgrades): the kit's own
      // record is whichever kind the kit holds, so its record's slot alone says nothing.
      public static function attachedIn(item:Object, slot:int) : Object
      {
         var upgrade:Object = null;
         if(!item || !(item.upgrades as Array))
         {
            return null;
         }
         for each(upgrade in fitted(item))
         {
            if(Boolean(upgrade) && int(upgrade.param) == slot)
            {
               return inventoryItem(uint(upgrade.id));
            }
         }
         return null;
      }

      // The side a weapon's second sight is on (SightPlace), as attachedIn finds it; LEFT when it has none.
      public static function secondSightSide(item:Object) : int
      {
         var upgrade:Object = null;
         if(!item || !(item.upgrades as Array))
         {
            return SightPlace.LEFT;
         }
         for each(upgrade in fitted(item))
         {
            if(Boolean(upgrade) && int(upgrade.param) == CosmeticSlot.SECOND_SIGHT)
            {
               return int(upgrade.side);
            }
         }
         return SightPlace.LEFT;
      }

      // What a muzzle device or a grip changes on its weapon (AttachmentStats): its rows, each a share of
      // the weapon's own value (share), the card line (prop) and icon of the weapon roll of that key.
      private static var _stats:Dictionary;

      public static function attachmentStats(dictId:int) : Array
      {
         var row:Object = null;
         if(!_stats)
         {
            _stats = new Dictionary();
            _stats[PAIRED_MAG] = PairedReload.times;
            for each(row in AttachmentStats.stats)
            {
               if(!_stats[row.dict])
               {
                  _stats[row.dict] = [];
               }
               _stats[row.dict].push(row);
            }
         }
         if(_stats[dictId] is Array) return _stats[dictId] as Array;
         // A shared magazine can be cosmetic on one gun and change capacity
         // on another, so its card cannot be cached by attachment ID alone.
         return WeaponParts.magazineStats(dictId,instance && instance.visible ? hostDictId : -1);
      }

      // A weapon's own modifications and its fitted device's and grip's stats, each as a roll of the
      // same key: the cook sums them all on the weapon's value (base x max(0, 1 + sum)), as a match has it.
      public static function withFitted(item:Object) : Array
      {
         var all:Array = item.modifiers is Array ? (item.modifiers as Array).concat() : [];
         var module:Object = null;
         var row:Object = null;
         for each(var slot:int in [CosmeticSlot.MUZZLE,CosmeticSlot.GRIP])
         {
            module = attachedIn(item,slot);
            if(!module)
            {
               continue;
            }
            for each(row in attachmentStats(int(module.dictId)))
            {
               if(row.prop > 0)
               {
                  all.push({props:[{prop_id:row.prop,prop_value:row.share}]});
               }
            }
         }
         return all;
      }

      public static function attachedScope(item:Object) : Object
      {
         var scope:Object = attachedIn(item,CosmeticSlot.CAMOUFLAGE);
         return Boolean(scope) && scope.category == ItemCategory.SCOPES ? scope : null;
      }
      
      public static function fitText(field:TextField, newText:String, maxWidth:Number) : void
      {
         var format:TextFormat = field.defaultTextFormat;
         if(!(field in textSizes))
         {
            textSizes[field] = int(format.size);
         }
         var fontSize:int = int(textSizes[field]);
         format.size = fontSize;
         field.defaultTextFormat = format;
         field.text = newText;
         while((field.textWidth > maxWidth || field.numLines > 1) && fontSize > 9)
         {
            fontSize--;
            format.size = fontSize;
            field.defaultTextFormat = format;
            field.text = newText;
         }
      }
      
      public static function getPair(firstDictId:int, secondDictId:int) : Boolean
      {
         var isPair:Boolean;
         if(_itemsAgreements[firstDictId] as Array && (_itemsAgreements[firstDictId] as Array).indexOf(secondDictId) != -1)
         {
            return true;
         }
         if(_itemsAgreements[secondDictId] as Array && (_itemsAgreements[secondDictId] as Array).indexOf(firstDictId) != -1)
         {
            return true;
         }
         return false;
      }
      
      override public function set x(value:Number) : void
      {
         super.x = int(value * MainScene.scaleFactor) / MainScene.scaleFactor;
      }
      
      override public function set y(value:Number) : void
      {
         super.y = int(value * MainScene.scaleFactor) / MainScene.scaleFactor;
      }
      
      public function setInventory(inventory:InventoryList) : void
      {
         _inventory = inventory;
         // Instantiate the exact timeline symbol the inventory uses. Each
         // list has its own track, thumb, wheel handling and scroll range.
         if(!this._scroll)
         {
            var barClass:Class = Object(inventory.scrollBar).constructor as Class;
            this._scroll = new barClass();
            this._scroll.name = "attachmentScroll";
            this._scroll.visible = false;
            this._scroll.tabEnabled = false;
            this._scroll.trackMode = inventory.scrollBar.trackMode;
            this._scroll.minThumbSize = inventory.scrollBar.minThumbSize;
            this._scroll.addEventListener(Event.SCROLL,this.onAttachmentScroll);
            this.container.addChild(this._scroll);
            // Capture before the bar's own wheel handler can also advance it.
            this.container.addEventListener(MouseEvent.MOUSE_WHEEL,this.wheelAttachments,true);
            this._scroll.addEventListener(MouseEvent.MOUSE_DOWN,this.interruptScroll,true);
            this._scroll.addEventListener(Event.COMPLETE,this.snapScroll);
         }
         btnCancel = this.container.btnCancel;
         btnAccept = this.btnCancel;
         this.btnAccept.addEventListener(ButtonEvent.CLICK,this.acceptChanges);
         LocalizationData.addButton(this.btnAccept,"confirm");
      }
      
      public function onDrag(event:DragEvent) : void
      {
         trace("UW::onDrag",event);
         if(event == null || event.dragData == null)
         {
            return;
         }
         if(event.type == "dragStart")
         {
            this.selectAgeements(event.dragData.category,event.dragData.dictId);
         }
         else
         {
            this.deselectAgeements();
         }
      }
      
      public function exitDecalEdit() : void
      {
         trace("exitDecalEdit");
         this.lockControls(false);
      }
      
      public function setItemData(itemData:Object) : void
      {
      }
      
      public function getItemId() : uint
      {
         return this._data ? this._data.itemId : 0;
      }
      
      // page: the page a new window opens on (a weapon's right-click Attachments or Appearance); -1 the
      // window's own choice (the attachments when the weapon takes any)
      public function setData(itemData:ItemData, resetSlots:Boolean = true, page:int = -1) : void
      {
         this.finishScroll();
         this._rowLayer.mask = null;
         this._rowMask.graphics.clear();
         this._scroll.visible = false;
         if(resetSlots) this._scroll.position = 0;
         this._data = itemData;
         this._openOn = page;
         // a window opened (not the account's update): the range's round starts again
         if(resetSlots)
         {
            this._rangeItem = 0;
         }
         this._hasChanges = false;
         this.container.x = columnRight(this._inventory) - x - 184;
         this.container.y = columnTop(this._inventory) - y;
         this.decalControl.x = (MainScene.stageWidth - this.decalControl.width - this.container.x + 320) / 2;
         this.decalControl.y = 160;
         this.infoContainer.x = (MainScene.stageWidth - this.infoContainer.width - this.container.x + 320) / 2;
         this.infoContainer.y = MainScene.stageHeight - this.infoContainer.height - 100;
         this.previewHint.visible = false;
         this.infoContainer.visible = true;
         hostDictId = Boolean(itemData) && isWeaponCategory(int(itemData.category)) ? int(itemData.dictId) : -1;
         this.updateData(resetSlots);
         if(this._sandbox == null)
         {
            this.previewReticles();
         }
      }

      // Each fitted copy has its own mark. The lobby's display player can
      // preview a weapon outside the current kit, so send the window's IDs.
      private function previewReticles() : void
      {
         if(hostDictId < 0 || !_data) return;
         var main:ItemData = attachedScope(_data) as ItemData;
         var second:ItemData = attachedIn(_data,CosmeticSlot.SECOND_SIGHT) as ItemData;
         ExternalInterface.call("srp_bench_reticles",uint(hostDictId),
            uint(main && main.reticle ? main.itemId : 0),uint(second && second.reticle ? second.itemId : 0));
      }
      
      private function updateData(resetSlots:Boolean = true) : void
      {
         var upgradeCount:int = 0;
         var i:int = 0;
         var slotCount:int = 0;
         var j:uint = 0;
         var slot:UpgradeSlot = null;
         var slotData:Object = null;
         var upgrades:Array = null;
         if(Boolean(this._data))
         {
            trace("UW:upgrade_item_selected::",this._data.itemId,"up",this._data.upgrades ? this._data.upgrades.length : 0,resetSlots,"decalSlots::",this._data.decalAvailable,"camoSlots::",this._data.camoAvailable);
            this.decalSlot.visible = this.armourDecals() > 0;
            this.decalSlot1.visible = this.armourDecals() > 1;
            this.decalSlot2.visible = this.armourDecals() > 2;
            this.camoSlot.visible = hasCamouflageSlot(this._data);
            this.hidePartSlots();
            this.muzzleSlot.visible = this.gripSlot.visible = this.secondSightSlot.visible = false;
            this.showPlacement();
            if(resetSlots)
            {
               this._chosenSlot = null;
               this._buying = new Dictionary();
            }
            if(hostDictId >= 0)
            {
               // a weapon: its scope in camoSlot (CosmeticSlot.CAMOUFLAGE), its second sight, muzzle
               // device and grip in secondSightSlot, muzzleSlot and gripSlot (SECOND_SIGHT, MUZZLE,
               // GRIP), its camouflage in decalSlot2 (DECAL_3), its one decal in decalSlot (DECAL_1). Every slot it has is shown while the slots are filled
               // below; then showPage leaves the page's own.
               this.decalSlot.visible = this.weaponDecals() > 0;
               this.decalSlot1.visible = this.weaponDecals() > 1;
               this.decalSlot2.visible = hasCamouflageSlot(this._data);
               this._attachmentSlots = [];
               for each(slot in this.weaponAttachmentSlots())
               {
                  slot.visible = takesSlot(hostDictId,slot.index);
                  if(slot.visible)
                  {
                     this._attachmentSlots.push(slot);
                  }
               }
               // the sandbox has no Appearance page (docs/notes/shooting-range.md: an owned weapon keeps its own)
               this._hasAppearance = this._sandbox == null && (this.decalSlot.visible || this.decalSlot2.visible);
               // a new window opens on the attachments when the weapon takes any; the account's
               // update keeps the page
               if(resetSlots || !(this._page == PAGE_ATTACHMENTS ? this._attachmentSlots.length > 0 : this._hasAppearance))
               {
                  // the sandbox's one page, even with nothing that fits
                  this._page = this._sandbox != null || this._attachmentSlots.length > 0 && !(this._openOn == PAGE_APPEARANCE && this._hasAppearance) ? PAGE_ATTACHMENTS : PAGE_APPEARANCE;
               }
               this.placeWeaponSlots();
               if(!resetSlots)
               {
                  this.keepHeldAttachments();
               }
               this.camoSlot.label = Boolean(stockScopes[hostDictId]) ? LocalizationData.getName("default_scope") : LocalizationData.getName("st_srp_scope_slot");
               this.muzzleSlot.label = LocalizationData.getName("st_srp_muzzle_slot");
               this.gripSlot.label = LocalizationData.getName("st_srp_grip_slot");
               this.secondSightSlot.label = LocalizationData.getName("st_srp_second_sight");
               this.labelPartSlots();
               this.decalSlot2.label = LocalizationData.getName("camo_slot");
               this.decalSlot2.contentCanvas.scaleX = this.decalSlot2.contentCanvas.scaleY = 1;
            }
            else
            {
               this.restoreSlots();
               var singleDecal:Boolean = int(this._data.category) == ItemCategory.HELMETS &&
                  this.decalSlot.visible && !this.camoSlot.visible;
               if(singleDecal)
               {
                  this.placeSlot(this.decalSlot,this._slotPlaces[this.decalSlot1]);
               }
               this.sizePane(singleDecal ? this.decalSlot.y + LABEL_BOTTOM + ATTACHMENTS_MIN_GAP - ATTACHMENTS_BOTTOM : 0);
               if(Boolean(this._separator))
               {
                  this._separator.visible = !singleDecal;
               }
               this.configDecalSlot(this.decalSlot2);
               this.showTitle(LocalizationData.getName("btn_upgrade_label"),false);
               this.onLocal(null);
               this.infoContainer.y = MainScene.stageHeight - this.infoContainer.height - 100;
            }
            if(resetSlots || hostDictId < 0 && this._data.upgrades.length == 0)
            {
               this.cleanSlots();
            }
            if(this._sandbox != null)
            {
               this.showSandbox();
            }
            else if(Boolean(this._data.upgrades) && resetSlots)
            {
               upgrades = hostDictId >= 0 ? fitted(this._data) : this._data.upgrades;
               upgradeCount = int(upgrades.length);
               i = 0;
               while(i < upgradeCount)
               {
                  slotCount = int(this._slots.length);
                  j = 0;
                  while(j < slotCount)
                  {
                     slot = this._slots[j];
                     trace("UW::slotId::",slot.visible,slot.index,upgrades[i].id,upgrades[i].param);
                     if(slot.visible && slot.index == upgrades[i].param || slot.index == CosmeticSlot.CAMOUFLAGE && upgrades[i].param == undefined)
                     {
                        if(!slot.data || slot.data.itemId != upgrades[i].id)
                        {
                           slotData = this.create_item(upgrades[i].id);
                           slot.data = slotData;
                           if(resetSlots)
                           {
                              slot.startData = slotData;
                           }
                        }
                        if(slot == this.secondSightSlot)
                        {
                           this._side = int(upgrades[i].side);
                        }
                        break;
                     }
                     j = ++j;
                  }
                  i++;
               }
            }
            if(hostDictId >= 0)
            {
               this.showPage(this._page,resetSlots);
               this.keepNeededParts();
            }
            else if(resetSlots && Boolean(this._inventory))
            {
               // armour's: its decals and camouflages, listed once the window shows this item, so
               // what does not go on it is left out (listsItem). The lobby chose them before the
               // window had the item, and armour's list kept every weapon's own camouflage (the
               // owner, 2026-12-07: "why do I see those at all, if they are not equippable on armour")
               this._inventory.selectCategory([ItemCategory.CAMOUFLAGES,ItemCategory.DECALS],false,true);
            }
         }
         else
         {
            this.sizePane(0);
            this.decalSlot2.visible = this.decalSlot1.visible = this.decalSlot.visible = this.camoSlot.visible = false;
            this.hidePartSlots();
            this.muzzleSlot.visible = this.gripSlot.visible = this.secondSightSlot.visible = false;
            this.decalSlot2.data = this.decalSlot1.data = this.decalSlot.data = this.camoSlot.data = null;
            this.muzzleSlot.data = this.gripSlot.data = this.secondSightSlot.data = null;
            this.showPlacement();
         }
      }

      // The inventory's update while the window is open (LobbyMenu.setup_inventory_data and
      // update_inventory_item: the account's push after an attach, taken or refused): a weapon's window
      // shows what the weapon holds now. Nothing else of the window changes (a decal's edit stays).
      public function itemUpdated(item:ItemData) : void
      {
         if(!visible || hostDictId < 0 || !this._data || !item || item.itemId != this._data.itemId || this._sandbox != null)
         {
            return;
         }
         if(hostDictId != item.dictId)
         {
            this.setData(item,false);
            return;
         }
         this._data = item;
         this.keepHeldAttachments();
         this.previewReticles();
      }

      // The account's update of the weapon the window shows: each attachment slot shows what the weapon
      // holds there. What a slot showed at once on a drop (put) and the server refused (a muzzle device
      // and a grip that do not go together) leaves it again; the refusal says why.
      protected function keepHeldAttachments() : void
      {
         var slot:UpgradeSlot = null;
         var upgrade:Object = null;
         var held:uint = 0;
         if(this._sandbox != null)
         {
            return;
         }
         var upgrades:Array = fitted(this._data);
         for each(slot in this.weaponAttachmentSlots())
         {
            if(slot in this._buying)
            {
               continue;
            }
            held = 0;
            for each(upgrade in upgrades)
            {
               // a scope's record may come without its slot (updateData's fill)
               if(Boolean(upgrade) && (upgrade.param == undefined ? CosmeticSlot.CAMOUFLAGE : int(upgrade.param)) == slot.index)
               {
                  held = uint(upgrade.id);
                  if(slot == this.secondSightSlot)
                  {
                     this._side = int(upgrade.side);
                  }
               }
            }
            if(held == 0)
            {
               slot.data = null;
            }
            else if(!slot.data || uint(slot.data.itemId) != held)
            {
               slot.data = this.create_item(held);
            }
            else
            {
               slot.refreshReticle();
            }
         }
         this.showPlacement();
      }

      // A weapon's attachment slots in their order on the page: the scope, the second sight under it
      // (both optics), the muzzle device, the grip.
      protected function weaponAttachmentSlots() : Array
      {
         return [this.camoSlot,this.secondSightSlot,this.muzzleSlot,this.gripSlot].concat(this.partSlots);
      }

      private function hidePartSlots() : void
      {
         var slot:UpgradeSlot = null;
         for each(slot in this.partSlots)
         {
            slot.visible = false;
         }
      }

      // Each part slot's label, its weapon's set's.
      private function labelPartSlots() : void
      {
         var slot:UpgradeSlot = null;
         var label:String = null;
         for each(slot in this.partSlots)
         {
            label = WeaponParts.label(hostDictId,slot.index);
            slot.label = label ? LocalizationData.getName(label) : "";
         }
      }

      // Preserve the movie's full-size circles and text. Only the background
      // and footer move to match the rows on the current page.
      private function sizePane(extra:Number) : void
      {
         if(!this._frameArt)
         {
            return;
         }
         var desk:Boolean = DeskMode.on;
         var row:Number = desk ? DESK_BUTTON_ROW : 0;
         this._frameArt.height = this._frameHeight + extra + row;
         for(var part:Object in this._footerYs)
         {
            part.y = this._footerYs[part] + extra;
         }
         this._footer.height = this._footerHeight + row;
         this.deskTake.visible = desk;
         this.deskTake.y = this.btnCancel.y;
         this.btnCancel.y += row;
         var middle:Number = this.btnCancel.x + this.btnCancel.width / 2;
         this.btnCancel.width = desk ? DESK_BUTTON_WIDTH : this._footerButtonWidth;
         this.btnCancel.x = middle - this.btnCancel.width / 2;
         var top:Number = columnTop(this._inventory);
         if(desk)
         {
            // The labels and footer extend beyond the frame art on short screens.
            var pane:Rectangle = this.container.getBounds(this.container);
            this.container.scaleX = this.container.scaleY = Math.min(1,(MainScene.stageHeight - 36) / pane.height);
            top = Math.min(top,MainScene.stageHeight - pane.height * this.container.scaleY - 18) - pane.top * this.container.scaleY;
         }
         else if(extra > 0 && MainScene.stageHeight > 0)
         {
            top = Math.max(4,Math.min(top,MainScene.stageHeight - this._frameArt.height - 4));
         }
         this.container.y = top - y;
      }

      private function wheelAttachments(event:MouseEvent) : void
      {
         if(!this._scroll.visible || event.delta == 0) return;
         event.stopPropagation();
         // Fast successive ticks accumulate from the requested row, even
         // while the first tick is still moving the list.
         var from:Number = this._scrollTween ? Number(this._scrollTween.data) : this._scroll.position;
         this.scrollToRow(Math.round(from / ROW_STEPS) + (event.delta < 0 ? 1 : -1));
      }

      private function interruptScroll(event:MouseEvent = null) : void
      {
         if(!this._scrollTween) return;
         this._scrollTween.paused = true;
         this._scrollTween = null;
      }

      private function finishScroll() : void
      {
         if(!this._scrollTween) return;
         var target:Number = Number(this._scrollTween.data);
         this.interruptScroll();
         this._scroll.position = target;
      }

      private function snapScroll(event:Event) : void
      {
         if(this._scroll.visible) this.scrollToRow(Math.round(this._scroll.position / ROW_STEPS));
      }

      private function scrollToRow(row:int) : void
      {
         var target:int = Math.max(0,Math.min(row,this._attachmentSlots.length - ROWS)) * ROW_STEPS;
         if(this._scrollTween && this._scrollTween.data == target) return;
         this.interruptScroll();
         if(target == this._scroll.position) return;
         // CLIK clears Tween.props on its first tick. Keep the destination
         // on the tween for another tick of the wheel or an inventory rebind.
         this._scrollTween = new Tween(500,this._scroll,{position:target},{
            data:target,ease:Strong.easeOut,onComplete:this.scrollDone
         });
      }

      private function scrollDone(tween:Tween) : void
      {
         this._scrollTween = null;
      }

      private function onAttachmentScroll(event:Event) : void
      {
         if(this._scroll.visible) this.showAttachmentRows();
      }

      // Offscreen slots keep their data and still participate in fitting,
      // purchases and reticle edits. The scrollbar owns the first row.
      private function showAttachmentRows() : void
      {
         if(this.cardSlot) this.onItemOut(null);
         var top:Array = this._slotPlaces[this.decalSlot1];
         for(var i:int = 0; i < this._attachmentSlots.length; i++)
         {
            var slot:UpgradeSlot = this._attachmentSlots[i];
            var row:Number = i - this._scroll.position / ROW_STEPS;
            slot.visible = row > -1 && row < ROWS + (this._scroll.visible ? (ATTACHMENTS_MIN_GAP + NEXT_SLOT) / this._rowHeight : 0);
            if(slot.visible)
            {
               this.placeSlot(slot,[top[0],top[1] + row * this._rowHeight,top[2],top[3]]);
            }
         }
      }

      private function revealAttachment(slot:UpgradeSlot) : void
      {
         if(!this._scroll.visible) return;
         var i:int = this._attachmentSlots.indexOf(slot);
         if(i < 0) return;
         this.finishScroll();
         var first:Number = this._scroll.position / ROW_STEPS;
         if(i < first) this._scroll.position = i * ROW_STEPS;
         else if(i + 1 > first + ROWS) this._scroll.position = (i - ROWS + 1) * ROW_STEPS;
      }

      // Attachment geometry depends only on the slots available on this page. Fitting or selecting
      // either sight must leave every drop target in place.
      protected function placeWeaponSlots() : void
      {
         this.placeSlot(this.decalSlot,this._slotPlaces[this.decalSlot1]);
         this.placeSlot(this.decalSlot1,this._slotPlaces[this.decalSlot]);
         this.placeSlot(this.decalSlot2,this._slotPlaces[this.camoSlot]);
         var top:Array = this._slotPlaces[this.decalSlot1];
         var foot:Number = LABEL_BOTTOM - SQUARE_TOP;
         var gap:Number = this._attachmentSlots.length > 3 ? ATTACHMENTS_MIN_GAP : this._slotPlaces[this.decalSlot][1] - top[1] - foot;
         this._rowHeight = foot + gap;
         var rows:int = Math.min(ROWS,this._attachmentSlots.length);
         var last:int = this._attachmentSlots.length - rows;
         var clipHeight:Number = rows * this._rowHeight + (last > 0 ? NEXT_SLOT : -gap);
         this._attachmentsExtra = Math.max(0,top[1] + SQUARE_TOP + clipHeight - ATTACHMENTS_BOTTOM);
         this._scroll.setScrollProperties(ROWS * ROW_STEPS,0,last * ROW_STEPS,ROW_STEPS);
         this._scroll.position = Math.min(this._scroll.position,last * ROW_STEPS);
         if(last > 0)
         {
            this._scroll.x = 183 - this._inventory.scrollBar.width;
            this._scroll.y = top[1] + SQUARE_TOP;
            this._scroll.setSize(this._inventory.scrollBar.width,clipHeight);
            this._rowMask.graphics.beginFill(0);
            this._rowMask.graphics.drawRect(0,this._scroll.y,this._scroll.x,clipHeight);
            this._rowMask.graphics.endFill();
            this._rowLayer.mask = this._rowMask;
         }
      }

      // A side button's press: the second sight on that side, shown at once and sent to the game
      // (srp_set_upgrade_value: the exe's 46 05 with the place's value, which the server checks against
      // the sides the gun takes it on); the account's update shows what the server holds
      // (keepHeldAttachments).
      private function onSideButton(event:ButtonEvent) : void
      {
         var button:SightButton = event.currentTarget as SightButton;
         var side:int = this.placement.sideButtons.indexOf(button);
         if(!this.placement.visible || !button || !button.enabled || side < 0 || side == this._side || !this._data || !this.secondSightSlot.data || this.decalControl.visible)
         {
            return;
         }
         this._side = side;
         this.showPlacement();
         if(this._sandbox != null)
         {
            this._sandbox.side = side;
            return;
         }
         trace("srp_set_upgrade_value",this._data.itemId,uint(this.secondSightSlot.data.itemId),SightPlace.value(this._side));
         LocalPlayerProfile.itemCall("srp_set_upgrade_value",this._data.itemId,uint(this.secondSightSlot.data.itemId),SightPlace.value(this._side));
      }

      private function fittedAttachment(slot:UpgradeSlot) : ItemData
      {
         if(!this._data || hostDictId < 0 || this._page != PAGE_ATTACHMENTS || this._attachmentSlots.indexOf(slot) < 0 || !slot.data)
         {
            return null;
         }
         if(this._sandbox != null)
         {
            return this._sandbox.heldIn(slot.index) as ItemData;
         }
         return inventoryItem(uint(slot.data.itemId)) as ItemData;
      }

      // The reticle page replaces the slot column, keeping the open item's kit intact.
      // Its shortcuts follow the actual fitted copies even when their models match.
      public function get reticleSlots() : Array
      {
         return visible && this._sandbox == null ? [fittedAttachment(camoSlot),fittedAttachment(secondSightSlot)] : [];
      }

      public static function columnRight(inventory:InventoryList) : Number
      {
         return DeskMode.on ? DeskMode.listX - 28 : inventory.x - 6;
      }

      public static function columnTop(inventory:InventoryList) : Number
      {
         return (DeskMode.on ? DeskMode.listY : inventory.y) + 40;
      }

      private function showPlacement() : void
      {
         var second:ItemData = this.fittedAttachment(this.secondSightSlot);
         var panel:SecondSightPanel = this.placement;
         panel.visible = second != null;
         if(this._data && hostDictId >= 0)
         {
            this.infoContainer.visible = false;
            if(panel.visible || this.decalControl.visible || this._sandbox != null) this.previewHint.visible = false;
            else this.previewHint.place(-x,this.container.x,MainScene.stageHeight - y);
         }
         if(second)
         {
            panel.show(this._side,secondSightSides(hostDictId,int(second.dictId)));
            var room:Number = this.container.x + x;
            panel.scaleX = panel.scaleY = Math.min(1,Math.max(1,room - 48) / SecondSightPanel.WIDTH);
            panel.x = Math.round((room - SecondSightPanel.WIDTH * panel.scaleX) / 2 - x);
            panel.y = Math.round(MainScene.stageHeight - y - 96 - SecondSightPanel.HEIGHT * panel.scaleY);
         }
         this.keepNeededParts();
         this.showSandboxPanel();
         this.showRangeStrip();
      }

      protected function placeSlot(slot:UpgradeSlot, place:Array) : void
      {
         slot.x = place[0];
         slot.y = place[1];
         slot.scaleX = place[2];
         slot.scaleY = place[3];
      }

      // Armour's window: every slot where the movie has it.
      protected function restoreSlots() : void
      {
         var i:uint = 0;
         var slot:UpgradeSlot = null;
         while(i < this._slots.length)
         {
            slot = this._slots[i];
            this.placeSlot(slot,this._slotPlaces[slot]);
            i++;
         }
      }

      // A weapon's page: its slots, the title between the arrows (none when the weapon has only one
      // page), the hint, and, when `selectFilter`, the inventory's filter on what goes in them, as the
      // window's opening chooses it (its scopes, or its camouflages and decals; armour's: updateData).
      protected function showPage(page:int, selectFilter:Boolean) : void
      {
         var attachments:Boolean = page == PAGE_ATTACHMENTS;
         var slot:UpgradeSlot = null;
         var hasAttachments:Boolean = this._attachmentSlots.length > 0;
         this.finishScroll();
         this._page = page;
         this.sizePane(attachments ? this._attachmentsExtra : 0);
         if(selectFilter)
         {
            this._chosenSlot = null;
         }
         for each(slot in this.weaponAttachmentSlots())
         {
            slot.visible = false;
         }
         this._scroll.visible = attachments && this._attachmentSlots.length > ROWS;
         if(attachments) this.showAttachmentRows();
         this.showPlacement();
         this.decalSlot.visible = !attachments && this.weaponDecals() > 0;
         this.decalSlot1.visible = !attachments && this.weaponDecals() > 1;
         this.decalSlot2.visible = !attachments && hasCamouflageSlot(this._data);
         if(Boolean(this._separator))
         {
            this._separator.visible = !attachments;
         }
         this.showTitle(LocalizationData.getName(attachments ? "scope_window_title" : "btn_upgrade_label"),hasAttachments && this._hasAppearance);
         this.showNothingFits();
         if(selectFilter && Boolean(this._inventory) && !DeskMode.on)
         {
            this._inventory.selectCategory(attachments ? [ItemCategory.SCOPES,ItemCategory.MUZZLE_DEVICES,ItemCategory.GRIPS,ItemCategory.OTHER_ATTACHMENTS] : [ItemCategory.CAMOUFLAGES,ItemCategory.DECALS],false,true);
         }
      }

      // The decal slots an armour piece's window shows: the item's, a helmet's at most HELMET_DECALS.
      protected function armourDecals() : int
      {
         var slots:int = int(this._data.decalAvailable);
         return int(this._data.category) == ItemCategory.HELMETS ? Math.min(slots,HELMET_DECALS) : slots;
      }
      
      // The decal slots a weapon's window shows: the item's, at most WEAPON_DECALS.
      protected function weaponDecals() : int
      {
         return Math.min(int(this._data.decalAvailable),WEAPON_DECALS);
      }
      
      // The window's title; with the page arrows, it keeps between them.
      protected function showTitle(title:String, withArrows:Boolean) : void
      {
         fitText(this.container.textField,title,withArrows ? TITLE_WIDTH_BETWEEN_ARROWS : TITLE_WIDTH);
         if(Boolean(this._pagePrev))
         {
            this._pagePrev.visible = this._pageNext.visible = withArrows;
         }
      }

      private function onPageArrow(event:ButtonEvent) : void
      {
         if(hostDictId < 0 || !this._data || !(this._attachmentSlots.length > 0 && this._hasAppearance))
         {
            return;
         }
         this.showPage(this._page == PAGE_ATTACHMENTS ? PAGE_APPEARANCE : PAGE_ATTACHMENTS,true);
      }

      protected function addPageArrow(x:Number, pointRight:Boolean) : PageArrow
      {
         var arrow:PageArrow = new PageArrow();
         arrow.pointRight = pointRight;
         arrow.x = x;
         arrow.y = PAGE_ARROW_Y;
         arrow.visible = false;
         arrow.addEventListener(ButtonEvent.CLICK,this.onPageArrow);
         this.container.addChild(arrow);
         return arrow;
      }

      protected function cleanSlots() : void
      {
         var slotCount:int = (this._slots.length);
         var i:uint = 0;
         var slot:UpgradeSlot;
         while(i < slotCount)
         {
            slot = this._slots[i];
            slot.data = null;
            slot.startData = null;
            i++;
         }
      }
      
      public function setItemsCompatibility(pairs:Array) : void
      {
         var i:int = 0;
         var pair:Object;
         while(i < pairs.length)
         {
            pair = pairs[i];
            if(!_itemsAgreements[pair.first_item_dict_id])
            {
               _itemsAgreements[pair.first_item_dict_id] = new Array();
            }
            _itemsAgreements[pair.first_item_dict_id].push(pair.second_item_dict_id);
            i++;
         }
      }
      
      public function setSlotsRestrictions(restrictions:Array) : void
      {
         var i:int = 0;
         var restriction:Object;
         while(i < restrictions.length)
         {
            restriction = restrictions[i];
            if(!this._slotAgreements[restriction.slot_id])
            {
               this._slotAgreements[restriction.slot_id] = new Array();
            }
            this._slotAgreements[restriction.slot_id].push(restriction.category_id);
            i++;
         }
      }
      
      // A drag's start lights up the slots its item goes into (a slot takes a drop only lit up:
      // UpgradeSlot.handleDropEvent).
      public function selectAgeements(category:int, dictId:int = 0) : void
      {
         trace("UW::selectAgeements",category,dictId,this._slots);
         var i:int = 0;
         if(this._scroll.visible)
         {
            var target:UpgradeSlot = null;
            for each(var slot:UpgradeSlot in this._attachmentSlots)
            {
               if(this.takes(slot,category,dictId))
               {
                  target = slot;
                  if(slot.visible) break;
               }
            }
            if(target) this.revealAttachment(target);
         }
         while(i < this._slots.length)
         {
            this._slots[i].highlighted = this.takes(this._slots[i],category,dictId);
            i++;
         }
      }

      // Whether a slot, as the window shows it, takes an item of this category and dict id: holdsHere,
      // with nothing fitted in its way (inTheWay).
      protected function takes(slot:UpgradeSlot, category:int, dictId:int) : Boolean
      {
         if(!slot.enabled || (this._scroll.visible ? this._attachmentSlots.indexOf(slot) < 0 : !slot.visible))
         {
            return false;
         }
         return this.holdsHere(slot,category,dictId) && (hostDictId < 0 || this.inTheWay(slot.index,dictId) == null);
      }

      // Whether a slot holds an item of this category and dict id: a weapon's decals, camouflage
      // (decalSlot2) and the scopes that fit it (camoSlot); armour's by the slots' categories
      // (_slotAgreements, the game's restrictions added).
      protected function holdsHere(slot:UpgradeSlot, category:int, dictId:int) : Boolean
      {
         if(category == ItemCategory.CAMOUFLAGES && Boolean(this._data) && !camouflageGoesOn(this._data,dictId))
         {
            return false;
         }
         if(hostDictId >= 0)
         {
            return category == this.weaponSlotCategory(slot) && (category != ItemCategory.SCOPES || slotTakes(hostDictId,slot.index,dictId));
         }
         return Boolean(this._slotAgreements[slot.index]) && (this._slotAgreements[slot.index] as Array).indexOf(category) != -1;
      }

      // Where a double click puts an item (attach): the first slot shown that takes it and is
      // empty, else the first that takes it; none when a slot of the window holds it already.
      protected function slotFor(item:Object) : UpgradeSlot
      {
         var i:int = 0;
         var slot:UpgradeSlot = null;
         var first:UpgradeSlot = null;
         if(this.holds(null,uint(item.itemId)))
         {
            return null;
         }
         if(Boolean(this._chosenSlot) && this.takes(this._chosenSlot,int(item.category),int(item.dictId)))
         {
            return this._chosenSlot;
         }
         while(i < this._slots.length)
         {
            slot = this._slots[i];
            if(this.takes(slot,int(item.category),int(item.dictId)))
            {
               if(!slot.data)
               {
                  return slot;
               }
               if(first == null)
               {
                  first = slot;
               }
            }
            i++;
         }
         return first;
      }
      
      public function deselectAgeements() : void
      {
         trace("UW::deselectAgeements");
         var i:int = 0;
         while(i < this._slots.length)
         {
            if(this._slots[i].enabled || this._slots[i].highlighted == true)
            {
               trace("highlighted false");
               this._slots[i].highlighted = false;
            }
            i++;
         }
      }
      
      public function closePopup() : void
      {
         this.finishScroll();
         trace("closeUpgadePopup",this.decalControl.visible,visible);
         this.endSandbox();
         hostDictId = -1;
         this.rangeStrip.visible = false;
         this._rangeItem = 0;
         this._chosenSlot = null;
         if(this.decalControl.visible)
         {
            this.onCancelDecalPosition(null);
         }
         else
         {
            dispatchEvent(new Event(Event.CLOSE));
         }
         this.infoContainer.visible = this.previewHint.visible = false;
         trace("infoDescr::hide");
      }
      
      public function acceptChangesItem(item:Object = null) : void
      {
         this.acceptChanges();
      }
      
      protected function create_item(itemId:uint) : Object
      {
         var item:Object = this._inventory.getInventoryItem(itemId);
         if(!item)
         {
            return null;
         }
         trace("UW::create_item",item.iconId);
         var iconContainer:IconContainer = item.category == ItemCategory.DECALS ? IconContainer.getInstance("decals") : (item.category == ItemCategory.SCOPES ? IconContainer.getInstance("consumables") : this._iconContainerBig);
         var icon:Icon = iconContainer.getIcon(item.iconId);
         if(item.category == ItemCategory.SCOPES)
         {
            icon.scaleX = 0.55;
            icon.scaleY = 0.55;
         }
         var dragIcon:Icon = (item.dragIcon as Icon).clone();
         return {
            "itemId":item.itemId,
            "name":item.name,
            "icon":icon,
            "dragIcon":dragIcon,
            "attachedId":item.slotTarget,
            "category":item.category
         };
      }
      
      protected function configDecalSlot(slot:UpgradeSlot) : void
      {
         slot.contentCanvas.scaleX = slot.contentCanvas.scaleY = 1.1;
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         this.btnCancel = this.container.btnCancel;
         this.decalSlot2 = this.container.decalSlot2;
         this.decalSlot1 = this.container.decalSlot1;
         this.decalSlot = this.container.decalSlot;
         this.camoSlot = this.container.camoSlot;
         this.muzzleSlot = this.addAttachmentSlot(CosmeticSlot.MUZZLE);
         this.gripSlot = this.addAttachmentSlot(CosmeticSlot.GRIP);
         this.secondSightSlot = this.addAttachmentSlot(CosmeticSlot.SECOND_SIGHT);
         for(var partSlot:int = PART_FIRST; partSlot <= PART_LAST; partSlot++)
         {
            this.partSlots.push(this.addAttachmentSlot(partSlot));
         }
         this.placement = new SecondSightPanel();
         for each(var sideButton:SightButton in this.placement.sideButtons)
         {
            sideButton.addEventListener(ButtonEvent.CLICK,this.onSideButton);
         }
         addChild(this.placement);
         addChild(this.previewHint);
         this.sandboxPanel = new SandboxPanel();
         this.sandboxPanel.prevRound.addEventListener(ButtonEvent.CLICK,this.onSandboxRound);
         this.sandboxPanel.nextRound.addEventListener(ButtonEvent.CLICK,this.onSandboxRound);
         this.sandboxPanel.resetButton.addEventListener(ButtonEvent.CLICK,this.onSandboxReset);
         this.sandboxPanel.goButton.addEventListener(ButtonEvent.CLICK,this.onSandboxGo);
         addChild(this.sandboxPanel);
         this.rangeStrip = new RangeStrip();
         this.rangeStrip.goButton.addEventListener(ButtonEvent.CLICK,this.onRangeGo);
         this.rangeStrip.picker.prevRound.addEventListener(ButtonEvent.CLICK,this.onRangeRound);
         this.rangeStrip.picker.nextRound.addEventListener(ButtonEvent.CLICK,this.onRangeRound);
         addChild(this.rangeStrip);
         LocalizationData.addTextField(this.container.textField,"btn_upgrade_label");
         this.infoContainer.visible = false;
         this.btnCancel.enabled = true;
         this.decalSlot.index = CosmeticSlot.DECAL_1;
         this.decalSlot1.index = CosmeticSlot.DECAL_2;
         this.decalSlot2.index = CosmeticSlot.DECAL_3;
         this.camoSlot.index = CosmeticSlot.CAMOUFLAGE;
         this.configDecalSlot(this.decalSlot);
         this.configDecalSlot(this.decalSlot1);
         this.configDecalSlot(this.decalSlot2);
         this.dropSlots.visible = false;
         this._iconContainerBig = IconContainer.getInstance("camo_big");
         LocalizationData.addCallback(this.onLocal,"accept");
         this.camoSlot.setTransitionSize(95,105);
         this.decalSlot.setTransitionSize(95,105);
         this.decalSlot1.setTransitionSize(95,105);
         this.decalSlot2.setTransitionSize(95,105);
         this._slots.push(this.decalSlot,this.decalSlot1,this.decalSlot2,this.camoSlot,this.secondSightSlot,this.muzzleSlot,this.gripSlot);
         this._slots = this._slots.concat(this.partSlots);
         // A helmet can be the first item opened. Remember the movie's
         // original positions before either a helmet or a weapon moves them.
         this._slotPlaces = new Dictionary();
         for each(var original:UpgradeSlot in this._slots)
         {
            this._slotPlaces[original] = [original.x,original.y,original.scaleX,original.scaleY];
         }
         this._pagePrev = this.addPageArrow(PAGE_PREV_X,false);
         this._pageNext = this.addPageArrow(PAGE_NEXT_X,true);
         this._footerYs[this.btnCancel] = this.btnCancel.y;
         var child:int = 0;
         var shape:DisplayObject;
         while(child < this.container.numChildren)
         {
            shape = this.container.getChildAt(child);
            if(!(shape is UIComponent) && shape.height >= ATTACHMENTS_BOTTOM && (!this._frameArt || shape.height > this._frameArt.height))
            {
               this._frameArt = shape;
               this._frameHeight = shape.height;
            }
            if(!(shape is UIComponent) && shape.y >= ATTACHMENTS_BOTTOM)
            {
               this._footerYs[shape] = shape.y;
               // the strip is the taller one, its top rule the other
               if(!this._footer || shape.height > this._footer.height) this._footer = shape;
            }
            if(!(shape is UIComponent) && Math.abs(shape.y - SEPARATOR_Y) < 0.5 && shape.height < SEPARATOR_MAX_HEIGHT)
            {
               this._separator = shape;
            }
            child++;
         }
         this._footerHeight = this._footer.height;
         this._footerButtonWidth = this.btnCancel.width;
         this.deskTake = new SrvButtonSkinnedSk();
         this.deskTake.name = "deskTake";
         this.deskTake.visible = false;
         this.deskTake.x = this.btnCancel.x + (this._footerButtonWidth - DESK_BUTTON_WIDTH) / 2;
         this.deskTake.width = DESK_BUTTON_WIDTH;
         this.deskTake.addEventListener(ButtonEvent.CLICK,this.onSandboxGo);
         LocalizationData.addButton(this.deskTake,"st_srp_desk_take");
         this.container.addChild(this.deskTake);
         // Keep slot coordinates in the original window space. Only this
         // group is clipped, leaving the title, thumb and footer untouched.
         this._rowLayer.mouseEnabled = this._rowMask.mouseEnabled = false;
         this.container.addChild(this._rowLayer);
         this.container.addChild(this._rowMask);
         this._nothingFits = SightButton.field(this.container,"sandboxNothingFits",8,int(this._slotPlaces[this.decalSlot1][1]) + 20,168);
         this._nothingFits.multiline = this._nothingFits.wordWrap = true;
         this._nothingFits.height = 120;
         this._nothingFits.visible = false;
         for each(var attachment:UpgradeSlot in this.weaponAttachmentSlots())
         {
            this._rowLayer.addChild(attachment);
         }
         addEventListener(MouseEvent.CLICK,this.onMouseItemClick);
         var i:uint = 0;
         while(i < this._slots.length)
         {
            this._slots[i].addEventListener(DragEvent.DROP,this.onItemDropped);
            this._slots[i].addEventListener(UpgradeSlot.UPDATED,this.onItemUpdated);
            this._slots[i].addEventListener(ButtonEvent.CLICK,this.onItemClicked);
            this._slots[i].addEventListener(MouseEvent.CLICK,this.onItemMouseClicked);
            this._slots[i].addEventListener(MouseEvent.MOUSE_OVER,this.onItemOver);
            this._slots[i].addEventListener(MouseEvent.MOUSE_OUT,this.onItemOut);
            i = ++i;
         }
         if(Boolean(this.decalControl.cancelDecalPosition))
         {
            this.cancelDecalPosition = this.decalControl.cancelDecalPosition;
            this.cancelDecalPosition.visible = false;
            this.cancelDecalPosition.addEventListener(ButtonEvent.CLICK,this.onCancelDecalPosition);
            LocalizationData.addButton(this.cancelDecalPosition,"btn_cancel_decal_edit");
         }
         this.acceptDecalPosition = this.decalControl.acceptDecalPosition;
         trace("configUU",parent,this.acceptDecalPosition);
         if(Boolean(parent))
         {
            parent.addChild(this.decalControl);
            parent.addChild(this.infoContainer);
            this.infoContainer.mouseEnabled = false;
         }
         this.decalControl.visible = false;
         this.infoContainer.visible = false;
         LocalizationData.addTextField(this.decalControl.decalLabel,"decal_editor_label");
         LocalizationData.addTextField(this.decalControl.decalDescr,"decal_editor_description");
         LocalizationData.addButton(this.acceptDecalPosition,"btn_accept_decal_edit");
         this.acceptDecalPosition.visible = false;
         instance = this;
      }
      
      private function onItemMouseClicked(event:MouseEvent) : void
      {
         var category:int = 0;
         trace("onItemMouseClicked",event.target,event.currentTarget);
         var slot:UpgradeSlot = event.currentTarget as UpgradeSlot;
         if(!slot)
         {
            return;
         }
         // a weapon's scope, muzzle device or grip slot, empty or not: the list of its own kind (the
         // owner, 2026-11-22: "it should open those ones in a list", "not scopes")
         var kind:int = hostDictId >= 0 ? attachmentFilter(slot) : -1;
         if(kind >= 0 && event.target.name != "btnDrop")
         {
            var mouse:MouseEventEx = event as MouseEventEx;
            if(mouse && mouse.buttonIdx == MouseEventEx.RIGHT_BUTTON)
            {
               if(this._sandbox == null)
               {
                  this._inventory.showAttachmentMenu(this.fittedAttachment(slot),this);
               }
               return;
            }
            // the slot chosen: its own attachments bright in the list, the others dim (greyed)
            if(DeskMode.on)
            {
               // Press a slot to narrow the list, press it again to see every fitting part.
               this._chosenSlot = this._chosenSlot == slot ? null : slot;
               DeskMode.filter();
            }
            else
            {
               this._chosenSlot = slot;
               this._inventory.selectCategory([kind]);
            }
         }
         else if(hostDictId >= 0 && event.target.name != "btnDrop")
         {
            // a weapon's camouflage or decal slot, empty or not (a click on a filled slot's middle is
            // its change button): its own kind listed. Only an empty one listed it, and a filled
            // camouflage's click left the list on what it showed, the decals after a decal slot's
            // click (the owner, 2026-11-27: "when clicking camouflage slot in appearance of weapons
            // opens decals", "should open camo instead")
            this._inventory.selectCategory([this.weaponSlotCategory(slot)]);
         }
         else if(hostDictId < 0 && !slot.data)
         {
            // armour's empty slot, as the stock movie lists it
            category = int(this._slotAgreements[slot.index]);
            this._inventory.selectCategory([category]);
         }
      }

      // The Upgrades filter of a weapon's attachment slot (ShopFilters), -1 for any other slot.
      private function attachmentFilter(slot:UpgradeSlot) : int
      {
         if(slot.index >= PART_FIRST)
         {
            return ItemCategory.OTHER_ATTACHMENTS;
         }
         return slot == this.camoSlot || slot == this.secondSightSlot ? ItemCategory.SCOPES : (slot == this.muzzleSlot ? ItemCategory.MUZZLE_DEVICES : (slot == this.gripSlot ? ItemCategory.GRIPS : -1));
      }
      
      // What goes in a weapon's slot: its camouflage, its scope or a decal.
      protected function weaponSlotCategory(slot:UpgradeSlot) : int
      {
         return slot == this.decalSlot2 ? ItemCategory.CAMOUFLAGES : (slot == this.camoSlot || slot == this.secondSightSlot || slot == this.muzzleSlot || slot == this.gripSlot || slot.index >= PART_FIRST ? ItemCategory.SCOPES : ItemCategory.DECALS);
      }

      // A slot the movie's window does not place: the scope slot's own (SrvModifierRendererSk), hidden
      // until a weapon that takes its kind opens the window.
      protected function addAttachmentSlot(index:int) : UpgradeSlot
      {
         var slot:UpgradeSlot = new SrvModifierRendererSk();
         slot.name = index >= PART_FIRST ? "partSlot" + index : index == CosmeticSlot.MUZZLE ? "muzzleSlot" : (index == CosmeticSlot.GRIP ? "gripSlot" : "secondSightSlot");
         slot.index = index;
         slot.x = this.camoSlot.x;
         slot.y = this.camoSlot.y;
         slot.visible = false;
         this.container.addChild(slot);
         slot.setTransitionSize(95,105);
         return slot;
      }

      private function setScaleMode() : void
      {
      }
      
      private function onCancelDecalPosition(event:ButtonEvent) : void
      {
         if(!this.editData)
         {
            return;
         }
         trace("cancel_decal_edit",this._data.itemId,this.editData.itemId,event);
         LocalPlayerProfile.itemCall("cancel_decal_edit",this._data.itemId,this.editData.itemId);
         editData = null;
         this.lockControls(false);
      }
      
      private function onAcceptDecalPosition(event:ButtonEvent) : void
      {
         if(!this.editData)
         {
            return;
         }
         trace("accept_decal_edit",this._data.itemId,this.editData.itemId);
         LocalPlayerProfile.itemCall("accept_decal_edit",this._data.itemId,this.editData.itemId);
         editData = null;
         this.lockControls(false);
      }
      
      protected function lockControls(locked:Boolean, activeSlot:Object = null) : void
      {
         this.btnAccept.enabled = !locked;
         this.btnCancel.enabled = !locked;
         this.decalControl.visible = locked && visible;
         this.btnCancel.visible = !this.decalControl.visible;
         trace("infoDescr::lock");
         this.infoContainer.visible = !locked && visible && hostDictId < 0;
         if(hostDictId >= 0) this.showPlacement();
         mouseChildren = !locked;
         mouseEnabled = !locked;
         var i:uint = 0;
         while(i < this._slots.length)
         {
            if(locked)
            {
               if(this._slots[i].btnChange)
               {
                  this._slots[i].btnChange.visible = false;
               }
               if(this._slots[i].btnDrop)
               {
                  this._slots[i].btnDrop.visible = false;
               }
               trace("lock::",this._slots[i],activeSlot);
               if(this._slots[i] != activeSlot)
               {
                  this._slots[i].enabled = false;
                  this._slots[i].alpha = 0.6;
               }
               else
               {
                  this._slots[i].alpha = 1;
                  if(this._slots[i].selectedBorder)
                  {
                     this._slots[i].selectedBorder.visible = true;
                  }
                  if(this._slots[i].border && this._slots[i].border.inner)
                  {
                     this._slots[i].border.inner.visible = true;
                  }
               }
            }
            else
            {
               if(this._slots[i].border && this._slots[i].border.inner)
               {
                  this._slots[i].border.inner.visible = false;
               }
               if(this._slots[i].btnChange && this._slots[i].data)
               {
                  this._slots[i].btnChange.visible = true;
               }
               if(this._slots[i].btnDrop && this._slots[i].data)
               {
                  this._slots[i].btnDrop.visible = !this._slots[i].kept;
               }
               this._slots[i].enabled = true;
               this._slots[i].alpha = 1;
               if(this._slots[i].selectedBorder)
               {
                  this._slots[i].selectedBorder.visible = false;
               }
            }
            i++;
         }
      }
      
      private function onItemClicked(event:ButtonEvent) : void
      {
         stackTrace("onItemClciked");
         var slotData:Object = event.currentTarget.data;
         trace("onItemClicked:;",slotData ? slotData.category : null,event.target,event.currentTarget);
         if(slotData && slotData.category == ItemCategory.DECALS && this._sandbox == null)
         {
            if(event.target.name == "btnDrop")
            {
               return;
            }
            if(event.target.name == "btnChange" && !this.decalControl.visible)
            {
               editData = slotData;
               trace("enter_decal_editor",this._data.itemId,slotData.itemId);
               this.lockControls(true,event.currentTarget);
               LocalPlayerProfile.itemCall("start_decal_edit",this._data.itemId,slotData.itemId);
            }
         }
      }
      
      protected function onLocal(value:String) : void
      {
         this.decalSlot.label = LocalizationData.getName("decal_slot");
         this.decalSlot1.label = LocalizationData.getName("decal_slot");
         this.decalSlot2.label = LocalizationData.getName(hostDictId >= 0 ? "camo_slot" : "decal_slot");
         this.camoSlot.label = LocalizationData.getName("camo_slot");
         this.muzzleSlot.label = LocalizationData.getName("st_srp_muzzle_slot");
         this.gripSlot.label = LocalizationData.getName("st_srp_grip_slot");
         this.secondSightSlot.label = LocalizationData.getName("st_srp_second_sight");
         this.labelPartSlots();
         if(this._data && hostDictId >= 0)
         {
            this.showPlacement();
            return;
         }
         this.infoContainer.infoDescr.text = LocalizationData.getName("modification_screen_hint") + "\n" + LocalizationData.getName("modification_screen_edit_decal_hint");
         this.infoContainer.background.height = this.infoContainer.infoDescr.textHeight + 24;
      }
      
      private function onMouseItemClick(event:MouseEventEx) : void
      {
         if(event.buttonIdx == MouseEventEx.LEFT_BUTTON)
         {
            return;
         }
         var slot:DragSlot = event.target as DragSlot;
         trace("onMouseItemClick:::",event.target,event.currentTarget,slot);
         if(!slot || slot.enabled == false || slot.dragEnabled == false || slot.data == null)
         {
            return;
         }
         _selectedItem = slot;
      }
      
      private function dropElement() : void
      {
         this._selectedItem.data = null;
      }
      
      private function onItemOut(event:Event) : void
      {
         this.cardItem = null;
         this.cardSlot = null;
         dispatchEvent(new Event(HIDE_CARD));
      }
      
      // the item a slot holds: its card, as the inventory's (the owner, 2026-11-22: "I hover over grip")
      private function onItemOver(event:Event) : void
      {
         var slot:UpgradeSlot = event.currentTarget as UpgradeSlot;
         var item:Object = Boolean(slot) && Boolean(slot.data) ? (this._sandbox != null ? this._sandbox.heldIn(slot.index) : inventoryItem(uint(slot.data.itemId))) : null;
         if(!item)
         {
            return;
         }
         this.cardItem = item;
         this.cardSlot = slot;
         dispatchEvent(new Event(SHOW_CARD));
      }
      
      private function onItemUpdated(event:Event) : void
      {
         _upgrades = [];
         _hasChanges = true;
         trace("UW:onItemUpdated",event.target,event.currentTarget);
         var slot:UpgradeSlot = event.target as UpgradeSlot;
         var lastData:Object = slot.getLastData();
         trace("updateData::",slot.data,lastData);
         if(this._sandbox != null)
         {
            // emptied (its drop button, dragged out or to another slot): the sandbox's slot too
            if(!slot.data && this._sandbox.heldIn(slot.index) != null)
            {
               this._sandbox.put(slot.index,null);
            }
            this.showPlacement();
            return;
         }
         if(lastData && !slot.data && !this._moving && !this.holds(slot,uint(lastData.itemId)))
         {
            trace("drop_upgrade_item::updated",this._data.itemId,lastData.itemId);
            LocalPlayerProfile.itemCall("drop_upgrade_item",this._data.itemId,uint(lastData.itemId));
         }
         if(slot == this.secondSightSlot)
         {
            this.showPlacement();
         }
      }

      // Another slot of the window holds the item: a drag from one slot to another, whose drop
      // (relocate_upgrade_item, the move) comes before the slot it left is emptied (DragManager: the
      // target's drop, then the source's drag end). Dropping it then would take it off the item.
      protected function holds(except:UpgradeSlot, itemId:uint) : Boolean
      {
         var i:uint = 0;
         while(i < this._slots.length)
         {
            if(this._slots[i] != except && Boolean(this._slots[i].data) && uint(this._slots[i].data.itemId) == itemId)
            {
               return true;
            }
            i++;
         }
         return false;
      }

      private function onItemDropped(event:DragEvent) : void
      {
         trace("onItemDropped::",event.dragData);
         if(!event.dragData)
         {
            return;
         }
         if(this._sandbox != null)
         {
            // a list item, or another slot's (its data carries the item: sandboxSlotData)
            this.sandboxPut(event.target as UpgradeSlot,event.dragData is ItemData ? event.dragData : event.dragData.sandboxItem);
            return;
         }
         if(int(event.dragData.descriptor) == ItemPlace.SHOP)
         {
            this.buyInto(event.target as UpgradeSlot,event.dragData);
            return;
         }
         this.put(event.target as UpgradeSlot,uint(event.dragData.itemId));
      }

      // A shop entry of the list (offersToBuy) into a slot, by a drop or a double click: the shop's buy
      // dialog (its price, its OK greyed when the silver is short), and on its OK the item, owned at
      // once by guess (lobby-prediction.md), goes into the slot as an owned one's drop puts it, while
      // the window is still on that weapon. Its attach goes out at the buy's answer with the server's
      // id (LocalPlayerProfile.itemCall); until then the slot keeps it (_buying).
      protected function buyInto(slot:UpgradeSlot, item:Object) : void
      {
         var weapon:uint = uint(this._data.itemId);
         var window:UpgradeWindow = this;
         this._inventory.buyForWindow(item,function(ids:Array):void
         {
            if(ids == null || ids.length == 0 || !window.visible || !window._data || uint(window._data.itemId) != weapon || !window.takes(slot,int(item.category),int(item.dictId)))
            {
               return;
            }
            window.put(slot,uint(ids[0]));
         });
      }

      // What became of the attach of an item bought into a slot (buyInto): sent (its buy answered, the
      // item the server's), the account's updates show the slot from then on; dropped (the buy made no
      // item), the slot empties.
      protected function boughtTold(slot:UpgradeSlot, itemId:uint) : Function
      {
         var window:UpgradeWindow = this;
         return function(step:int):void
         {
            if(window._buying[slot] !== itemId)
            {
               return;
            }
            delete window._buying[slot];
            if(step == Guesses.DROP && Boolean(slot.data) && uint(slot.data.itemId) == itemId)
            {
               slot.data = null;
               window.showPlacement();
            }
            // the range's button waits for no attach now (rangeOffered)
            window.showRangeStrip();
         };
      }

      // An owned item into a slot, as a drop (onItemDropped) or a double click (attach) puts it:
      // shown in the slot at once and sent to the game (relocate_upgrade_item); what the slot held
      // comes off the item there.
      protected function put(slot:UpgradeSlot, itemId:uint) : void
      {
         var i:uint = 0;
         var other:UpgradeSlot = null;
         var item:Object = null;
         while(i < this._slots.length)
         {
            other = this._slots[i];
            trace("slotId::",itemId,other.data ? other.data.itemId : "ff");
            if(other.data && other.data.itemId == itemId)
            {
               // a move from another slot of this window: the relocate below moves it on the
               // server (keeping a decal's place), so emptying the slot it left sends no drop
               this._moving = true;
               other.dropSlot();
               this._moving = false;
            }
            i++;
         }
         trace("updateData::");
         item = this.create_item(itemId);
         // an item not owned (none should be listed): nothing to put, and no error that would
         // leave the drag on the cursor
         if(item == null)
         {
            return;
         }
         this.revealAttachment(slot);
         // a second sight put in the empty slot goes on the left (the server's), one in its place keeps
         // the side
         if(slot == this.secondSightSlot && !slot.data)
         {
            this._side = SightPlace.LEFT;
         }
         slot.setData(item);
         this.showPlacement();
         trace("relocate_upgrade_item",this._data.itemId,uint(slot.data.itemId),uint(slot.index));
         delete this._buying[slot];
         if(Guesses.guessedId(itemId))
         {
            this._buying[slot] = itemId;
            LocalPlayerProfile.itemCallTold(this.boughtTold(slot,itemId),"relocate_upgrade_item",this._data.itemId,itemId,uint(slot.index));
            return;
         }
         LocalPlayerProfile.itemCall("relocate_upgrade_item",this._data.itemId,uint(slot.data.itemId),uint(slot.index));
      }
      
      // The shooting range's sandbox (docs/notes/shooting-range-menu.md, "The sandbox"): this window
      // for any weapon's data, an owned item or a shop entry (locked or not), every attachment that
      // fits it tried for free. Its state is one RangeSandbox (the slots' dict ids, the second
      // sight's side, the round); the slots show it. Nothing it does calls the account: the list's
      // clicks and drops (sandboxTakes, attach, buyAttachment, onItemDropped) put a fitting item in
      // the state, a slot emptied (onItemUpdated) takes it out, the side (onSideButton) is the
      // state's; RangeSandbox.refuses keeps the account's doors shut while it is open. An owned
      // weapon starts from what it wears, a shop one from nothing. No Appearance page, no decal,
      // no reticle's edit, no right-click menu. Its strip (SandboxPanel) has the round, Reset and Go;
      // the footer returns to the weapons at the desk. A build in hand supplies `start` instead
      // of what the weapon wears, including its parts, so Reset restores that exact build.
      public function openSandbox(weapon:ItemData, start:Object = null) : void
      {
         this.endSandbox();
         this._sandbox = this.sandboxFor(weapon,start);
         if(this._sandbox == null)
         {
            return;
         }
         this._sandbox.begin();
         this.btnAccept.label = LocalizationData.getName(DeskMode.on ? "st_srp_rooms_back" : "close");
         var shown:ItemData = this._sandbox.owned ? inventoryItem(this._sandbox.owned) as ItemData : weapon;
         this.setData(shown,true,PAGE_ATTACHMENTS);
      }

      // Looking at a weapon on the desk and opening it start with the same build. Constructing
      // it alone does not open the workshop, change the account or reach the lobby character.
      public function sandboxFor(weapon:ItemData, start:Object = null) : RangeSandbox
      {
         var held:Object = {};
         var side:int = SightPlace.LEFT;
         // an owned weapon: the inventory's item (a guessed one is not the server's yet: a shop one)
         var owned:ItemData = Boolean(weapon) && weapon.descriptor <= ItemPlace.INVENTORY && !Guesses.guessedId(uint(weapon.itemId)) ? inventoryItem(uint(weapon.itemId)) as ItemData : null;
         var shown:ItemData = owned != null ? owned : weapon;
         if(shown == null || !isWeaponCategory(int(shown.category)))
         {
            return null;
         }
         if(start != null)
         {
            held = start.held;
            side = int(start.side);
         }
         else if(owned != null)
         {
            var fit:Object = savedFit(owned);
            held = fit.held;
            side = int(fit.side);
         }
         var dictId:int = int(shown.dictId);
         return new RangeSandbox(dictId,owned != null ? uint(owned.itemId) : 0,held,side,Boolean(this._inventory) ? this._inventory.roundsFor(dictId) : [],start != null ? int(start.round) : kitRound(dictId));
      }

      // An owned weapon's attachments as the account has them (its kit record and its parts, as the
      // workshop reads them): `held`, slot -> the inventory's item (RangeSandbox's slots), and the
      // second sight's `side`.
      protected static function savedFit(owned:ItemData) : Object
      {
         var held:Object = {};
         var side:int = SightPlace.LEFT;
         var slot:int = 0;
         var item:Object = null;
         for each(var upgrade:Object in fitted(owned))
         {
            slot = upgrade == null ? -1 : (upgrade.param == undefined ? CosmeticSlot.CAMOUFLAGE : int(upgrade.param));
            item = slot >= CosmeticSlot.CAMOUFLAGE ? inventoryItem(uint(upgrade.id)) : null;
            if(item != null)
            {
               held[slot] = item;
               if(slot == CosmeticSlot.SECOND_SIGHT)
               {
                  side = int(upgrade.side);
               }
            }
         }
         return {"held":held,"side":side};
      }

      // The sandbox's end, whatever closed the window (closePopup, LobbyMenu.closeModifierWindow):
      // its guard off, the game's bench back (RangeSandbox.end). Nothing when none is open.
      public function endSandbox() : void
      {
         var ended:RangeSandbox = this._sandbox;
         if(ended == null)
         {
            return;
         }
         this._sandbox = null;
         if(DeskMode.on) this.container.scaleX = this.container.scaleY = 1;
         ended.end();
         this.sandboxPanel.visible = false;
         this._nothingFits.visible = false;
         this.btnAccept.label = LocalizationData.getName("confirm");
      }

      public static function get sandboxOpen() : Boolean
      {
         return Boolean(instance) && instance._sandbox != null;
      }

      // The list's double click while the sandbox is open (InventoryList.onItemDoubleClick): an
      // attachment that fits goes into its slot (sandboxPick); true, the click taken, whatever it
      // was on. False when no sandbox is open.
      public static function sandboxTakes(item:Object) : Boolean
      {
         if(!sandboxOpen)
         {
            return false;
         }
         if(Boolean(item) && instance.visible && !instance.decalControl.visible)
         {
            instance.sandboxPick(item);
         }
         return true;
      }

      // Whether the sandbox lists an item whatever the list's seller and lock filters: every
      // attachment that fits its weapon.
      public static function sandboxLists(item:Object) : Boolean
      {
         return sandboxOpen && instance.visible && hostDictId >= 0 && Boolean(item) && int(item.category) == ItemCategory.SCOPES && fits(hostDictId,int(item.dictId));
      }

      // The round the chosen kit loads a weapon with (MatchEffects.roundOf), 0 for none.
      private static function kitRound(weaponDictId:int) : int
      {
         try
         {
            var effects:Object = LocalPlayerProfile.me != null ? LocalPlayerProfile.me.matchEffects() : null;
            var round:Object = effects != null ? effects.roundOf(weaponDictId) : null;
            return round != null ? int(round.id) : 0;
         }
         catch(e:Error)
         {
         }
         return 0;
      }

      // The slots as the sandbox holds them.
      protected function showSandbox() : void
      {
         var slot:UpgradeSlot = null;
         var held:Object = null;
         for each(slot in this.weaponAttachmentSlots())
         {
            held = this._sandbox.heldIn(slot.index);
            slot.data = held != null ? this.sandboxSlotData(held) : null;
            slot.startData = null;
         }
         this._side = this._sandbox.side;
      }

      // A slot's data for an item the sandbox holds (an owned item or a shop entry), as create_item
      // makes an owned one's; `sandboxItem` the item itself (a drag from the slot carries it).
      protected function sandboxSlotData(item:Object) : Object
      {
         var scope:Boolean = int(item.category) == ItemCategory.SCOPES;
         var iconContainer:IconContainer = scope ? IconContainer.getInstance("consumables") : this._iconContainerBig;
         var icon:Icon = iconContainer.getIcon(item.iconId);
         if(scope)
         {
            icon.scaleX = 0.55;
            icon.scaleY = 0.55;
         }
         return {
            "itemId":(int(item.descriptor) <= ItemPlace.INVENTORY ? uint(item.itemId) : 0),
            "dictId":int(item.dictId),
            "name":item.name,
            "icon":icon,
            "dragIcon":(item.dragIcon is Icon ? (item.dragIcon as Icon).clone() : iconContainer.getIcon(item.iconId)),
            "attachedId":0,
            "category":item.category,
            "sandboxItem":item
         };
      }

      // A double click's item into the sandbox: the slot chosen when it takes the item, else the
      // first slot shown that takes it and is empty, else the first that takes it; nothing when a
      // slot holds that attachment already (and none is chosen) or none takes it.
      protected function sandboxPick(item:Object) : Boolean
      {
         var category:int = int(item.category);
         var dictId:int = int(item.dictId);
         var slot:UpgradeSlot = null;
         var first:UpgradeSlot = null;
         var each:UpgradeSlot = null;
         if(Boolean(this._chosenSlot) && this.takes(this._chosenSlot,category,dictId))
         {
            return this.sandboxPut(this._chosenSlot,item);
         }
         for each(each in this.weaponAttachmentSlots())
         {
            if(this._sandbox.dictIn(each.index) == dictId)
            {
               return false;
            }
         }
         for each(each in this.weaponAttachmentSlots())
         {
            if(this.takes(each,category,dictId))
            {
               if(!each.data)
               {
                  slot = each;
                  break;
               }
               if(first == null)
               {
                  first = each;
               }
            }
         }
         return this.sandboxPut(slot != null ? slot : first,item);
      }

      // An item into one of the sandbox's slots (a double click's, a drop's): only where it fits
      // with nothing in its way (takes: the pairs, SecondSights, PartExcludes as the slots show
      // them); shown at once, the game's bench told (RangeSandbox.put). False when it does not go.
      protected function sandboxPut(slot:UpgradeSlot, item:Object) : Boolean
      {
         if(slot == null || item == null || this._attachmentSlots.indexOf(slot) < 0 || !this.takes(slot,int(item.category),int(item.dictId)))
         {
            return false;
         }
         var held:Object = this._sandbox.heldIn(slot.index);
         if(held != null && int(held.dictId) == int(item.dictId))
         {
            return false;
         }
         this.revealAttachment(slot);
         this._sandbox.put(slot.index,item);
         this._side = this._sandbox.side;
         slot.setData(this.sandboxSlotData(item));
         this.showPlacement();
         return true;
      }

      // Go: the sandbox's build to the range (RangeLaunch, the long SR1 form); the window closes
      // first. False, and nothing done, when no sandbox is open or the player cannot go now.
      public function sandboxGo() : Boolean
      {
         // The shooting range desk gives control back as the game prepares this build.
         if(DeskMode.on)
         {
            return DeskMode.pick(this._sandbox);
         }
         if(this._sandbox == null || !RangeLaunch.canGo())
         {
            return false;
         }
         var text:String = this._sandbox.text();
         this.closePopup();
         return RangeLaunch.start(text);
      }

      // The owned workshop's "Go to shooting range" (docs/notes/shooting-range-menu.md, "The workshop's
      // button"): offered for an owned weapon the server has (no guessed id), outside the sandbox
      // (its strip has its own Go) and the decal editor, with no attach waiting for its buy's
      // answer (_buying), and where the inventory's entry is (RangeEntry.offered). Everything else
      // the window shows is the account's already: each put, drop and side went out at once.
      protected function rangeOffered() : Boolean
      {
         if(this._data == null || hostDictId < 0 || this._sandbox != null || this.decalControl.visible || this._inventory == null)
         {
            return false;
         }
         var itemId:uint = uint(this._data.itemId);
         if(itemId == 0 || Guesses.guessedId(itemId) || !this._inventory.owns(itemId))
         {
            return false;
         }
         for(var waiting:Object in this._buying)
         {
            return false;
         }
         return RangeEntry.offered(this._data);
      }

      // The button's strip: centred below the model as the second sight's, at their scale, above both
      // the band that strip shows in and the preview hint, so it covers and moves neither.
      public function showRangeStrip() : void
      {
         var strip:RangeStrip = this.rangeStrip;
         if(strip == null)
         {
            return;
         }
         if(!this.rangeOffered())
         {
            strip.visible = false;
            return;
         }
         var itemId:uint = uint(this._data.itemId);
         if(this._rangeItem != itemId)
         {
            // the round starts as the sandbox's: the chosen kit's round for the weapon, else the
            // lowest it takes (RangeSandbox's rule)
            var dictId:int = int(this._data.dictId);
            var start:RangeSandbox = new RangeSandbox(dictId,itemId,{},SightPlace.LEFT,Boolean(this._inventory) ? this._inventory.roundsFor(dictId) : [],kitRound(dictId));
            this._rangeItem = itemId;
            this._rangeRounds = start.rounds;
            this._rangeRound = start.round;
         }
         strip.show(this._rangeRound,this._rangeRounds.length);
         var room:Number = this.container.x + x;
         var scale:Number = Math.min(1,Math.max(1,room - 48) / SecondSightPanel.WIDTH);
         strip.scaleX = strip.scaleY = scale;
         strip.x = Math.round((room - RangeStrip.WIDTH * scale) / 2 - x);
         var bottom:Number = MainScene.stageHeight - y;
         // the second sight's strip's top (showPlacement) and the preview hint's (PreviewHint.place)
         var band:Number = Math.min(bottom - 96 - SecondSightPanel.HEIGHT * scale,bottom - 119);
         strip.y = Math.round(band - 8 - RangeStrip.HEIGHT * scale);
      }

      // The button: the window closes first (as Go's: LobbyMenu.closeModifierWindow's exit_item_upgrade
      // goes before the ask), then the launch with the long SR1 form of the weapon as the account has
      // it (savedFit: what the window shows, each change having gone out when made) and the round
      // chosen, made by RangeSandbox's own text() (no sandbox is begun: no guard, no bench). The
      // lobby keeps the gun's records of the modules and parts it names, so the chosen reticles go
      // too. Nothing is saved or bought. False, and nothing done, when it is not offered now.
      public function rangeGo() : Boolean
      {
         if(!this.rangeOffered())
         {
            this.showRangeStrip();
            return false;
         }
         var text:String = this.rangeText();
         this.closePopup();
         return RangeLaunch.start(text);
      }

      // The ask the button sends now (the harness's too).
      public function rangeText() : String
      {
         // the inventory's item (the window may show a kit's copy of it), as the sandbox reads it
         var owned:ItemData = inventoryItem(uint(this._data.itemId)) as ItemData;
         if(owned == null)
         {
            owned = this._data;
         }
         var fit:Object = savedFit(owned);
         return new RangeSandbox(int(owned.dictId),uint(owned.itemId),fit.held,int(fit.side),this._rangeRounds,this._rangeRound).text();
      }

      public function get rangeRound() : int
      {
         return this._rangeRound;
      }

      private function onRangeGo(event:ButtonEvent) : void
      {
         this.rangeGo();
      }

      // The picker's arrows: the next or the previous round the weapon takes, round the list.
      private function onRangeRound(event:ButtonEvent) : void
      {
         var count:int = this._rangeRounds.length;
         if(count == 0 || !this.rangeStrip.visible)
         {
            return;
         }
         var at:int = this._rangeRounds.indexOf(this._rangeRound);
         var step:int = event.currentTarget == this.rangeStrip.picker.prevRound ? -1 : 1;
         this._rangeRound = int(this._rangeRounds[((at + step) % count + count) % count]);
         this.showRangeStrip();
      }

      // Reset: back to the start (RangeSandbox.reset).
      public function sandboxReset() : void
      {
         if(this._sandbox == null)
         {
            return;
         }
         this._sandbox.reset();
         this.showSandbox();
         this.showPlacement();
      }

      // The state shown (the harness's).
      public function get sandbox() : RangeSandbox
      {
         return this._sandbox;
      }

      private function onSandboxRound(event:ButtonEvent) : void
      {
         if(this._sandbox == null)
         {
            return;
         }
         this._sandbox.stepRound(event.currentTarget == this.sandboxPanel.prevRound ? -1 : 1);
         this.showSandboxPanel();
      }

      private function onSandboxReset(event:ButtonEvent) : void
      {
         this.sandboxReset();
      }

      private function onSandboxGo(event:ButtonEvent) : void
      {
         this.sandboxGo();
      }

      // The strip below the model: over the second sight's when that shows, else where it would be.
      protected function showSandboxPanel() : void
      {
         var panel:SandboxPanel = this.sandboxPanel;
         if(panel == null)
         {
            return;
         }
         if(this._sandbox == null)
         {
            panel.visible = false;
            return;
         }
         var canGo:Boolean = DeskMode.on ? this._sandbox.round != 0 : RangeLaunch.canGo();
         panel.show(this._sandbox.round,this._sandbox.rounds.length,canGo,DeskMode.on);
         this.deskTake.enabled = canGo;
         var room:Number = this.container.x + x;
         panel.scaleX = panel.scaleY = Math.min(1,Math.max(1,room - 48) / SandboxPanel.WIDTH);
         panel.x = Math.round((room - SandboxPanel.WIDTH * panel.scaleX) / 2 - x);
         var bottom:Number = this.placement.visible ? this.placement.y - 8 : MainScene.stageHeight - y - 96;
         panel.y = Math.round(bottom - SandboxPanel.HEIGHT * panel.scaleY);
      }

      // A weapon with nothing that fits, in the sandbox: a line where the slots would be.
      protected function showNothingFits() : void
      {
         if(this._nothingFits == null)
         {
            return;
         }
         this._nothingFits.visible = this._sandbox != null && this._attachmentSlots.length == 0;
         if(this._nothingFits.visible)
         {
            var format:TextFormat = new TextFormat("Calibri",18,0xB4C0C7,true);
            format.align = "center";
            this._nothingFits.defaultTextFormat = format;
            this._nothingFits.text = LocalizationData.getName("st_srp_range_nothing_fits");
         }
      }

      private function completeRelocate(result:Object) : void
      {
         var dragEvent:DragEvent = result.dragEvent;
         var slot:UpgradeSlot = dragEvent.target as UpgradeSlot;
         trace("updateData::");
         slot.setData(this.create_item(dragEvent.dragData.itemId));
      }
      
      private function acceptChanges(event:ButtonEvent = null) : void
      {
         _hasChanges = false;
         this.closePopup();
      }
      
      // Cancel: each slot back to what it held when the window opened (startData). The drops go out
      // first, a part's last (a fitted thing may need it: inTheWay), then the puts, a part's first (a
      // thing may need it on): the server takes each in that order.
      private function cancelChanges(event:ButtonEvent = null) : void
      {
         var slot:UpgradeSlot = null;
         var drops:Array = [];
         var puts:Array = [];
         var parts:Array = [];
         _hasChanges = false;
         this.closePopup();
         for each(slot in this._slots)
         {
            if(Boolean(slot.data) && (!slot.startData || slot.data.itemId != slot.startData.itemId))
            {
               (slot.index >= PART_FIRST ? parts : drops).push(slot);
            }
         }
         for each(slot in drops.concat(parts))
         {
            LocalPlayerProfile.itemCall("drop_upgrade_item",this._data.itemId,uint(slot.data.itemId));
         }
         parts = [];
         for each(slot in this._slots)
         {
            if(Boolean(slot.startData) && (!slot.data || slot.data.itemId != slot.startData.itemId))
            {
               (slot.index >= PART_FIRST ? parts : puts).push(slot);
            }
         }
         for each(slot in parts.concat(puts))
         {
            LocalPlayerProfile.itemCall("relocate_upgrade_item",this._data.itemId,uint(slot.startData.itemId),uint(slot.index));
         }
      }
   }
}


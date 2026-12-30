package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.MovieClip;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.KeyboardEvent;
   import flash.events.MouseEvent;
   import flash.events.TimerEvent;
   import flash.external.ExternalInterface;
   import flash.geom.Point;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextLineMetrics;
   import flash.ui.Keyboard;
   import flash.utils.Dictionary;
   import flash.utils.Timer;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.DragSlot;
   import scaleform.clik.controls.ScrollingList;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.IndexEvent;
   import scaleform.clik.events.ListEvent;
   import scaleform.clik.interfaces.IListItemRenderer;
   import scaleform.gfx.MouseEventEx;
   import scaleform.gfx.TextFieldEx;
   import survarium.data.ArmourSets;
   import survarium.data.BonusOrder;
   import survarium.data.Guesses;
   import survarium.data.Relocation;
   import survarium.Util;
   import survarium.constants.ItemRank;
   import survarium.constants.Colors;
   import survarium.constants.Events;
   import survarium.core.Icon;
   import survarium.data.IconContainer;
   import survarium.data.ItemData;
   import survarium.data.LocalizationData;
   import survarium.data.PropertiesDescriptor;
   import survarium.upgrade.ReticleChoice;
   import survarium.upgrade.ReticlePanel;
   import survarium.interfaces.IAmmoShare;
   import survarium.interfaces.IInventoryItemFactory;
   import survarium.interfaces.IInventoryItemRenderer;
   import survarium.interfaces.ILocalPaperDoll;
   import survarium.interfaces.ILocalPlayerProfile;
   import survarium.interfaces.IPaperDollSlot;
   import survarium.item.ArmourSet;
   import survarium.item.InventoryItem;
   import survarium.item.ItemFactory;
   import survarium.item.ItemNames;
   import survarium.item.WeaponMovement;
   import survarium.item.WeaponParts;
   import survarium.item.ModificationRolls;
   import survarium.messages.MessageCraftItem;
   import survarium.range.RangeEntry;
   import survarium.range.RangeLaunch;
   import survarium.range.RangeSandbox;
   import survarium.range.DeskMode;
   import survarium.upgrade.UpgradeWindow;
   import survarium.constants.BuyOrigin;
   import survarium.constants.Faction;
   import survarium.constants.InventoryTab;
   import survarium.constants.KeyCode;
   import survarium.constants.ItemCategory;
   import survarium.constants.ItemCondition;
   import survarium.constants.ItemDefaults;
   import survarium.constants.ItemPlace;
   import survarium.constants.ItemPrice;
   import survarium.constants.ModificationState;
   import survarium.constants.ModifierType;
   import survarium.constants.QuickSlotSize;
   import survarium.constants.ShopFilter;
   import survarium.constants.SuperCategory;
   import survarium.constants.VoucherType;
   import survarium.constants.WeaponHands;
   import survarium.constants.ProfileSlot;
   import survarium.player.LocalPaperDoll;
   import survarium.player.LocalPlayerProfile;
   import survarium.player.ReasonsTip;
   
   public class InventoryList extends FiltersWindow implements IInventoryItemFactory
   {
      
      public static const MAX_FREE_ITEMS_COUNT:uint = 1000;
      
      public static const HIDE_ITEM_HINT:String = "hideItemHint";
      
      public static var AllOW_COMPARE:Boolean = true;
      
      private var _inventoryItems:Array;
      
      private var _shopItems:Array;
      
      private var _inventoryItemsDict:Dictionary;

      // The entry each item was last brought up to date from (setupInventoryData), by item id.
      private var _entries:Object = {};
      
      private var _dragListener:Function;
      
      private var _newItemsInfo:Array = new Array();
      
      private var _oldItems:Array = new Array();
      
      private var _activated:Boolean = false;
      
      private var _inventoryLocked:Boolean = false;
      
      private var _shopLocked:Boolean = false;
      
      private var _cardItem:Object = null;
      
      private var _ammoItems:Array;
      
      private var _propsDescriptor:PropertiesDescriptor;
      
      private var _ignoreNextAttach:int = 0;
      
      
      private var _activeItems:int = InventoryTab.INVENTORY;
      
      private var _allwayShowControlPanel:Boolean = false;
      
      private var _hoverIndex:int = -1;

      // The item the right-click menu was opened on (a list item or a kit item): its Repair,
      // Modification, Upgrade and Attachments act on it (menuItem).
      private var _menuItem:ItemData = null;

      public var updateItemCard:Boolean = true;
      
      public var ignoreSelection:Boolean = false;
      
      public var tx_weight_label:TextField;
      
      public var tx_weight:TextField;
      
      public var tx_total_label:TextField;
      
      public var tx_total:TextField;
      
      public var shopSubsystem:UIWindow = new UIWindow();
      
      public var bundleList:MovieClip;
      
      public var item_compare:ItemCompare;
      
      public var checkbox_all_traders:Button;
      
      public var _item_control:*;
      
      public var shop_lights:MovieClip;
      
      public var checkboxCompareItems:Button;
      
      public var shopTab:ButtonBarDynam = new ButtonBarDynam();
      
      public var itemControlPanel:ItemControlPanel;
      
      public var isShop:Boolean = false;
      
      protected var _bundleItems:Array = [];
      
      private var _filterItems:Array;
      
      protected var _filterDictId:int = -1;
      
      protected var _filterselectedId:int = -1;

      // The craft window's items in its slots (craft-menu.md, "Items in the slots"): left out of
      // its list, still owned.
      private var _craftSlotted:Array = [];
      
      // The lists' one order (the owner, 2026-11-02: "it should always be per level"; there is no sort
      // to choose): what can be bought first, then by level, the price last.
      private static const LIST_ORDER:Array = ["buyValue","equipmentLevel","superCategory","category","dictId","rank","value","price","factionId"];

      // The search box (docs/notes/item-search.md), always there under the grid: the grid is
      // SEARCH_ROW shorter (the fade at its foot moves up with it), and the box sits in that row,
      // centred between the grid's foot and the item panel's buttons (placeSearch),
      // centred on the list: the friends window's name box SEARCH_WIDE times as wide, its text and
      // height SEARCH_GROW px bigger. All in the list's own units: the lobby scales the list.
      private static const SEARCH_ROW:int = 40;
      
      // where the item panel's buttons start below its y (its art; measured in the game: the
      // panel's bounds reach higher than what shows)
      private static const SEARCH_PANEL_TOP:int = 19;
      
      // wide enough for the empty box's hint, its "+" examples whole in every language (owner
      // 2026-11-06), the grid's width nearly: scripts/item-search/check.sh measures every language
      private static const SEARCH_WIDE:Number = 1.75;
      
      private static const SEARCH_GROW:int = 4;
      
      // a magnifier at the box's right (drawn: the friends search's is part of its window's art):
      // its place from the right, its size, its grey (the empty box's word's), and the text's gap
      // before it
      private static const SEARCH_ICON_RIGHT:int = 10;
      
      private static const SEARCH_ICON_SIZE:int = 13;
      
      private static const SEARCH_ICON_COLOUR:uint = 0xAAAAAA;
      
      private static const SEARCH_ICON_GAP:int = 4;
      
      // A word typed shorter than this matches only as a part of the name; from SEARCH_SPREAD on,
      // its letters in order with others between (at most SEARCH_SPREAD_MOST times its length
      // apart); from SEARCH_TYPO on, also with one letter wrong, missing, extra or swapped, and
      // from SEARCH_TYPO_TWO on with two.
      private static const SEARCH_SPREAD:int = 3;
      
      private static const SEARCH_SPREAD_MOST:int = 3;
      
      private static const SEARCH_TYPO:int = 4;
      
      private static const SEARCH_TYPO_TWO:int = 8;
      
      // A word's match, best first: at the name's start, at a word's start, inside a word, its
      // letters in order (less the further apart), with typos (less for each).
      private static const MATCH_START:int = 400;
      
      // A "+" word naming a kind of item (owner 2026-11-06; a plain word until then, 2026-10-22), or
      // its start from 3 letters on: [the words, the category, or with group the super category].
      // The words of every language match, whatever the game's language (search words, not texts
      // shown: they are not in the dictionaries). The tip lists the first word of each kind some
      // item is (listSearchWords). No word that starts a bonus's name (armor, armour, páncél,
      // panssari: the Armor bonus; a "+" word names a kind before a bonus, searchQuery).
      private static const SEARCH_KIND_LEAST:int = 3;
      
      private static const SEARCH_KINDS:Array = [
         {words:["gear","equipment","спорядження","снаряжение","экипировка", "oprema","výbava","vybaveni","felszerelés","felszereles","varusteet","рыштунак","экіпіроўка","equipamento"],group:SuperCategory.EQUIPMENT},
         {words:["items","предмети","предметы","predmeti","předměty","predmety","tárgyak","targyak","esineet","прадметы","itens"],group:SuperCategory.ITEMS},
         {words:["helmet","helmets","шолом","шлем","šlem","helma","sisak","kypärä","kypara","capacete"],category:ItemCategory.HELMETS},
         {words:["mask","masks","маска","maska","maszk","naamari","máscara","mascara"],category:ItemCategory.MASKS},
         {words:["body","vest","vests","бронежилет","pancir","vesta","pancíř","liivi","бронекамізэлька","colete"],category:ItemCategory.BODY_ARMOR},
         {words:["rig","rigs","розвантаження","разгрузка","prsluk","nosný systém","taktikai mellény","taisteluliivi"],category:ItemCategory.RIGS},
         {words:["gloves","рукавички","перчатки","rukavice","kesztyű","kesztyu","käsineet","kasineet","пальчаткі","luvas"],category:ItemCategory.GLOVES},
         {words:["pants","trousers","штани","штаны","pantalone","kalhoty","nadrág","nadrag","housut","calças","calcas"],category:ItemCategory.PANTS},
         {words:["boots","черевики","ботинки","čizme","boty","bakancs","saappaat","боты","botas"],category:ItemCategory.BOOTS}];
      
      // SEARCH_KINDS' words as the search compares them (made once)
      private static var _kindForms:Array;

      private static const MATCH_WORD:int = 350;
      
      private static const MATCH_PART:int = 300;
      
      private static const MATCH_SPREAD:int = 250;
      
      private static const MATCH_SPREAD_LEAST:int = 200;
      
      private static const MATCH_TYPO:int = 150;
      
      private static const MATCH_TYPO_EACH:int = 25;

      // A word typed that is a whole word of the name, not its start only, over the start's match
      // (item-names.md: "feather" before "featherweight"; less than the steps between the matches).
      private static const MATCH_WHOLE:int = 25;
      
      // The search compares small letters without accents, and Cyrillic in Latin letters (so that
      // "ak" finds АК-74М and a Ukrainian name finds its Russian spelling); every other letter and
      // digit as it is, anything else separates words.
      private static const SEARCH_LETTERS:Object = {
         "à":"a","á":"a","â":"a","ã":"a","ä":"a","å":"a","ā":"a","ą":"a","Ą":"a",
         "ç":"c","ć":"c","č":"c","Ć":"c","Č":"c",
         "ď":"d","đ":"d","Ď":"d","Đ":"d",
         "è":"e","é":"e","ê":"e","ë":"e","ę":"e","ě":"e","Ę":"e","Ě":"e",
         "ì":"i","í":"i","î":"i","ï":"i",
         "ł":"l","Ł":"l",
         "ñ":"n","ń":"n","ň":"n","Ń":"n","Ň":"n",
         "ò":"o","ó":"o","ô":"o","õ":"o","ö":"o","ø":"o","ő":"o","Ő":"o",
         "ř":"r","Ř":"r",
         "ś":"s","š":"s","Ś":"s","Š":"s","ß":"ss",
         "ù":"u","ú":"u","û":"u","ü":"u","ů":"u","Ů":"u","ű":"u","Ű":"u",
         "ť":"t","Ť":"t",
         "ý":"y","ÿ":"y",
         "ź":"z","ż":"z","ž":"z","Ź":"z","Ż":"z","Ž":"z",
         "а":"a","б":"b","в":"v","г":"g","ґ":"g","д":"d","е":"e","ё":"e","є":"e","ж":"zh","з":"z",
         "и":"i","і":"i","ї":"i","й":"i","к":"k","л":"l","м":"m","н":"n","о":"o","п":"p","р":"r",
         "с":"s","т":"t","у":"u","ў":"u","ф":"f","х":"h","ц":"c","ч":"ch","ш":"sh","щ":"sch","ъ":"",
         "ы":"y","ь":"","э":"e","ю":"yu","я":"ya"
      };
      
      private var _searchBox:SrvTextInput;
      
      private var _searchIcon:Sprite;

      // While the box is empty, the game's tooltip over the box and its magnifier, just above the
      // box: what the search takes, a row each (SEARCH_TIP: <key>_example and <key>, two columns),
      // with the bonus and kind words the items have (listSearchWords) under their rows.
      // Off the list once something is typed (showSearchTip).
      private var _searchTip:Sprite;

      private var _searchTipArea:ReasonsTip;

      private static const SEARCH_TIP:Array = ["st_srp_inventory_search_tip_bonus","st_srp_inventory_search_tip_level","st_srp_inventory_search_tip_faction","st_srp_inventory_search_tip_kind"];

      // the text typed, read once (searchQuery); null: no search
      private var _search:SearchQuery;
      
      // an item name as the search compares it ([text, its words' starts]), by the name
      private var _searchNames:Dictionary = new Dictionary();

      // The shop's "not owned" check box (makeOwnedToggle).
      private var _ownedToggle:CheckBoxShared;

      // The box is kept with the account (shop-owned-mark.md; the owner's of 2026-11-15: "if someone
      // clicked it once, after restarting, it should be saved"): srp's wire, the ranking request
      // (lobby.md 2.16.6). OWNED_FIRST asks for the account's choice, answered with one row at
      // OWNED_FIRST, `H1;1` ticked (anything else unticked); OWNED_FIRST + 1 + (1 ticked, 0 not)
      // keeps a click's, not answered.
      public static const OWNED_FIRST:int = 2096000000;

      private static const OWNED_TICKED:String = "H1;1";

      // A sign-in's ask, again every OWNED_ASK_MS until answered, OWNED_ASKS in all (an older srp
      // never answers: the box stays unticked).
      private static const OWNED_ASKS:int = 5;

      private static const OWNED_ASK_MS:int = 2000;

      // The box's choice: OWNED_ASKING while the account's kept one is asked (the box unticked),
      // OWNED_KNOWN once it came or the box was clicked (the box is the player's: a later answer is
      // ignored). _ownedAccount: whose box it is, null before the first sign-in.
      private static const OWNED_ASKING:int = 0;

      private static const OWNED_KNOWN:int = 1;

      private var _ownedState:int = OWNED_KNOWN;

      private var _ownedAccount:String = null;

      private var _ownedAsks:Timer;

      // The inventory's Sell duplicates button (makeSellDuplicates), and its tip holding it.
      private var _sellDuplicates:SrvButtonSkinned;

      private var _sellTip:ReasonsTip;

      // The lobby's inventory list (there is one), for the shop's tiles (owned).
      private static var me:InventoryList;

      public function InventoryList()
      {
         super();
         me = this;
         addEventListener(Event.ADDED_TO_STAGE,this.listenSearchKey);
         ItemNames.listener = this.applyNames;
         itemsTileList.addEventListener(Events.ITEM_RENAME,this.onItemRename);
         itemsTileList.addEventListener(ListEvent.ITEM_ROLL_OVER,this.newItemOver);
         itemsTileList.addEventListener(ListEvent.ITEM_ROLL_OUT,this.newItemOut);
         itemsTileList.addEventListener(ListEvent.ITEM_CLICK,this.onItemPress);
         sellersTabPage.addEventListener(MouseEvent.MOUSE_UP,this.checkReskin);
         optionControl.shopTab = this.shopTab;
         optionControl.setCheckBox(this.checkbox_all_traders);
         this._inventoryItemsDict = new Dictionary(true);
         label.mouseEnabled = false;
         LocalizationData.addTextField(label,"inventory_label");
      }
      
      override public function activate(value:Boolean, byUser:Boolean = true) : void
      {
         var subsystemName:String;
         trace("activate",name,value,byUser,"vis",visible);
         if(byUser)
         {
            subsystemName = this.isShop ? this.shopSubsystem.subsystem_name : subsystem_name;
            if(!visible && value)
            {
               trace("subsystem_activated",subsystemName);
               ExternalInterface.call("subsystem_activated",subsystemName);
            }
            else if(visible && !value)
            {
               trace("subsystem_deactivated",subsystemName);
               ExternalInterface.call("subsystem_deactivated",subsystemName);
            }
         }
         visible = value;
      }
      
      public function toggleShopMode(value:Boolean) : void
      {
         isShop = value;
         label.text = LocalizationData.getName(this.isShop ? "shop" : "inventory_label");
         if(this._ownedToggle != null)
         {
            this._ownedToggle.visible = value;
         }
         this.shopTab.selectedIndex = this.isShop ? ShopFilter.SHOP : ShopFilter.INVENTORY;
         this.itemControlPanel.toggleShop(value);
         if(this._ownedToggle != null)
         {
            this.placeOwnedToggle();
         }
         if(this._sellTip != null)
         {
            this._sellTip.visible = !value;
         }
      }
      
      override public function get width() : Number
      {
         return background.width;
      }
      
      override public function get height() : Number
      {
         return background.height;
      }
      
      override public function set width(value:Number) : void
      {
         super.width = value;
      }
      
      public function set item_control(value:*) : void
      {
         _item_control = value;
         this._item_control.addEventListener(Event.RESIZE,this.onCardResize);
         this._item_control.addEventListener(Events.SELL,this.onCardSell);
         this._item_control.addEventListener(Events.BUY,this.onCardBuy);
         this.itemControlPanel.setItemControl(this._item_control);
      }
      
      override public function set y(value:Number) : void
      {
         super.y = value;
         this.onCardResize();
      }
      
      public function set enableControls(value:Boolean) : void
      {
         itemsTileList.scrollBar.enabled = value;
      }
      
      override public function set visible(value:Boolean) : void
      {
         if(DeskMode.on)
         {
            super.visible = value;
            return;
         }
         if(visible && value == false)
         {
            // a closed list (switching Shop and Inventory too) opens again without the search
            this.clearSearch();
            dispatchEvent(new Event(Event.CLOSE));
         }
         var pp:MovieClip = parent["player_profile"];
         trace("II:visible",pp);
         super.visible = value;
         // the character menu (kits, paper doll) on the left in the shop too (owner 2026-10-22);
         // neither it nor the item card at the shooting range's desk (DeskMode: no account's door)
         pp.visible = value && !DeskMode.on;
         if(!this.isShop)
         {
            this._item_control.visible = value && !DeskMode.on;
            if(!this._activated)
            {
               _activated = true;
            }
            if(value == false && (pp.ammoContainer.btn_apply.enabled))
            {
            }
         }
      }
      
      // Whether the account owns an item of this dictionary id: any condition, a stack while it
      // holds any (the buy's "already purchased"; the shop's owned mark, shop-owned-mark.md).
      public function hasItem(dictId:int) : Boolean
      {
         if(this._inventoryItems == null)
         {
            return false;
         }
         for each(var item:Object in this._inventoryItems)
         {
            if(item.dictId == dictId && (!item.isStack || item.value > 0))
            {
               return true;
            }
         }
         return false;
      }

      // ItemRendererInv: the lobby's inventory's hasItem (the shop's owned mark).
      public static function owned(dictId:int) : Boolean
      {
         return me != null && me.hasItem(dictId);
      }
      
      public function selectItemDict(value:int, seller:int = Faction.ANY) : void
      {
         var l:int = (itemsTileList.dataProvider.length);
         for(var i:uint = 0; i < l; i++)
         {
            var itemData:ItemData;
            itemData = itemsTileList.dataProvider[i];
            if(itemData.dictId == value && (itemData.factionId == seller || seller == Faction.ANY))
            {
               itemsTileList.selectedIndex = i;
               return;
            }
         }
      }
      
      protected function onCardSell(e:Event) : void
      {
         var cardData:Object = this._item_control.getItemData();
         trace("onCardSell",cardData.id);
         var descrData:Object = _itemDescriptor.getItemDescription(cardData.dictId);
         _cardItem = {
            id:cardData.id,
            action:"sell",
            name:descrData.name
         };
      }
      
      protected function onCardBuy(e:Event) : void
      {
         var cardData:Object = this._item_control.getItemData();
         trace("onCardBuy",cardData.dictId);
         var itemsAtStart:int = 0;
         for(var i:uint = 0; i < this._inventoryItems.length; i++)
         {
            if(this._inventoryItems[i].dictId == cardData.dictId)
            {
               itemsAtStart++;
            }
         }
         _cardItem = {
            id:this._item_control.getItemData().dictId,
            action:"buy",
            itemsAtStart:itemsAtStart
         };
      }
      
      protected function onCardResize(e:Event = null) : void
      {
         if((this._item_control))
         {
         }
      }
      
      protected function size() : void
      {
         trace("szd",this.width,this.height,x,y,getBounds(parent));
         for(var i:int = 0; i < numChildren; i++)
         {
            var chd:*;
            chd = this.getChildAt(i);
            if((chd))
            {
               trace("chd",chd,chd.name,chd.x,chd.y,chd.width,chd.height,"|",chd.x + chd.width,chd.y + chd.height,chd.getBounds(this));
            }
         }
      }
      
      private function deleteDoubleItems(value:Array, seller:int, dict:Dictionary) : void
      {
         var tmpObject:Object = new Object();
         var doubleObject:Object = new Object();
         var tempItems:Array = new Array();
         for(var i:uint = 0; i < value.length; i++)
         {
            itemData = value[i];
            if(tmpObject[itemData.dictId] == true)
            {
               doubleObject[itemData.dictId] = true;
            }
            else
            {
               tmpObject[itemData.dictId] = true;
            }
         }
         for(i = 0; i < value.length; i++)
         {
            if(doubleObject[value[i].dictId] == true)
            {
               tempItems.push(value[i]);
               value.splice(i,1);
               i--;
            }
            else
            {
               dict[value[i].dictId] = value[i];
            }
         }
         var handledObject:Object = new Object();
         var itemData:ItemData;
         for(i = 0; i < tempItems.length; i++)
         {
            if((tempItems[i]) && ((seller != Faction.ANY && tempItems[i].seller == seller || seller == Faction.ANY && tempItems[i].canBuy == true)) && !handledObject[tempItems[i].dictId])
            {
               handledObject[tempItems[i].dictId] = true;
               value.push(tempItems[i]);
               dict[tempItems[i].dictId] = tempItems[i];
               tempItems.splice(i,1);
               i--;
            }
         }
         for(i = 0; i < tempItems.length; i++)
         {
            if((tempItems[i]) && !handledObject[tempItems[i].dictId])
            {
               handledObject[tempItems[i].dictId] = true;
               value.push(tempItems[i]);
               dict[tempItems[i].dictId] = tempItems[i];
               tempItems.splice(i,1);
               i--;
            }
         }
      }
      
      public function toggleUpgradeMode() : void
      {
         _allwayShowControlPanel = !this._allwayShowControlPanel;
         this.itemControlPanel.toggleModifiersButtons();
         if(this._allwayShowControlPanel && !this.itemControlPanel.visible)
         {
            this.onFilterShowed();
         }
      }
      
      public function sellItem(itemId:uint) : void
      {
         var itemData:ItemData = this._inventoryItemsDict[itemId];
         this.sellObject(itemData);
      }

      // The items Sell duplicates sells (the owner, 2026-11-14; docs/notes/sell-duplicates.md). Copies of
      // an item (one dictionary id) are kept to be combined until one of them has all its modifications
      // (rank ItemRank.MAX, its name gold: "gold means three modifiers"); then the others are spares
      // ("people who got golden gun no longer care about duplicates"). Keep copies of that rank,
      // items in a loadout, equipped attachments and their hosts, stacks and ammo.
      public function duplicates() : Array
      {
         var sold:Array = [];
         if(this._inventoryItems == null)
         {
            return sold;
         }
         var item:ItemData;
         var full:Object = {};
         for each(item in this._inventoryItems)
         {
            if(item.rank >= ItemRank.MAX)
            {
               full[item.dictId] = true;
            }
         }
         for each(item in this._inventoryItems)
         {
            if(full[item.dictId] && item.rank < ItemRank.MAX && !item.isStack && item.superCategory != SuperCategory.AMMO && !LocalPlayerProfile.inLoadout(item.itemId) && item.slotTarget == 0 && !item.hasUpgrades)
            {
               sold.push(item);
            }
         }
         return sold;
      }

      // The Sell duplicates button: one question, then a sale (`47 01`) of each, shown at once
      // and drawn once; the list is made again on Yes, from the inventory then.
      public function sellDuplicates() : void
      {
         if(DeskMode.on) return;
         var sold:Array = this.duplicates();
         if(sold.length == 0)
         {
            return;
         }
         var silver:uint = 0;
         for each(var item:ItemData in sold)
         {
            silver += uint(item.cost / ItemPrice.SELL_DIVISOR);
         }
         Message.showMessage("apply",{
            text:LocalizationData.format("st_srp_inventory_sell_duplicates_ask",sold.length),
            silver:silver,
            label_ok:LocalizationData.getName("sell"),
            onYes:this.onSellDuplicatesYes
         },true);
      }

      private function onSellDuplicatesYes(data:Object = null) : void
      {
         var sales:Array = [];
         for each(var item:ItemData in this.duplicates())
         {
            sales.push(LocalPlayerProfile.sale(item.itemId,1,uint(item.cost / ItemPrice.SELL_DIVISOR),false,0));
         }
         LocalPlayerProfile.sellAll(sales);
      }
      
      public function ignoreNextAttach(value:int) : void
      {
         _ignoreNextAttach = value;
      }
      
      public function onPlayerMoneyUpdate(e:Event = null) : void
      {
         if(mainTabBar.selectedIndex == InventoryTab.SHOP)
         {
            itemsTileList.invalidate(InvalidationType.ALL);
         }
      }
      
      public function setupShopItems(value:Array) : void
      {
         trace("IL::setupShopItems",sellersTabPage.selectedIndex);
         _shopItems = value;
         if(visible)
         {
         }
         else
         {
            _activated = false;
         }
         for(var i:uint = 0; i < value.length; i++)
         {
            item = value[i];
            if(item.category == ItemCategory.VOUCHERS)
            {
               if(PlayerInfo.getVoucherCount(item.type) == 0)
               {
                  PlayerInfo.setVoucherCount(item.dictId,0,item.type,0);
               }
            }
            this.fillModifiersDescription(item);
         }
         var supper:Array = optionControl.getSelectedIndexes();
         var filterOptions:Object = optionControl.getFilterOptions();
         var seller:int = sellersTabPage.selectedIndex != -1 ? (sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id) : Faction.NONE;
         var item:ItemData;
         this.ApplyInventoryFilter(supper,inventoryTabPage.selectedIndex,seller,filterOptions);
         this.listSearchWords();
      }
      
      public function lockControls(value:Boolean) : void
      {
         trace("lockControls::",value);
         _inventoryLocked = value;
         inventoryTabPage.mouseEnabled = !value;
         inventoryTabPage.mouseChildren = !value;
         btnClose.mouseEnabled = !value;
         this.checkbox_all_traders.mouseEnabled = !value;
         optionControl.mouseEnabled = !value;
         optionControl.mouseChildren = !value;
         this.itemControlPanel.mouseEnabled = !value;
         this.itemControlPanel.mouseChildren = !value;
         this.checkboxCompareItems.mouseEnabled = !value;
         this._item_control.checkButtonEnabled();
         this.updateSellDuplicates();
      }
      
      public function lock(elementId:uint, state:Boolean) : void
      {
         if(elementId == LobbyMenu.INVENTORY_ELEMNENT_ID)
         {
            _inventoryLocked = state;
         }
         else
         {
            _shopLocked = state;
         }
         this.handleLockedWindow();
      }
      
      public function getElelementLocked(elementId:uint) : Boolean
      {
         if(elementId == LobbyMenu.INVENTORY_ELEMNENT_ID)
         {
            return this._inventoryLocked;
         }
         return this._shopLocked;
      }
      
      private function handleLockedWindow() : void
      {
         if(this._shopLocked && this._activeItems == InventoryTab.SHOP || this._inventoryLocked && this._activeItems == InventoryTab.INVENTORY)
         {
            itemsTileList.enabled = false;
            itemsTileList.invalidateData();
            this._item_control.checkButtonEnabled();
         }
         else if(itemsTileList.enabled != true)
         {
            itemsTileList.enabled = true;
            itemsTileList.invalidateData();
            this._item_control.checkButtonEnabled();
         }
      }
      
      public function fillRewardItems(value:Array) : void
      {
      }
      
      public function createBaseItem(dictId:uint) : ItemData
      {
         var descrData:Object = _itemDescriptor.getItemDescription(dictId);
         var item_data:ItemData = new ItemData();
         var icons:IconContainer;
         var category:int = ItemFactory.getCategory(descrData.category);
         if(category == SuperCategory.EQUIPMENT)
         {
            icons = IconContainer.getInstance("equipment");
         }
         else if(category == SuperCategory.WEAPONS)
         {
            icons = IconContainer.getInstance("weapons");
         }
         else if(category == SuperCategory.UPGRADES)
         {
            if(descrData.category == ItemCategory.VOUCHERS || descrData.category == ItemCategory.GENERIC_MONEY || descrData.category == ItemCategory.PREMIUM_MONEY)
            {
               icons = IconContainer.getInstance("vouchers");
            }
            else if(descrData.category == ItemCategory.DECALS)
            {
               icons = IconContainer.getInstance("decals");
            }
            else
            {
               icons = ItemFactory.camouflageIcons(dictId);
            }
         }
         else
         {
            icons = IconContainer.getInstance("consumables");
         }
         if(descrData.icon_row == undefined)
         {
            descrData.icon_row = descrData.icon % icons.rows + 1;
            descrData.icon_column = int(descrData.icon / icons.rows) + 1;
            trace("create_icon",descrData.icon,descrData.icon_row,descrData.icon_column);
         }
         var iconRow:int = descrData.icon_row - 1;
         var iconColumn:int = descrData.icon_column - 1;
         item_data.iconId = iconColumn * icons.rows + iconRow;
         trace("IL_icon",item_data.iconId,icons.columns,"|",iconRow,iconColumn);
         if(descrData.double_handed == undefined)
         {
            descrData.double_handed = true;
         }
         item_data.matchMakingLevel = descrData.match_making_level;
         item_data.additionalSlots = descrData.additional_slots;
         item_data.type = descrData.voucher_type;
         item_data.superCategory = category;
         item_data.category = descrData.category;
         item_data.isWeapon = category == SuperCategory.WEAPONS;
         item_data.isStack = descrData.is_stack;
         item_data.oneHanded = !descrData.double_handed;
         item_data.name = descrData.name;
         item_data.stockName = descrData.name;
         item_data.dictId = dictId;
         if(descrData.modifiers == undefined)
         {
            descrData.modifiers = [];
         }
         item_data.modifiers = descrData.modifiers;
         item_data.modifiersDefault = descrData.modifiers;
         item_data.rank = descrData.rarity_level;
         item_data.fromBundle = item_data.rank > 0;
         var defModifersCount:uint = item_data.modifiersDefault.length;
         for(var i:uint = 0; i < defModifersCount; i++)
         {
            item_data.modifiersDefault[i].isDefault = true;
         }
         item_data.properties = descrData.item_properties;
         WeaponMovement.expose(item_data);
         if((descrData.descr))
         {
            item_data.itemDescription = descrData.descr;
         }
         item_data.cost = descrData.cost;
         item_data.itemLevel = descrData.level;
         if(descrData.camo_available == undefined)
         {
            descrData.camo_available = ItemDefaults.CAMO_AVAILABLE;
         }
         if(descrData.decal_available == undefined)
         {
            descrData.decal_available = ItemDefaults.DECAL_AVAILABLE;
         }
         item_data.sellers = descrData.sellers;
         item_data.icon = icons.getIcon(item_data.iconId);
         item_data.dragIcon = icons.getIcon(item_data.iconId);
         item_data.messIcon = icons.getIcon(item_data.iconId);
         item_data.camoAvailable = descrData.camo_available;
         item_data.decalAvailable = descrData.decal_available;
         if(descrData.upgrades_available == undefined)
         {
            descrData.upgrades_available = ItemDefaults.UPGRADES_AVAILABLE;
         }
         item_data.upgradesAvailable = descrData.upgrades_available;
         item_data.weight = descrData.weight;
         item_data.clipSize = descrData.clip_size;
         item_data.quickSlotItemSize = QuickSlotSize.of(descrData);
         item_data.clipsInBag = descrData.clips_in_bag;
         if(descrData.required_bags != undefined)
         {
            item_data.clipsInBag = 1 / descrData.required_bags;
         }
         var str:String = "";
         var ammoItems:Array;
         var ammoStr:String;
         var ammoL:uint;
         var j:uint;
         var descrName:String;
         if(item_data.isWeapon)
         {
            if(!descrData.ammo_text)
            {
               ammoItems = ItemFactory.getItemCombableItemNames(item_data.dictId);
               if((ammoItems))
               {
                  ammoStr = "";
                  ammoL = ammoItems.length;
                  item_data.ammoText = "";
                  for(j = 0; j < ammoL; j++)
                  {
                     descrName = _itemDescriptor.getItemDescription(ammoItems[j]).name;
                     if((descrName))
                     {
                        str += "   " + descrName + "\n";
                        item_data.ammoText += (j == 0 ? "" : ", ") + descrName;
                     }
                  }
               }
               descrData.ammo_text = item_data.ammoText;
            }
            else
            {
               item_data.ammoText = descrData.ammo_text;
            }
         }
         return item_data;
      }
      
      public function createItem(dictId:uint, seller:* = Faction.ANY) : ItemData
      {
         var seller_icons:IconContainer = IconContainer.getInstance("factionItemIcons");
         var descrData:Object = _itemDescriptor.getItemDescription(dictId);
         var item_data:ItemData = this.createBaseItem(dictId);
         var seller_icon:Icon;
         var factionId:int = seller;
         if((descrData) && (descrData.sellers))
         {
            if((descrData.sellers as Array).length == 1)
            {
               factionId = (descrData.sellers[0].faction_id);
            }
            else
            {
               factionId = Faction.ANY;
            }
         }
         if(factionId != Faction.ANY)
         {
            seller_icon = seller_icons.getIcon(factionId);
         }
         else
         {
            seller_icon = null;
         }
         item_data.sellerIcon = seller_icon;
         item_data.factionId = factionId;
         item_data.price = GangShop.getInstance().getItemPrice(dictId);
         trace("IL::create_item::",item_data.name,item_data.category,item_data.type,item_data.category == ItemCategory.VOUCHERS,descrData.descr);
         return item_data;
      }
      
      public function createItemData(value:Object) : ItemData
      {
         var item:ItemData = this.createItem(value.dictId,value.faction_id);
         item.value = value.condition_or_stack;
         this.updateItem(item,value);
         item.restamp();
         return item;
      }
      
      protected function updateItem(item:ItemData, value:Object) : void
      {
         if(value.double_handed != undefined)
         {
            item.oneHanded = !value.double_handed;
         }
         WeaponParts.update(item,value);
         if((value.cost))
         {
            item.cost = value.cost;
         }
         item.camoItem = value.camo_item;
         item.decalItem = value.decal_item;
         this.updateItemTipText(item);
         this.fillModifiersDescription(item);
      }
      
      protected function updateItemTipText(item:ItemData) : void
      {
         var lvlTip:String = item.superCategory != SuperCategory.UPGRADES ? Util.styledChar(LocalizationData.getName("equipment_level") + " - " + item.equipmentLevel.toString(),"gray") : "";
         var tipStr:String = "" + ((item.rank) ? Util.styledChar(LocalizationData.getName("modified") + "\n","green") : "") + ((item.ammoText) ? LocalizationData.getName("ammo") + ":\n" + item.ammoText : "") + ((lvlTip) ? Util.styledChar(" \n","small") + lvlTip : "");
         item.tipText = tipStr;
      }
      
      public function fillModifierDescription(modifier:Object) : void
      {
         var propDescription:Object;
         _propsDescriptor = PropertiesDescriptor.getPropertiesDescriptor("properties");
         var modificatorProps:Object = modifier.props;
         var modifierProp:Object;
         var propValue:Number;
         var propPostFix:String;
         var propPrefix:String;
         var style:String;
         var propHintTx:String;
         trace("modifier::",modificatorProps);
         modifier.textValue = "";
         for each(modifierProp in modificatorProps)
         {
            propValue = Number(modifierProp.prop_value);
            if(propValue != Number(modifierProp.prop_value))
            {
               propValue = Util.stringToNumber(modifierProp.prop_value);
            }
            propDescription = this._propsDescriptor.getPropertyDescription(modifierProp.prop_id);
            if((propDescription))
            {
               propPostFix = propDescription.modifier_type == ModifierType.ADD ? propDescription.postfix : "%";
               propPrefix = modifierProp.prop_value >= 0 ? "+" : "";
               style = ModificationRolls.style(propDescription,modifierProp.prop_id,ModificationRolls.value(modifierProp));
               propValue = propDescription.modifier_type == ModifierType.ADD ? modifierProp.prop_value : Util.percent(modifierProp.prop_value);
               propHintTx = propDescription.prop_name + ": " + Util.styledChar(propPrefix + Util.fixed(propValue,2) + ((propPostFix) ? propPostFix : ""),style);
               modifier.textValue += propHintTx + "\n";
            }
         }
      }
      
      public function fillModifiersDescription(value:ItemData) : void
      {
         _propsDescriptor = PropertiesDescriptor.getPropertiesDescriptor("properties");
         var modifiers:Array = value.modifiers;
         trace("fillModifiersDescription::",value.name,value.itemId,modifiers);
         if(!modifiers)
         {
            return;
         }
         var hintText:String = "";
         var props:Object = new Object();
         var originName:String = value.name;
         var propDescription:Object;
         var propPostFix:String;
         var propPrefix:String;
         var style:String;
         for(var i:uint = 0; i < modifiers.length; i++)
         {
            var modificatorProps:Object;
            var modifierProp:Object;
            var propValue:Number;
            var propHintTx:String;
            var propHint:String;
            modificatorProps = modifiers[i].props;
            trace("modifier::",hintText,modificatorProps);
            modifiers[i].textValue = "";
            for each(modifierProp in modificatorProps)
            {
               if(props[modifierProp.prop_id] == undefined)
               {
                  trace("addPropValue::",modifierProp.prop_id,modifierProp.prop_value);
                  props[modifierProp.prop_id] = {
                     prop_id:modifierProp.prop_id,
                     prop_value:0,
                     modifier:modifiers[i]
                  };
               }
               propValue = Number(modifierProp.prop_value);
               if(propValue != Number(modifierProp.prop_value))
               {
                  propValue = Util.stringToNumber(modifierProp.prop_value);
               }
               props[modifierProp.prop_id].prop_value += propValue;
               propDescription = this._propsDescriptor.getPropertyDescription(modifierProp.prop_id);
               if((propDescription))
               {
                  propPostFix = propDescription.modifier_type == ModifierType.ADD ? propDescription.postfix : "%";
                  propPrefix = modifierProp.prop_value >= 0 ? "+" : "";
                  style = ModificationRolls.styleOn(value,propDescription,modifierProp.prop_id,ModificationRolls.value(modifierProp));
                  propValue = propDescription.modifier_type == ModifierType.ADD ? modifierProp.prop_value : Util.percent(modifierProp.prop_value);
                  propHintTx = propDescription.prop_name + ": " + Util.styledChar(propPrefix + Util.fixed(propValue,2) + ((propPostFix) ? propPostFix : ""),style);
                  modifiers[i].textValue += propHintTx + "\n";
               }
            }
         }
         for each(modifierProp in props)
         {
            propDescription = this._propsDescriptor.getPropertyDescription(modifierProp.prop_id);
            if((propDescription))
            {
               if(propDescription.postfix == undefined)
               {
                  propDescription.postfix = "";
               }
               propPostFix = propDescription.modifier_type == ModifierType.ADD ? propDescription.postfix : "%";
               propPrefix = modifierProp.prop_value >= 0 ? "+" : "";
               if(propDescription.modifier_type == undefined)
               {
                  propDescription.modifier_type = ModifierType.INVALID;
                  propDescription.modifier_type = modifierProp.modifier_type;
               }
               propValue = propDescription.modifier_type == ModifierType.ADD ? modifierProp.prop_value : Util.percent(modifierProp.prop_value);
               style = ModificationRolls.styleOn(value,propDescription,modifierProp.prop_id,ModificationRolls.value(modifierProp));
               propHint = propDescription.prop_name + ": " + Util.styledChar(propPrefix + Util.fixed(propValue,2) + propPostFix,style);
               if(!modifierProp.modifier.textValue)
               {
                  modifierProp.modifier.textValue = propHint;
               }
               hintText += propHint + "\n";
            }
         }
         value.modifiersDescription = hintText;
      }
      
      public function forEachAmmo(value:Function) : void
      {
         var items:uint = this._ammoItems.length;
         trace("IL:forEachAmmo::",items);
         for(var i:uint = 0; i < items; i++)
         {
            if((value(this._ammoItems[i])))
            {
               break;
            }
         }
      }
      
      public function addFakeItems(value:Array) : void
      {
         return;
         return;
      }
      
      private function getItemRank(value:Array) : int
      {
         var rank:uint = 0;
         if(!value)
         {
            return rank;
         }
         var l:uint = value.length;
         for(var i:uint = 0; i < l; i++)
         {
            var modifier:Object;
            modifier = value[i];
            if(!modifier.state)
            {
               rank++;
            }
         }
         return rank;
      }
      
      public function updateInventoryItem(itemData:Object) : void
      {
         var item:ItemData = this.getInventoryItem(itemData.id);
         var listed:String = item != null ? listKey(item) : "";
         var words:String = item != null ? bonusKey(item) : "";
         // changed by this entry alone: the next whole inventory brings it up to date again
         delete this._entries[itemData.id];
         if(item != null)
         {
            item.restamp();
         }
         trace("updateInventoryItem::",item,this._ignoreNextAttach,(item) ? item.name : "no_item",itemData.id,itemData.upgrades,"cond::",itemData.condition_or_stack,"modifiers::",itemData.modifiers,"attached::",itemData.is_attached_to,itemData.equipped);
         if(!itemData)
         {
            throw Error("cannotFindItemToUpdate " + itemData + " with id " + ((itemData) ? itemData.id : "null"));
         }
         item.value = itemData.condition_or_stack;
         WeaponParts.update(item,itemData);
         if(itemData.double_handed != undefined)
         {
            item.oneHanded = !itemData.double_handed;
         }
         if(item.isWeapon)
         {
            if(!item.ammoText)
            {
               str = "";
               ammoItems = ItemFactory.getItemCombableItemNames(item.dictId);
               if((ammoItems))
               {
                  ammoL = ammoItems.length;
                  for(j = 0; j < ammoL; j++)
                  {
                     descrName = _itemDescriptor.getItemDescription(ammoItems[j]).name;
                     if((descrName))
                     {
                        str += "   " + descrName + "\n";
                     }
                  }
               }
               item.ammoText = str;
            }
         }
         this.updateItemTipText(item);
         if(item.category == ItemCategory.VOUCHERS)
         {
            PlayerInfo.setVoucherCount(item.dictId,item.value,item.type,item.itemId);
         }
         if(itemData.is_attached_to != undefined)
         {
            if(this._ignoreNextAttach == item.itemId && itemData.is_attached_to == 0)
            {
               trace("ignoredAtZero");
               _ignoreNextAttach = 0;
            }
            else
            {
               item.equipped = itemData.is_attached_to;
               item.slotTarget = itemData.is_attached_to;
            }
         }
         // No repair (the owner, 2026-11-08): an item is never locked by one.
         item.enabled = true;
         if(itemData.equipped != undefined)
         {
            item.equipped = itemData.equipped;
         }
         if(itemData.upgrades == undefined)
         {
            itemData.upgrades = [{id:9003}];
         }
         item.upgrades = itemData.upgrades;
         if(itemData.srp_second_item != undefined)
         {
            item.secondSightItem = uint(itemData.srp_second_item);
         }
         if(itemData.srp_reticle != undefined)
         {
            item.reticle = ReticleChoice.parse(itemData.srp_reticle);
            this.refreshReticle();
         }
         if((item.upgrades))
         {
            l = (item.upgrades.length);
            for(i = 0; i < l; i++)
            {
               trace("updateItem::upgrades",item.upgrades[i].id);
            }
         }
         this.fillModifiersDescription(item);
         if(mainTabBar.selectedIndex == InventoryTab.INVENTORY)
         {
            // The list made again only when this item's place in it can differ: what it is sorted
            // and filtered by changed, or a search, the craft's donors or a list of given items
            // picks what it shows. Else its tile is drawn again (lobby-prediction.md).
            if(listKey(item) != listed || this._search != null || this._filterItems != null || this._filterDictId != -1)
            {
               supper = optionControl.getSelectedIndexes();
               filterOptions = optionControl.getFilterOptions();
               this.ApplyInventoryFilter(supper,inventoryTabPage.selectedIndex,sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id,filterOptions);
            }
            else
            {
               itemsTileList.invalidate(InvalidationType.ALL);
            }
            dispatchEvent(new Event(Event.CHANGE));
         }
         // the search's words are the inventory's and the shop's: made again when this item's
         // bonuses are other ones; the duplicates are the inventory's
         if(bonusKey(item) != words)
         {
            this.listSearchWords();
         }
         this.updateSellDuplicates();
         var pp:ILocalPlayerProfile = parent["player_profile"];
         var str:String;
         var ammoItems:Array;
         var ammoL:uint;
         var j:uint;
         var descrName:String;
         var l:int;
         var i:int;
         var supper:Array;
         var filterOptions:Object;
         pp.refillItem(itemData.id);
         trace("itemUpdated");
      }
      
      public function getBundleData(value:int) : Object
      {
         var l:uint = this._bundleItems.length;
         for(var i:uint = 0; i < l; i++)
         {
            var itemData:Object;
            itemData = this._bundleItems[i];
            if(itemData.itemId == value)
            {
               return itemData;
            }
         }
         return null;
      }
      
      public function setupBundleData(p:Array) : void
      {
         _bundleItems = p;
         var l:uint = this._bundleItems.length;
         var iconsContainer:IconContainer = IconContainer.getInstance("bundles");
         var sellerIcons:IconContainer = IconContainer.getInstance("factionItemIcons");
         for(var i:uint = 0; i < l; i++)
         {
            itemData = this._bundleItems[i];
            item = new ItemData();
            if(itemData.icon_row == undefined)
            {
               itemData.icon_row = itemData.bundle_icon % iconsContainer.rows + 1;
               itemData.icon_column = int(itemData.bundle_icon / iconsContainer.rows) + 1;
               trace("fill_bundle_icon",itemData.bundle_icon,"->",itemData.icon_row,itemData.icon_column);
            }
            iconRow = itemData.icon_row - 1;
            iconColumn = itemData.icon_column - 1;
            item.iconId = iconColumn * iconsContainer.rows + iconRow;
            item.icon = iconsContainer.getIcon(item.iconId);
            trace("setupBundleData",iconRow,iconColumn,item.iconId,iconsContainer.rows,"|",itemData.icon_row,itemData.icon_column,itemData.bundle_icon);
            item.modifiers = [];
            item.isStack = false;
            item.dragIcon = item.icon.clone();
            item.messIcon = item.icon.clone();
            item.name = itemData.bundle_name;
            item.itemId = itemData.bundle_id;
            item.dictId = itemData.bundle_id;
            item.itemDescription = itemData.bundle_descr;
            item.properties = itemData.bundle_properties;
            item.cost = itemData.cost;
            item.price = itemData.cost;
            item.sellerIcon = sellerIcons.getIcon(0);
            item.factionId = Faction.NONE;
            item.canBuy = true;
            item.descriptor = ItemPlace.BUNDLE;
            item.category = ItemCategory.BUNDLE;
            item.fromBundle = true;
            if(!itemData.bundle_items)
            {
               itemData.bundle_items = [];
            }
            bundleItems = itemData.bundle_items;
            for(j = 0; j < bundleItems.length; j++)
            {
               newItem = this.createItem(bundleItems[j].dict_id);
               newItem.dragEnabled = false;
               newItem.descriptor = ItemPlace.NONE;
               newItem.canBuy = true;
               newItem.modifiers = newItem.modifiersDefault;
               newItem.upgrades = [];
               newItem.sellerIcon = sellerIcons.getIcon(0);
               newItem.value = newItem.isStack ? (bundleItems[j].amount) : ItemCondition.FULL;
               this.fillModifiersDescription(newItem);
               bundleItems[j] = newItem;
            }
            item.content = bundleItems;
            this._bundleItems[i] = item;
         }
         var supper:Array = optionControl.getSelectedIndexes();
         var filterOptions:Object = optionControl.getFilterOptions();
         var seller:int = sellersTabPage.selectedIndex != -1 ? sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id : Faction.NONE;
         var itemData:Object;
         var item:ItemData;
         var iconRow:int;
         var iconColumn:int;
         var bundleItems:Array;
         var j:uint;
         var newItem:ItemData;
         this.ApplyInventoryFilter(supper,inventoryTabPage.selectedIndex,seller,filterOptions);
      }
      
      [Event(name="change",type="flash.events.Event")]
      public function setupInventoryData(p:Array) : void
      {
         trace("setupInventoryData",p.length);
         _inventoryItems = p;
         _reticleOffers = {};
         PlayerInfo.setVoucherCount(PlayerInfo.getVoucherDictId(VoucherType.DROP_CARD),0,VoucherType.DROP_CARD,0);
         this.addFakeItems(this._inventoryItems);
         if((this._ammoItems))
         {
            this._ammoItems.length = 0;
         }
         _ammoItems = new Array();
         var tempDictionary:Dictionary = new Dictionary(true);
         var entries:Object = {};
         var foundSold:Boolean = false;
         var l:uint = this._inventoryItems.length;
         for(var i:uint = 0; i < l; i++)
         {
            itemData = this._inventoryItems[i];
            itemId = (itemData.id);
            // An item whose form was switched (the Keeper's visor, docs/notes/visor-switch.md) keeps
            // its id under another dict id: it is made anew, as another item would be.
            created = this._inventoryItemsDict[itemId] != null && int(ItemData(this._inventoryItemsDict[itemId]).dictId) == int(itemData.dictId);
            if(!created)
            {
               item = this.createItemData(itemData);
               item.itemId = itemId;
               this._inventoryItemsDict[itemId] = item;
            }
            else
            {
               item = this.getInventoryItem(itemId);
               // An item whose entry is the one it was drawn from keeps its texts: a whole
               // inventory comes after an action that changed one item (or none).
               if(!Guesses.same(itemData,this._entries[itemId]))
               {
                  this.updateItem(item,itemData);
                  item.restamp();
               }
            }
            entries[itemId] = itemData;
            item.descriptor = ItemPlace.INVENTORY;
            item.modifierUpgraded = itemData.rerolled_modifier;
            item.value = itemData.condition_or_stack;
            item.equipped = itemData.is_attached_to;
            item.slotTarget = itemData.is_attached_to;
            trace("IV:addItem::",item.name,"| icon:id",item.iconId,item.dictId,itemData.is_attached_to,item.itemId,item.rank,"category::",item.category,"vcat",ItemCategory.VOUCHERS,"cost::",item.cost,itemData.cost,item.icon,item.sellerIcon,item.messIcon);
            item.enabled = true;
            if(item.category == ItemCategory.VOUCHERS)
            {
               PlayerInfo.setVoucherCount(item.dictId,item.value,item.type,item.itemId);
            }
            else if(item.isStack && item.superCategory == SuperCategory.AMMO)
            {
               this._ammoItems.push(item);
            }
            tempDictionary[itemId] = item;
            if(itemData.equipped != undefined)
            {
               item.equipped = itemData.equipped;
            }
            item.upgrades = itemData.upgrades;
            item.name = ownName(item);
            item.secondSightItem = uint(itemData.srp_second_item);
            // the exe gives a collimator scope its reticle (srp_reticle) with every inventory
            item.reticle = ReticleChoice.parse(itemData.srp_reticle);
            if(itemData.srp_reticle_offers is Array)
            {
               for each(var offer:Object in itemData.srp_reticle_offers)
               {
                  _reticleOffers[uint(offer.dictId)] = ReticleChoice.parse(offer);
               }
            }
            this._inventoryItems[i] = item;
            trace("ItemCreated::",item.itemId);
            if((this._cardItem))
            {
               trace("_cardItem.action",this._cardItem.action,this._cardItem.id," == ",this._inventoryItems[i].id);
               if(this._cardItem.action == "buy" && this._cardItem.id == this._inventoryItems[i].dictId)
               {
                  if(this._cardItem.itemsAtStart == 0)
                  {
                     parent["add_notification"]({label:LocalizationData.getName("bought") + " " + this._inventoryItems[i].name});
                     _cardItem = null;
                  }
                  else
                  {
                     this._cardItem.itemsAtStart -= 1;
                  }
               }
               else if(this._cardItem.action == "sell" && this._cardItem.id == this._inventoryItems[i].id)
               {
                  foundSold = true;
               }
            }
         }
         if((!foundSold) && (this._cardItem) && this._cardItem.action == "sell")
         {
            Message.showMessage("ok",LocalizationData.getName("sold") + " " + this._cardItem.name);
         }
         _cardItem = null;
         _inventoryItemsDict = tempDictionary;
         this.refreshReticle();
         _entries = entries;
         var pp:ILocalPlayerProfile = parent["player_profile"];
         pp.handleUnresolvedItems();
         pp.fillEquippedItems();
         var supper:Array = optionControl.getSelectedIndexes();
         var filterOptions:Object = optionControl.getFilterOptions();
         var itemData:Object;
         var item:ItemData;
         var itemId:int;
         var created:Boolean;
         var victory_screen:*;
         this.ApplyInventoryFilter(supper,inventoryTabPage.selectedIndex,sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id,filterOptions);
         dispatchEvent(new Event(Event.CHANGE));
         this.listSearchWords();
         this.updateSellDuplicates();
         if((parent))
         {
            victory_screen = parent["victory_screen"];
            if((victory_screen) && (victory_screen.visible))
            {
               victory_screen.updateVoucherCount();
            }
         }
      }
      
      override public function forEachItem(value:Function) : void
      {
         var items:uint = this._inventoryItems.length;
         for(var i:uint = 0; i < items; i++)
         {
            if((value(this._inventoryItems[i])))
            {
               break;
            }
         }
      }
      
      override public function fillSellers(sellers:Array) : void
      {
         trace("fillSellersFromGangShop::",sellers);
         var factions:Array = sellers.concat();
         for(var i:int = 0; i < factions.length; i++)
         {
            factions[i].icon = factions[i].faction_id + 2;
         }
         factions.length = Math.min(Faction.TRADING_FACTIONS,factions.length);
         factions.unshift({
            icon:2,
            faction_id:Faction.NONE,
            name:LocalizationData.getName("non_faction_items")
         });
         sellersTabPage.dataProvider = new DataProvider(factions);
         sellersTabPage.invalidate(InvalidationType.ALL);
         sellersTabPage.buttonWidth = 98;
         sellersTabPage.width = factions.length * sellersTabPage.buttonWidth + 30;
         if(sellersTabPage.selectedIndex != -1)
         {
            // With the filter's options, as every other caller: without them the filter read
            // a null `options` (#1009 at a sign-in's texts with a seller's tab chosen).
            this.ApplyInventoryFilter(optionControl.getSelectedIndexes(),inventoryTabPage.selectedIndex,sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id,optionControl.getFilterOptions());
         }
         this.listSearchWords();
      }
      
      public function tryAutoFill(value:ItemData) : void
      {
         var paperDoll:ILocalPaperDoll = parent["player_profile"].profileItems;
         var pp:ILocalPlayerProfile = parent["player_profile"];
         paperDoll.selectAgeements(value.category,value.dictId,value.oneHanded,false,value.itemId);
         var trgSlt:int = paperDoll.getSlot(value);
         var _relocateArray:Array;
         var _obj:Object;
         var icon:Sprite;
         paperDoll.deselectAgeements();
         trace("tryAutoFill::",trgSlt);
         if(trgSlt != -1)
         {
            if(!value.isStack)
            {
               if(value.enabled)
               {
                  _relocateArray = [Relocation.move(pp.profileId,value.itemId,value.dictId,ItemPlace.INVENTORY,trgSlt,1)];
                  pp.relocate(_relocateArray);
               }
            }
            else
            {
               _obj = new Object();
               _obj.count = value.value;
               _obj.profile = pp.profileId;
               _obj.id = value.itemId;
               _obj.dict_id = value.dictId;
               _obj.sourceSlot = ItemPlace.INVENTORY;
               _obj.targetSlot = trgSlt;
               _obj.name = value.name;
               _obj.onOK = pp._relocateFunction;
               _obj.is_stack = value.isStack;
               _obj.weight = value.weight;
               _obj.clip_size = value.clipSize;
               icon = value.messIcon;
               _obj.icon = icon;
               Message.showMessage("askr",_obj,true);
            }
         }
      }
      
      public function get_ammo_share() : IAmmoShare
      {
         return null;
      }
      
      public function registerRelocateItem(value:Object) : void
      {
         this._newItemsInfo.push(value);
         for(var i:uint = 0; i < this._inventoryItems.length; i++)
         {
            if(this._inventoryItems[i].dictId == value.uid)
            {
               this._oldItems.push(this._inventoryItems[i].id);
            }
         }
      }
      
      public function scrollToCategory(value:int) : void
      {
         var dataProvider:DataProvider = itemsTileList.dataProvider as DataProvider;
         var l:int = dataProvider.length;
         trace("scrollToCategory::",value,"in",l,"items.");
         for(var i:uint = 0; i < l; i++)
         {
            var itemData:Object;
            itemData = dataProvider[i];
            if((itemData) && itemData.category == value)
            {
               trace("newSL::",i,int(i / itemsTileList.columnCount) * 20);
               itemsTileList.scrollBar.position = int(i / itemsTileList.columnCount) * 20;
               return;
            }
         }
      }
      
      public function selectCategory(value:Array, deselect:Boolean = false, lock:Boolean = false) : void
      {
         trace("selectCategoty:: " + String(value));
         if(!value || this.ignoreSelection)
         {
            return;
         }
         if(!deselect)
         {
            mainTabBar.selectedIndex = InventoryTab.INVENTORY;
         }
         var providers:uint = optionControl.filterList.getDataProviderCount();
         var selectCount:uint = value.length;
         for(var j:uint = 0; j < providers; j++)
         {
            var dataProvider:DataProvider;
            var pLength:uint;
            var i:uint;
            var k:uint;
            var fin:Array;
            var g:uint;
            var h:uint;
            dataProvider = optionControl.filterList.getDataProvider(j);
            pLength = dataProvider.length;
            for(i = 0; i < pLength; i++)
            {
               for(k = 0; k < selectCount; k++)
               {
                  if(dataProvider[i].sucat == value[k])
                  {
                     trace("foundCategoryAtProvider",j);
                     if(deselect)
                     {
                        itemsTileList.selectedIndex = -1;
                     }
                     optionControl.checkbox_all_traders.selected = true;
                     inventoryTabPage.selectedIndex = j + 1;
                     optionControl.filterList.setDataProvider(j);
                     optionControl.filterList.deselectAll();
                     fin = [];
                     for(g = 0; g < pLength; g++)
                     {
                        for(h = 0; h < selectCount; h++)
                        {
                           if(dataProvider[g].sucat == value[h])
                           {
                              fin.push(g);
                           }
                        }
                     }
                     if(lock == false)
                     {
                        optionControl.filterList.selectPart(fin,j);
                     }
                     else
                     {
                        optionControl.filterList.focusPart(fin,j);
                     }
                     optionControl.show();
                     this.onFilterShowed();
                     return;
                  }
               }
            }
         }
      }
      
      public function getItemData(dictId:uint) : Object
      {
         var descrData:Object = _itemDescriptor.getItemDescription(dictId);
         return descrData;
      }
      
      // An item of this dictionary id the lists show: the account's own (the first), else the
      // shop's entry; null for none (the shooting range's desk: a build's weapon and modules).
      public function listedByDictId(dictId:uint) : ItemData
      {
         var owned:ItemData = this.getItemDataByDictId(dictId);
         if(owned != null)
         {
            return owned;
         }
         for each(var item:ItemData in this._shopItems != null ? this._shopItems : [])
         {
            if(item != null && uint(item.dictId) == dictId)
            {
               return item;
            }
         }
         return null;
      }

      // Borrow this very window for the range. Keep its three-column list, scroll bar, weapon
      // filters, search field and title frame. Return everything to the lobby on every exit.
      // The scale is read and set as the display object's own (actualScaleX, setActualScale): a
      // component's scaleX is its width over the width it was made with, its rows' too, so that
      // number set again is another scale, a bigger one after every visit to the desk.
      public function showDesk() : Function
      {
         var oldX:Number = x, oldY:Number = y, sx:Number = actualScaleX, sy:Number = actualScaleY;
         var title:String = label.text;
         var provider:DataProvider = itemsTileList.dataProvider as DataProvider;
         var selection:int = itemsTileList.selectedIndex;
         var scroll:Number = scrollBar.position;
         var search:String = this._searchBox.text;
         var previous:int = inventoryTabPage.selectedIndex;
         var priorFilters:uint = previous > 0 ? previous - 1 : NO_FILTERS;
         var fields:Array = [background,label,btnClose,optionControl,itemsTileList,scrollBar,this._searchBox,this._searchIcon,this._searchTip];
         var before:Array = [];
         for(var i:int = 0; i < numChildren; i++)
         {
            var c:DisplayObject = getChildAt(i);
            before.push({child:c,oldY:c.y,shown:c.visible});
            c.visible = fields.indexOf(c) >= 0;
         }
         var oldHeight:Number = background.height;
         // Move the gun-type strip directly under the title. Keep the native row heights.
         var up:Number = optionControl.y - sellersTabPage.y;
         for each(var row:DisplayObject in [optionControl,itemsTileList,scrollBar,this._searchBox,this._searchIcon,this._searchTip])
         {
            row.y -= up;
         }
         background.height = this._searchBox.y + this._searchBox.height + 12;
         var scale:Number = Math.min(1,(MainScene.stageHeight - 36) / background.height,MainScene.stageWidth / 1490);
         setActualScale(scale,scale);
         x = Math.round(MainScene.stageWidth - background.width * scale - 40);
         y = Math.round((MainScene.stageHeight - background.height * scale) / 2);
         visible = true;
         optionControl.filterList.setDataProvider(WEAPON_FILTERS);
         var kinds:Array = optionControl.filterList.getSelectedPositions();
         optionControl.filterList.selectPart([],WEAPON_FILTERS);
         this.deskSearch = "";
         var list:InventoryList = this;
         return function():void
         {
            list.visible = false;
            list.optionControl.filterList.selectPart(kinds,WEAPON_FILTERS);
            list.optionControl.filterList.setDataProvider(priorFilters);
            list._searchBox.text = search;
            list._search = list.searchQuery(search);
            list.showSearchTip();
            list.itemsTileList.dataProvider = provider;
            list.itemsTileList.selectedIndex = selection;
            list.itemsTileList.validateNow();
            list.scrollBar.position = scroll;
            for each(var saved:Object in before)
            {
               saved.child.y = saved.oldY;
               saved.child.visible = saved.shown;
            }
            list.background.height = oldHeight;
            list.label.text = title;
            list.setActualScale(sx,sy);
            list.x = oldX;
            list.y = oldY;
         };
      }

      public function get deskSearch() : String
      {
         return this._searchBox.text;
      }

      public function set deskSearch(text:String) : void
      {
         this._searchBox.text = text;
         this._search = this.searchQuery(text);
         this.showSearchTip();
         this.deskRows();
         scrollBar.position = 0;
      }

      // The lobby's order and search, one entry per kind, preferring an owned copy's fittings.
      // No seller, ownership or account level limits what can be tried.
      public function deskRows() : void
      {
         var fitting:Boolean = DeskMode.fitting;
         label.text = LocalizationData.getName(fitting ? "scope_window_title" : "st_srp_desk_choose");
         optionControl.visible = !fitting;
         var kinds:Array = optionControl.getSelectedIndexes();
         var seen:Object = {};
         var out:Array = [];
         for each(var list:Array in [this._inventoryItems,this._shopItems])
         {
            for each(var item:ItemData in list)
            {
               if(item == null || seen[item.dictId]) continue;
               if(fitting)
               {
                  if(!UpgradeWindow.sandboxLists(item) || UpgradeWindow.greyed(item)) continue;
               }
               else if(!RangeEntry.offered(item) || kinds.length && kinds.indexOf(int(item.category)) < 0)
               {
                  continue;
               }
               seen[item.dictId] = true;
               out.push(item);
            }
         }
         DeskMode.point(null);
         itemsTileList.selectedIndex = -1;
         itemsTileList.dataProvider = new DataProvider(this.searchItems(out.sortOn(LIST_ORDER,Array.NUMERIC)));
         itemsTileList.validateNow();
      }

      override public function closeWindow(event:Event = null) : void
      {
         if(DeskMode.on) DeskMode.end(true);
         else super.closeWindow(event);
      }

      public function getItemDataByDictId(dictId:uint) : ItemData
      {
         for(var i:uint = 0; i < this._inventoryItems.length; i++)
         {
            if(this._inventoryItems[i].dictId == dictId)
            {
               return this._inventoryItems[i];
            }
         }
         return null;
      }
      
      // An owned item's name as shown: the account's own for a weapon or armour it renamed, else
      // the dictionary's (item-names.md).
      private static function ownName(item:ItemData) : String
      {
         if(item.stockName == null)
         {
            return item.name;
         }
         var custom:String = ItemNames.renamable(item) ? ItemNames.shown(item.itemId) : null;
         return custom != null ? custom : item.stockName;
      }

      // ItemNames.listener: the items whose shown name changed take it, in the list, the kits and
      // the search.
      public function applyNames(ids:Array) : void
      {
         var renamed:Array = [];
         for each(var id:int in ids)
         {
            var item:ItemData = this._inventoryItemsDict[id] as ItemData;
            if(item != null && item.name != ownName(item))
            {
               item.name = ownName(item);
               renamed.push(id);
            }
         }
         if(renamed.length == 0)
         {
            return;
         }
         if(mainTabBar.selectedIndex == InventoryTab.INVENTORY && (this._search != null || this._filterItems != null || this._filterDictId != -1))
         {
            this.ApplyInventoryFilter(optionControl.getSelectedIndexes(),inventoryTabPage.selectedIndex,sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id,optionControl.getFilterOptions());
         }
         else
         {
            itemsTileList.invalidate(InvalidationType.ALL);
         }
         var pp:ILocalPlayerProfile = parent == null ? null : parent["player_profile"] as ILocalPlayerProfile;
         for each(id in renamed)
         {
            if(pp != null)
            {
               pp.refillItem(id);
            }
         }
      }

      // A tile's rename icon (InventoryItem): the profiles' rename window for the item, its name
      // shown at Accept (ItemNames.rename). Empty is the stock name again, once it has one of its own.
      private function onItemRename(e:Event) : void
      {
         if(DeskMode.on) return;
         var item:ItemData = e.target is InventoryItem ? (e.target as InventoryItem).data as ItemData : null;
         if(!ItemNames.renamable(item) || item.itemId == 0)
         {
            return;
         }
         var id:int = item.itemId;
         var custom:String = ItemNames.shown(id);
         Message.showMessage("rename",{
            windowLabel:LocalizationData.getName("change"),
            acceptLabel:LocalizationData.getName("ok"),
            cancelLabel:LocalizationData.getName("cancel"),
            defaultText:item.stockName,
            currentName:custom == null ? "" : custom,
            allowEmpty:custom != null,
            accept:function(text:String):void
            {
               ItemNames.rename(id,text);
            }
         });
      }

      public function getInventoryItem(itemId:uint) : ItemData
      {
         if(this._inventoryItemsDict[itemId] == null)
         {
            stackTrace("Wrong itemId " + itemId);
         }
         return this._inventoryItemsDict[itemId];
      }
      
      // The first item of the inventory of a dictionary id whose item id is not in `except`, or null
      // (the weapon kit names its attachments by dictionary id: UpgradeWindow.kitUpgrades).
      public function getInventoryItemOf(dictId:int, except:Array = null) : ItemData
      {
         var item:ItemData = null;
         var found:ItemData = null;
         for each(item in this._inventoryItemsDict)
         {
            if(Boolean(item) && int(item.dictId) == dictId && !(Boolean(except) && except.indexOf(uint(item.itemId)) != -1) && (found == null || item.itemId < found.itemId))
            {
               found = item;
            }
         }
         return found;
      }

      // The dictionary ids of the weapons in the chosen kit's two weapon slots.
      public function kitWeaponDicts() : Array
      {
         var ids:Array = [];
         var pp:ILocalPlayerProfile = parent != null ? parent["player_profile"] as ILocalPlayerProfile : null;
         if(pp == null || pp.paperDoll == null)
         {
            return ids;
         }
         for each(var slot:int in [ProfileSlot.WEAPON_1,ProfileSlot.WEAPON_2])
         {
            var weapon:ItemData = pp.paperDoll.getSlotAt(slot) != null ? pp.paperDoll.getSlotAt(slot).data as ItemData : null;
            if(weapon != null)
            {
               ids.push(weapon.dictId);
            }
         }
         return ids;
      }

      public function getItemCount(dictId:uint) : uint
      {
         for(var i:uint = 0; i < this._inventoryItems.length; i++)
         {
            if(this._inventoryItems[i].dictId == dictId)
            {
               return this._inventoryItems[i].value;
            }
         }
         return 0;
      }
      
      public function getItemRenderer(value:int = 0) : DisplayObject
      {
         var dataProvider:DataProvider = itemsTileList.dataProvider as DataProvider;
         var l:int = (dataProvider.length);
         var renderer:*;
         var position:Number = itemsTileList.getActualScrollPosition();
         var totalRenderers:int = itemsTileList.rowCount * itemsTileList.columnCount;
         trace("IL:getItemRenderer::",value,"r:",totalRenderers,position);
         for(var i:uint = 0; i < totalRenderers; i++)
         {
            var itemData:Object;
            renderer = itemsTileList.getRendererAt(i,position);
            trace("getRendererAt",i,position,renderer);
            if(!renderer)
            {
               continue;
            }
            itemData = renderer.data;
            if((itemData))
            {
               trace("getRendererDict",itemData.name,itemData.dictId,value);
            }
            if((itemData) && itemData.dictId == value)
            {
               return renderer;
            }
         }
         return null;
      }
      
      // The listed sights that fit a hovered weapon look hovered too; -1 ends it (weapon_scopes.md,
      // section 4a).
      private var _linkedHovers:Array = [];

      public function hoverScopesFor(weaponDictId:int = -1) : void
      {
         var dataProvider:DataProvider = itemsTileList.dataProvider as DataProvider;
         var position:Number = itemsTileList.getActualScrollPosition();
         var renderer:IInventoryItemRenderer;
         for each(var linked:int in this._linkedHovers)
         {
            renderer = linked != this._hoverIndex ? itemsTileList.getRendererAt(linked,position) as IInventoryItemRenderer : null;
            if(renderer != null)
            {
               renderer.hover(false);
            }
         }
         _linkedHovers = [];
         if(weaponDictId < 0 || dataProvider == null)
         {
            return;
         }
         for(var i:int = 0; i < dataProvider.length; i++)
         {
            var itemData:Object = dataProvider[i];
            if(itemData != null && itemData.category == ItemCategory.SCOPES && UpgradeWindow.fits(weaponDictId,int(itemData.dictId)))
            {
               renderer = itemsTileList.getRendererAt(i,position) as IInventoryItemRenderer;
               if(renderer != null)
               {
                  renderer.hover();
                  this._linkedHovers.push(i);
               }
            }
         }
      }

      public function hoverItem(value:int = 0) : void
      {
         var dataProvider:DataProvider = itemsTileList.dataProvider as DataProvider;
         var l:int = (dataProvider.length);
         var renderer:IInventoryItemRenderer;
         var position:Number = itemsTileList.getActualScrollPosition();
         var i:uint;
         var itemData:Object;
         trace("IL:hoverItem::",value);
         if(value == 0)
         {
            renderer = itemsTileList.getRendererAt(this._hoverIndex,position) as IInventoryItemRenderer;
            if((renderer))
            {
               renderer.hover(false);
            }
            _hoverIndex = -1;
         }
         else
         {
            for(i = 0; i < l; i++)
            {
               itemData = dataProvider[i];
               if((itemData) && itemData.itemId == value)
               {
                  renderer = itemsTileList.getRendererAt(i,position) as IInventoryItemRenderer;
                  if((renderer))
                  {
                     trace("hoverItem::",renderer,i);
                     renderer.hover();
                     renderer.validateNow();
                     _hoverIndex = i;
                  }
                  return;
               }
            }
         }
      }
      
      public function selectItem(value:int) : void
      {
         var dataProvider:DataProvider = itemsTileList.dataProvider as DataProvider;
         var l:int = (dataProvider.length);
         trace("selectItem::",value,"in",l,"items.");
         for(var i:uint = 0; i < l; i++)
         {
            var itemData:Object;
            itemData = dataProvider[i];
            if((itemData) && itemData.itemId == value)
            {
               trace("newSL::",i);
               itemsTileList.selectedIndex = i;
               return;
            }
         }
         // The shop lists no owned item: a kit item chosen there (the character menu,
         // shop-character-menu.md) is the card's item all the same, so its menu acts on it.
         if(this.isShop && this.owns(value))
         {
            this.setPrimaryItem(this._inventoryItemsDict[value]);
         }
      }

      // Whether the account owns this item (by its id).
      public function owns(itemId:uint) : Boolean
      {
         return this._inventoryItemsDict != null && this._inventoryItemsDict[itemId] != null;
      }
      
      public function setPrimaryItem(value:ItemData) : void
      {
         if(!value)
         {
            this.bundleList.visible = false;
            return;
         }
         trace("setPrimaryItem",this._item_control,this.item_compare,value.descriptor,this.bundleList);
         this._item_control.setItemData(value);
         this.itemControlPanel.updateData(value);
      }
      
      public function invalidateList() : void
      {
         itemsTileList.dataProvider.invalidate();
      }

      // The tiles of the inventory's items `ids` drawn again, each alone: what a tile shows of its
      // item changed (worn or not, a preset's use), the list's members and order did not
      // (lobby-prediction.md, "A kit change draws what differs"). With `kit` (the kit changed) the
      // chosen item's card is shown again, as the list's whole drawing shows it: the card compares
      // the item with the kit.
      public function redrawItems(ids:Array, kit:Boolean) : void
      {
         if(ids.length == 0)
         {
            return;
         }
         // A list waiting to be drawn whole (a new inventory came with the kit) is drawn now: it
         // draws these tiles too and shows the chosen item itself.
         this._chosenShown = false;
         itemsTileList.validateNow();
         if(this._chosenShown)
         {
            return;
         }
         var renderer:IListItemRenderer;
         for(var i:uint = 0; (renderer = itemsTileList.getRendererAt(i)) != null; i++)
         {
            var item:ItemData = Object(renderer).data as ItemData;
            if(item != null && item.descriptor == ItemPlace.INVENTORY && ids.indexOf(item.itemId) != -1)
            {
               renderer.setData(item);
               renderer.validateNow();
            }
         }
         // Not the list's own word of its chosen item (INDEX_CHANGE, onNewIndex): that also sets
         // the list's size again, which outside the list's own drawing has it drawn whole.
         var at:int = itemsTileList.selectedIndex;
         if(kit && at != -1)
         {
            this.showChosen(itemsTileList.dataProvider[at] as ItemData);
         }
      }

      // Whether the list showed its chosen item (onNewIndex) since redrawItems asked.
      private var _chosenShown:Boolean = false;

      // The list's chosen item on the card and its buttons, the paper doll's own choice dropped.
      private function showChosen(item:ItemData) : void
      {
         if(DeskMode.on) return;
         this._chosenShown = true;
         if(this.updateItemCard)
         {
            trace("clearSelectionByOnNewIndex");
            (parent["player_profile"].profileItems as ILocalPaperDoll).clearSelection();
            this.setPrimaryItem(item);
         }
         this.itemControlPanel.visible = true;
      }
      
      protected function newItemOut(e:ListEvent) : void
      {
         if(DeskMode.on) DeskMode.point(null);
      }
      
      protected function newItemOver(e:ListEvent) : void
      {
         if(DeskMode.on)
         {
            DeskMode.point(e.itemData as ItemData);
            return;
         }
         this.tellNear(e.itemData as ItemData);
      }

      // What the exe was last told the player is near.
      private var _nearTold:String = "";

      // The armour pieces and first weapons the player is near, told to the exe's lobby character,
      // which makes their looks before a click (docs/notes/lobby-dress.md, "Looks made ahead"): the piece under the
      // pointer, then the tiles in view, then the list shown, in its order; `srp_near_items` with
      // a slot and an item's id for each, at most NEAR of them. Owned pieces only (a bought one
      // has no id for the exe until its answer). Told when it differs from what was told last.
      private static const NEAR:int = 256;

      // While the attachments window is open for a weapon the modules it would put on it are told
      // instead: `srp_near_modules` with the weapon's item id, then each module's id and the window's
      // slot a double click puts it in, in the same order (UpgradeWindow.nearSlot).
      private function tellNear(pointed:ItemData = null) : void
      {
         if(DeskMode.on) return;
         var list:DataProvider = itemsTileList.dataProvider as DataProvider;
         if(list == null)
         {
            return;
         }
         var weapon:uint = UpgradeWindow.openWeapon();
         var call:Array = weapon != 0 ? ["srp_near_modules",weapon] : ["srp_near_items"];
         var told:Object = {};
         var near:Function = function(item:ItemData):void
         {
            if(item == null || item.descriptor != ItemPlace.INVENTORY || item.isStack || told[item.itemId] || Guesses.guessedId(item.itemId) || call.length > 2 * NEAR)
            {
               return;
            }
            if(weapon != 0)
            {
               var into:int = UpgradeWindow.nearSlot(item);
               if(into >= 0)
               {
                  told[item.itemId] = true;
                  call.push(uint(item.itemId),uint(into));
               }
               return;
            }
            // the armour's slots, and the first weapon's (the one the character holds)
            for(var slot:int = ProfileSlot.HEAD; slot <= ProfileSlot.WEAPON_1; slot++)
            {
               if(LocalPaperDoll.getSlotPair(item.category,slot))
               {
                  told[item.itemId] = true;
                  call.push(uint(slot),uint(item.itemId));
                  return;
               }
            }
         };
         near(pointed);
         var renderer:IListItemRenderer;
         for(var i:uint = 0; (renderer = itemsTileList.getRendererAt(i)) != null; i++)
         {
            near(Object(renderer).data as ItemData);
         }
         for(var j:uint = 0; j < list.length; j++)
         {
            near(list[j] as ItemData);
         }
         var text:String = call.join(",");
         if(text != this._nearTold)
         {
            this._nearTold = text;
            LocalPlayerProfile.exe.apply(null,call);
         }
      }
      
      protected function onItemPress(e:ListEvent) : void
      {
         if(DeskMode.on)
         {
            DeskMode.choose(e.itemData as ItemData);
            return;
         }
         var value:ItemData = e.itemData as ItemData;
         if(value.descriptor == ItemPlace.BUNDLE)
         {
            trace("bundleList::",this.bundleList.itemId,value.itemId,value.dictId);
            if(this.bundleList.itemId == value.dictId)
            {
               if(this.bundleList.visible)
               {
                  this.bundleList.visible = false;
                  return;
               }
            }
            dispatchEvent(new Event(HIDE_ITEM_HINT));
            this.bundleList.itemId = value.dictId;
            this.bundleList.visible = true;
            TextFieldEx.setVerticalAlign(this.bundleList.textField,TextFieldEx.VALIGN_CENTER);
            this.bundleList.textField.text = value.name;
            trace("bundleList",value.content);
            this.bundleList.list.dataProvider = new DataProvider(value.content);
            this.bundleList.background.height = value.content.length * this.bundleList.list.rowHeight + this.bundleList.list.y + 5;
         }
         else
         {
            this.bundleList.itemId = -1;
            this.bundleList.visible = false;
         }
      }
      
      override protected function onNewIndex(e:ListEvent) : void
      {
         if(DeskMode.on) return;
         if(this.editingReticle) return;
         if(e.index != -1)
         {
            this.showChosen(e.itemData as ItemData);
            this.onFilterShowed();
            if((this.bundleList.visible) && (e.itemData) && this.bundleList.itemId != (e.itemData as ItemData).dictId)
            {
               this.bundleList.itemId = -1;
               this.bundleList.visible = false;
            }
         }
         else
         {
            if(!this._allwayShowControlPanel)
            {
            }
            this.bundleList.itemId = -1;
            this.bundleList.visible = false;
            this.onFilterShowed();
         }
      }
      
      protected function wearElement(value:ItemData) : void
      {
         trace("wearElement::",value);
         if((value))
         {
            this.tryAutoFill(value);
         }
      }
      
      protected function wearItem(event:Event = null) : void
      {
         var position:Number = itemsTileList.getActualScrollPosition();
         var item:* = itemsTileList.getRendererAt(itemsTileList.selectedIndex,position);
         var value:Object;
         trace("wearItem",item);
         if((item) && (item.data))
         {
            value = item.data;
            this.wearElement(value as ItemData);
         }
      }
      
      // The menu's Equip whole set (the owner, 2026-12-06), for the item the menu was opened on:
      // the moves that put on, in the kit shown, every owned piece of its set (ArmourSets, of the
      // game data: a row a piece, its set and its slot) that its slot does not wear. The item
      // itself goes into its own slot. Of the owned copies of each other piece (itself, its copies
      // and its other forms), the one of the highest grade (setGrade, the owner, 2026-12-07: "the
      // gold boots instead of the green ones"); of one grade, the one the slot wears, else the one
      // the list shows first (LIST_ORDER). A slot a picked piece covers gets nothing (the Keeper's
      // closed helmet: no mask), and no piece is picked that would cover the item's own slot. None
      // when the item is of no set, or when no piece but the item itself would be put on (that is
      // Equip).
      private function setMoves(clicked:ItemData) : Array
      {
         var choices:Array = ArmourSet.keys(clicked.dictId);
         var profile:ILocalPlayerProfile = parent["player_profile"];
         if(choices.length == 0 || profile == null || !this.owns(clicked.itemId))
         {
            return [];
         }
         var item:ItemData;
         var slot:int;
         var worn:Object = {};
         var kit:DataProvider = profile.paperDoll.dataProvider as DataProvider;
         for(var i:uint = 0; kit != null && i < kit.length; i++)
         {
            worn[kit[i].slotId] = kit[i].itemId;
         }
         var pieces:Array = [];
         for each(item in this._inventoryItems)
         {
            if(this._inventoryItemsDict[item.itemId] == item && !item.isStack && ArmourSet.shares(item.dictId,choices))
            {
               pieces.push(item);
            }
         }
         // A helmet chooses its own pair. From a shared body, keep the current
         // matching helmet even if another variant has better rolls.
         if(choices.length > 1)
         {
            for each(item in pieces)
            {
               if(worn[ProfileSlot.HEAD] == item.itemId)
               {
                  choices = ArmourSet.keys(item.dictId);
                  break;
               }
            }
         }
         pieces.sortOn(LIST_ORDER.concat(["itemId"]),Array.NUMERIC);
         var picked:Object = {};
         var own:int = int(ArmourSets.slot[String(clicked.dictId)]);
         for each(item in pieces)
         {
            slot = int(ArmourSets.slot[String(item.dictId)]);
            if(slot == own || !ArmourSet.shares(item.dictId,choices) || ArmourSet.covers(item.dictId).indexOf(own) != -1)
            {
               continue;
            }
            var held:ItemData = picked[slot];
            if(held == null || setGrade(item) > setGrade(held) || setGrade(item) == setGrade(held) && worn[slot] == item.itemId && worn[slot] != held.itemId)
            {
               picked[slot] = item;
            }
         }
         picked[own] = this._inventoryItemsDict[clicked.itemId];
         var covered:Object = {};
         for each(item in picked)
         {
            for each(var cover:int in ArmourSet.covers(item.dictId))
            {
               covered[cover] = true;
            }
         }
         var moves:Array = [];
         var others:Boolean = false;
         for(slot = ProfileSlot.HEAD; slot <= ProfileSlot.FOOT; slot++)
         {
            item = picked[slot];
            if(item != null && !covered[slot] && worn[slot] != item.itemId)
            {
               moves.push(Relocation.move(profile.profileId,item.itemId,item.dictId,ItemPlace.INVENTORY,slot,1));
               others = others || item.itemId != clicked.itemId;
            }
         }
         return others ? moves : [];
      }

      // An item's grade as the list colours its name (ItemRendererInv): gold (three rolled bonuses)
      // over two bonuses over one over none.
      private static function setGrade(item:ItemData) : int
      {
         return Math.min(item.rank,ItemRank.MAX);
      }

      // One request for the whole set (ILocalPlayerProfile.relocate: one `46 00`, shown at once as
      // any put-on); the server fits the pockets and the rounds to the gear it leaves.
      protected function wearSet(event:Event = null) : void
      {
         var moves:Array = this._menuItem == null ? [] : this.setMoves(this._menuItem);
         if(moves.length != 0)
         {
            (parent["player_profile"] as ILocalPlayerProfile).relocate(moves);
         }
      }

      protected function buyElement(event:Event = null) : void
      {
         var position:Number = itemsTileList.getActualScrollPosition();
         var item:* = itemsTileList.getRendererAt(itemsTileList.selectedIndex,position);
         var value:Object;
         if((item) && (item.data))
         {
            value = item.data;
            if(value.descriptor == ItemPlace.SHOP && !value.canBuy)
            {
               return;
            }
            this._item_control.onBtnClick1();
         }
      }
      
      // The menu's Buy: the item the menu was opened on, put on the card and bought as the card's
      // Buy buys it (shop-character-menu.md). Not the list's selected row, as a double click's
      // buyElement: a kit item's menu leaves the selection as it was (in the shop the list holds
      // only the shop's entries, none of them the kit's item), and the menu lists Buy for an item
      // the shop sells at any seller (buyable), a shop entry locked at its own seller too.
      protected function buyMenuItem(event:Event = null) : void
      {
         var item:ItemData = this._menuItem;
         if(item == null || !this.buyable(item))
         {
            return;
         }
         item = this.ownedCopy(item);
         if(this._item_control.getItemData() != item)
         {
            this.setPrimaryItem(item);
         }
         this._item_control.onBtnClick1();
      }

      // An owned item (a row of the inventory, a kit's slot) as the inventory has it, as the card
      // shows it from the list; any other item (a shop entry, a bundle) itself. Not by its id
      // alone: a shop entry's is 0 and a bundle's is the bundle's id (8 and up), which can be an
      // owned item's too.
      private function ownedCopy(item:ItemData) : ItemData
      {
         var owned:Boolean = item.descriptor <= ItemPlace.INVENTORY && this.owns(item.itemId);
         return owned ? this._inventoryItemsDict[item.itemId] : item;
      }

      private var _reticleEditor:ReticlePanel;
      private var _reticleOffers:Object = {};

      public function get editingReticle() : Boolean
      {
         return this._reticleEditor != null && this._reticleEditor.current != null;
      }

      // Resolve both entry points against the account. A shop entry or a bundle can share an
      // inventory id, and an item can disappear between a menu opening and its click.
      public function editReticle(item:ItemData) : void
      {
         if(this.editingReticle && this.reticleOffer(item))
         {
            dispatchEvent(new Event(HIDE_ITEM_HINT));
            this._reticleEditor.choose(item);
            return;
         }
         if(!item || item.descriptor > ItemPlace.INVENTORY || !item.reticle || !this.owns(item.itemId))
         {
            return;
         }
         var owned:ItemData = this._inventoryItemsDict[item.itemId];
         if(!owned.enabled || !owned.reticle || owned.dictId != item.dictId || Guesses.guessedId(owned.itemId))
         {
            return;
         }
         dispatchEvent(new Event(HIDE_ITEM_HINT));
         if(!this._reticleEditor)
         {
            this._reticleEditor = new ReticlePanel();
         }
         if(this.editingReticle)
         {
            this._reticleEditor.choose(owned);
            return;
         }
         this._reticleEditor.open(this,owned);
      }

      // A9 supplies the models with editable marks, the shop supplies availability
      // and silver prices. A shop ID must never resolve to an owned copy.
      public function reticleOffer(item:ItemData) : ReticleChoice
      {
         if(!item || item.descriptor != ItemPlace.SHOP || !_reticleOffers[item.dictId] ||
            item.rank || !item.cost || !this.buyable(item)) return null;
         return _reticleOffers[item.dictId] as ReticleChoice;
      }

      // Keep owned copies together, then show one unlocked offer per missing model.
      public function reticleItems() : DataProvider
      {
         var items:Array = [];
         for each(var item:ItemData in this._inventoryItems)
         {
            if(item && item.enabled && item.reticle && !Guesses.guessedId(item.itemId) && this._inventoryItemsDict[item.itemId] === item)
            {
               items.push(item);
            }
         }
         items.sortOn(["dictId","itemId"],Array.NUMERIC);
         var seen:Object = {};
         for each(item in items) seen[item.dictId] = true;
         var available:Array = [];
         for each(item in this._shopItems)
         {
            if(item && !seen[item.dictId] && this.reticleOffer(item))
            {
               available.push(item);
               seen[item.dictId] = true;
            }
         }
         available.sortOn("dictId",Array.NUMERIC);
         return new DataProvider(items.concat(available));
      }

      // A purchase or sale can change the list behind the editor. Rebuild
      // from the live inventory with the original weapon and filters.
      public function resumeInventory() : void
      {
         this.filterItems(this._filterItems);
      }

      private function refreshReticle() : void
      {
         if(!this.editingReticle)
         {
            return;
         }
         var item:ItemData = this._reticleEditor.current;
         if(item.descriptor == ItemPlace.SHOP)
         {
            // The server replaces an offer with a real copy after purchase.
            for each(var owned:ItemData in this._inventoryItems)
            {
               if(owned && owned.dictId == item.dictId && owned.reticle && !Guesses.guessedId(owned.itemId))
               {
                  this.editReticle(owned);
                  return;
               }
            }
            if(this.reticleOffer(item)) this._reticleEditor.refresh();
            else this._reticleEditor.close();
            return;
         }
         if(this._inventoryItemsDict[item.itemId] !== item || !item.reticle)
         {
            this._reticleEditor.close();
            return;
         }
         this._reticleEditor.refresh();
      }

      protected function upgradeItem(e:Event = null) : void
      {
         if(this.menuItem() == null)
         {
            return;
         }
         this._item_control.upgradeItem();
      }

      // The owned item the menu was opened on, put on the card (Modification, Upgrade and
      // Attachments open for the card's item); null for one not owned. Not the list's selection or
      // the card as they were: in the shop the list holds shop entries (item id 0) and a kit item
      // has no row there, so either can be a shop entry (shop-character-menu.md).
      private function menuItem() : ItemData
      {
         var item:ItemData = this._menuItem != null && this.owns(this._menuItem.itemId) ? this._inventoryItemsDict[this._menuItem.itemId] : null;
         if(item != null && this._item_control.getItemData() != item)
         {
            this.setPrimaryItem(item);
         }
         return item;
      }
      
      protected function sellObject(value:ItemData) : void
      {
         var _objData:ItemData = value;
         trace("Try to Sell pr:" + " uid:" + _objData.dictId + " cnt:" + _objData.value + " iss:" + _objData.isStack + " price:" + int(GangShop.getInstance().getItemPrice(_objData.dictId)) + " cost:" + _objData.cost);
         var _obj:Object = new Object();
         if(!_objData.isStack)
         {
            _obj.count = 1;
         }
         else
         {
            _obj.count = int(_objData.value);
         }
         var shopCost:uint = value.cost;
         // A quarter, whatever the condition: items never wear (no repair, the owner 2026-11-08).
         var sellCost:uint = shopCost / ItemPrice.SELL_DIVISOR;
         _obj.price = sellCost;
         _obj.id = _objData.itemId;
         _obj.uid = _objData.dictId;
         _obj.sell = true;
         _obj.name = _objData.name;
         _obj.is_stack = _objData.isStack;
         _obj.weight = _objData.weight;
         if((_objData.clipSize))
         {
            _obj.clip_size = _objData.clipSize;
         }
         _obj.icon = (_objData.icon as Icon).clone();
         Message.showMessage("asks",_obj,true);
      }
      
      protected function upgradeElelemnt(event:Event = null) : void
      {
         if(this.menuItem() == null)
         {
            return;
         }
         this.openModifiersWindow();
      }
      
      // The page the next window opens on (a weapon's Attachments or Appearance entry), -1 none; the
      // lobby takes it when it opens the window (takeUpgradePage).
      private var _upgradePage:int = -1;

      public function takeUpgradePage() : int
      {
         var page:int = this._upgradePage;
         this._upgradePage = -1;
         return page;
      }

      protected function attachmentsElement(event:Event = null) : void
      {
         this._upgradePage = UpgradeWindow.PAGE_ATTACHMENTS;
         this.upgradeElelemnt(event);
      }

      protected function appearanceElement(event:Event = null) : void
      {
         this._upgradePage = UpgradeWindow.PAGE_APPEARANCE;
         this.upgradeElelemnt(event);
      }

      private function openModifiersWindow() : void
      {
         dispatchEvent(new Event(Events.OPEN_MODIFIERS));
      }
      
      protected function craftElement(event:Event = null) : void
      {
         var item:ItemData = this.menuItem();
         if(item == null || !item.enabled)
         {
            return;
         }
         dispatchEvent(new Event(Events.CRAFFT_ITEM));
      }
      
      // The menu entry of an item with another form (ItemCopies' forms), its pair's own text: on the
      // base item st_srp_form_<form> (Close visor), on the form st_srp_form_<form>_back
      // (Open visor). Null for any other item.
      private static function formLabel(dictId:int) : String
      {
         var form:String = ItemFactory.formName(dictId);
         if(form == null)
         {
            return null;
         }
         return "st_srp_form_" + form + (ItemFactory.isOtherForm(dictId) ? "_back" : "");
      }

      // The menu's form switch (Close visor, Open visor): the owned item the menu was opened
      // on, switched to its other form by the server (srp_switch_form: client patch, lobby request
      // 46 0B).
      protected function switchForm(event:Event = null) : void
      {
         var item:ItemData = this.menuItem();
         if(item == null)
         {
            return;
         }
         LocalPlayerProfile.itemCall("srp_switch_form",item.itemId);
      }

      // The menu's Sell: the owned item the menu was opened on (a row of the inventory, a kit's
      // item), as the inventory has it. Not the list's selected row: in the shop the list holds
      // only the shop's entries and a kit item has no row there, so Sell sold nothing (as Buy
      // bought another item, buyMenuItem).
      protected function sellMenuItem(event:Event = null) : void
      {
         var item:ItemData = this._menuItem;
         if(item == null || item.descriptor > ItemPlace.INVENTORY || !this.owns(item.itemId))
         {
            return;
         }
         this.sellObject(this.ownedCopy(item));
      }
      
      override protected function configureInventoryTab() : void
      {
         var itemRendererName:String = "SrvInvRenderer";
         itemsTileList.itemRendererName = itemRendererName;
         super.configureInventoryTab();
         sellersTabPage.addEventListener(IndexEvent.INDEX_CHANGE,this.changeInventoryFilterFromSeller);
         sellersTabPage.doubleClickEnabled = true;
         sellersTabPage.container.doubleClickEnabled = true;
         sellersTabPage.container.addEventListener(MouseEvent.DOUBLE_CLICK,this.onBtnSelectAllClick);
         mainTabBar.addEventListener(IndexEvent.INDEX_CHANGE,this.changeActiveItems);
         mainTabBar.selectedIndex = InventoryTab.INVENTORY;
         mainTabBar.visible = false;
         itemsTileList.addEventListener(MouseEvent.CLICK,this.onMouseItemClick);
         itemsTileList.addEventListener(ListEvent.ITEM_DOUBLE_CLICK,this.onItemDoubleClick);
         trace("configureInventoryTab::",this.shop_lights,black_gradient,btnClose);
         // The list has no sort to choose (the owner, 2026-11-02: "noone cares about sorting by
         // price", "it should always be per level"): its order is LIST_ORDER. The timeline's sort
         // label is taken off the list; its choices (sortTab) the build leaves out (placements.tsv).
         removeChild(getChildByName("textField"));
         // Five tabs over the width the six had (no Ammo tab: a round is chosen in the kit's ammo
         // window only, docs/notes/ammo.md).
         inventoryTabPage.buttonWidth = 114;
         (this.bundleList.list as ScrollingList).itemRendererName = itemRendererName;
         this.itemControlPanel.updateData(null);
         this.bundleList.visible = false;
         itemsTileList.columnWidth = 185;
         itemsTileList.rowHeight = 135;
         this.onFilterShowed();
         sellersTabPage.doubleClickEnabled = true;
         doubleClickEnabled = true;
         sellersTabPage.enabled = false;
         this.checkbox_all_traders.selected = true;
         this.checkbox_all_traders.toggle = true;
         black_gradient.height -= 25;
         black_gradient.y += 25;
         black_gradient.alpha = 0.8;
         addChild(black_gradient);
         this.shopTab.visible = false;
         optionControl.addEventListener(Event.RESIZE,this.updateTileListSize);
         this.itemControlPanel.setInvenory(this);
         this.checkboxCompareItems.selected = true;
         this.checkboxCompareItems.addEventListener(ButtonEvent.CLICK,this.showCompareCheckbox);
         this.makeSearch();
         this.makeOwnedToggle();
         this.makeSellDuplicates();
         LocalizationData.addCallback(this.onLocal,"checkbox_compare_items");
      }

      // Sell duplicates (sell-duplicates.md; the owner, 2026-11-14: "on the right in Comparing items
      // band", the item row above being for the item selected): the lobby's own button
      // (SrvButtonSkinned), at the right of the compare box's row; in the inventory only; greyed while
      // there is nothing to sell or the inventory is locked. Its tip holds it (the owner, 2026-12-04:
      // "when hovering sell duplicates it should tell sell rules"): the pointer over the button, lit
      // or greyed (ButtonClick keeps the mouse), reaches the tip (MOUSE_OVER bubbles).
      private function makeSellDuplicates() : void
      {
         _sellTip = new ReasonsTip();
         this._sellTip.focusable = false;
         this._sellTip.visible = !this.isShop;
         _sellDuplicates = new SrvButtonSkinned();
         this._sellDuplicates.addEventListener(ButtonEvent.CLICK,this.onSellDuplicatesClick);
         this._sellTip.addChild(this._sellDuplicates);
         addChild(this._sellTip);
         this._sellTip.validateNow();
         this._sellTip.tooltipRendererName = "SrvProfileTipRendererStyled";
         this.updateSellDuplicates();
      }

      // The rules duplicates() keeps, in plain words, a line each.
      private static const SELL_DUPLICATES_TIP:Array = ["st_srp_inventory_sell_duplicates_tip_kept","st_srp_inventory_sell_duplicates_tip_sells","st_srp_inventory_sell_duplicates_tip_loadout","st_srp_inventory_sell_duplicates_tip_fitted"];

      // Its text's width and the row's right end, the window's margin as the compare box's from its
      // left; its middle at the compare box's square's (the box without its label; the square sits in
      // the row's middle, the label lower: the owner, 2026-11-14, "not aligned vertically"). Placed when
      // the texts come.
      private function placeSellDuplicates() : void
      {
         var compare:Button = this.checkboxCompareItems;
         this._sellDuplicates.label = LocalizationData.getName("st_srp_inventory_sell_duplicates");
         this._sellDuplicates.validateNow();
         this._sellDuplicates.width = Math.ceil(this._sellDuplicates.textField.textWidth) + SELL_DUPLICATES_PADDING;
         this._sellTip.x = Math.round(background.width - compare.x - this._sellDuplicates.width);
         var square:Rectangle = null;
         for(var i:int = 0; i < compare.numChildren; i++)
         {
            var part:DisplayObject = compare.getChildAt(i);
            if(part != compare.textField && part.visible)
            {
               square = square == null ? part.getBounds(this) : square.union(part.getBounds(this));
            }
         }
         var button:Rectangle = this._sellDuplicates.getBounds(this);
         var middle:Number = square != null ? square.y + square.height / 2 : compare.y + compare.height / 2;
         this._sellTip.y = Math.round(this._sellTip.y + middle - (button.y + button.height / 2)) - SELL_DUPLICATES_RAISE;
         this._sellTip.tipData = sellDuplicatesTip(SELL_DUPLICATES_TIP.map(function(key:String, i:int, a:Array):String
         {
            return LocalizationData.getName(key);
         }).join("\n"));
      }

      // The tip's text without its <gold>...</gold> marks, each marked part in a gold item's name
      // colour (the owner, 2026-12-04: "make gold text have gold color").
      public static function sellDuplicatesTip(marked:String) : Object
      {
         var parts:Array = marked.split(/<\/?gold>/);
         var text:String = "";
         var colours:Array = [];
         for(var i:int = 0; i < parts.length; i++)
         {
            if(i % 2 == 1)
            {
               colours.push([text.length,text.length + String(parts[i]).length,Colors.RANK_3]);
            }
            text += parts[i];
         }
         return {name:text,colours:colours};
      }

      // The room left and right of the button's text, together.
      private static const SELL_DUPLICATES_PADDING:int = 40;

      // Pixels above the square's middle, set by look in the game (the owner,
      // 2026-11-14, in the game: "a pixel up", "one more up").
      private static const SELL_DUPLICATES_RAISE:int = 2;

      private function updateSellDuplicates() : void
      {
         if(this._sellDuplicates != null)
         {
            this._sellDuplicates.enabled = !this._inventoryLocked && this.duplicates().length > 0;
         }
      }

      private function onSellDuplicatesClick(event:ButtonEvent) : void
      {
         this._sellTip.hideNow();
         this.sellDuplicates();
      }

      // The shop's "Hide owned" check box (shop-owned-mark.md): the compare box's symbol
      // (CheckBoxShared; the character panel's CheckBoxSharedPD fills its bitmaps unsmoothed, pixelated
      // once the lobby is scaled to the screen), its label as long as its text, with a tooltip; on the compare box's
      // row, at its right (placeOwnedToggle); shown in the shop only. As the account last set it
      // (signedIn): unticked until its kept choice is in.
      private function makeOwnedToggle() : void
      {
         _ownedToggle = new CheckBoxShared();
         LocalizationData.addButton(this._ownedToggle,"st_srp_shop_not_owned");
         this._ownedToggle.tooltipRendererName = "SrvProfileTipRendererStyled";
         this._ownedToggle.fitLabel();
         this._ownedToggle.x = this.checkboxCompareItems.x;
         this._ownedToggle.y = this.checkboxCompareItems.y;
         this._ownedToggle.visible = this.isShop;
         this._ownedToggle.addEventListener(ButtonEvent.CLICK,this.onOwnedClick);
         addChild(this._ownedToggle);
      }

      // LobbyMenu.set_account_name: a lobby sign-in (`8F`; again when the ranked count changes).
      // Another account's box (the first sign-in, or another account in the same game) is unticked
      // until its kept choice is in.
      public function signedIn(account:String) : void
      {
         if(account == this._ownedAccount)
         {
            return;
         }
         this._ownedAccount = account;
         this._ownedState = OWNED_ASKING;
         this.showOwned(false);
         if(this._ownedAsks == null)
         {
            this._ownedAsks = new Timer(OWNED_ASK_MS,OWNED_ASKS - 1);
            this._ownedAsks.addEventListener(TimerEvent.TIMER,this.onOwnedAsk);
         }
         this._ownedAsks.reset();
         this._ownedAsks.start();
         this.sendOwned(OWNED_FIRST);
      }

      private function onOwnedAsk(e:TimerEvent) : void
      {
         if(this._ownedState == OWNED_ASKING)
         {
            this.sendOwned(OWNED_FIRST);
         }
         else
         {
            this._ownedAsks.stop();
         }
      }

      // PlayerRanking.fillPlayers, first: the answer at OWNED_FIRST (true: taken).
      public static function ownedTake(rows:Array) : Boolean
      {
         if(rows == null || rows.length == 0 || rows[0] == null || Number(rows[0].place) != OWNED_FIRST)
         {
            return false;
         }
         if(me != null)
         {
            me.takeOwned(String(rows[0].nickname));
         }
         return true;
      }

      private function takeOwned(name:String) : void
      {
         if(this._ownedState != OWNED_ASKING)
         {
            return;
         }
         this._ownedState = OWNED_KNOWN;
         this._ownedAsks.stop();
         this.showOwned(name == OWNED_TICKED);
      }

      // A click: the box is the player's now, and srp keeps it.
      private function onOwnedClick(e:ButtonEvent) : void
      {
         this._ownedState = OWNED_KNOWN;
         if(this._ownedAsks != null)
         {
            this._ownedAsks.stop();
         }
         this.sendOwned(OWNED_FIRST + 1 + (this._ownedToggle.selected ? 1 : 0));
         this.changeInventoryFilterFromFilters(null);
      }

      private function showOwned(ticked:Boolean) : void
      {
         if(this._ownedToggle == null || this._ownedToggle.selected == ticked)
         {
            return;
         }
         this._ownedToggle.selected = ticked;
         this.changeInventoryFilterFromFilters(null);
      }

      // The start an int, as the game reads it (lobby.md 2.16.1).
      private function sendOwned(start:int) : void
      {
         try
         {
            ExternalInterface.call("request_players_range",start,1);
         }
         catch(e:Error)
         {
         }
      }

      // The window's last row in the shop (shop-owned-mark.md, the owner's of 2026-11-02): [Comparing
      // items] [Hide owned], from the window's margin, "Hide owned" after the compare box's label as
      // far as that box's label is from its square. Placed when the shop opens and when the texts
      // come.
      private function placeOwnedToggle() : void
      {
         var compare:Button = this.checkboxCompareItems;
         compare.validateNow();
         var label:TextField = compare.textField;
         this._ownedToggle.x = Math.round(this.textRight(label) + this.textLeft(label) - compare.x);
         this._ownedToggle.y = compare.y;
      }

      // A text's ends (its first line), in the list's units.
      private function textLeft(field:TextField) : Number
      {
         var line:TextLineMetrics = field.getLineMetrics(0);
         return globalToLocal(field.localToGlobal(new Point(line.x,0))).x;
      }

      private function textRight(field:TextField) : Number
      {
         var line:TextLineMetrics = field.getLineMetrics(0);
         return globalToLocal(field.localToGlobal(new Point(line.x + line.width,0))).x;
      }

      // Whether the shop's list leaves out this entry: the box is on and the account owns the item
      // (an entry of the shop's; a bundle never, as its mark).
      private function hiddenAsOwned(item:ItemData) : Boolean
      {
         return this.isShop && this._ownedToggle != null && this._ownedToggle.selected && item.descriptor == ItemPlace.SHOP && this.hasItem(item.dictId);
      }
      
      private function onLocal(value:*) : void
      {
         this.refreshReticle();
         this.checkboxCompareItems.label = LocalizationData.getName("checkbox_compare_items");
         this.checkboxCompareItems.tooltipRendererName = "SrvProfileTipRenderer";
         this.checkboxCompareItems.tipData = {name:LocalizationData.getName("checkbox_compare_items_hint")};
         this.shopTab.dataProvider = new DataProvider([LocalizationData.getName("filter_shop_and_inventory"),LocalizationData.getName("filter_shop"),LocalizationData.getName("filter_inventory")]);
         // the hint: the word at the hint's grey, the syntax's examples dimmer (owner 2026-11-06)
         this._searchBox.defaultText = LocalizationData.getName("st_srp_inventory_search");
         this._searchBox.defaultTextMore = ": " + LocalizationData.getName("st_srp_inventory_search_examples");
         this.fillSearchTip();
         this._ownedToggle.tipData = {name:LocalizationData.getName("st_srp_shop_not_owned_hint")};
         this.placeOwnedToggle();
         this.placeSellDuplicates();
      }
      
      // The search box (docs/notes/item-search.md): the friends window's name box, always there,
      // with a magnifier at its right; the grid gives it its row (onFilterShowed).
      private function makeSearch() : void
      {
         _searchBox = new TextInputFriendName();
         var w:int = int(this._searchBox.width * SEARCH_WIDE);
         var h:int = int(this._searchBox.height) + SEARCH_GROW;
         this._searchBox.setSize(w,h);
         var margin:int = SEARCH_ICON_RIGHT + SEARCH_ICON_SIZE + SEARCH_ICON_GAP;
         this._searchBox.getTextFormat().rightMargin = margin;
         this._searchBox.defaultTextFormat.rightMargin = margin;
         this._searchBox.textSize = Number(this._searchBox.getTextFormat().size) + SEARCH_GROW;
         this._searchBox.x = int((background.width - w) / 2);
         this._searchBox.addEventListener(Event.CHANGE,this.onSearchChange);
         this._searchBox.textField.addEventListener(KeyboardEvent.KEY_UP,this.onSearchBoxKey);
         addChild(this._searchBox);
         _searchIcon = this.makeSearchIcon();
         this._searchIcon.x = this._searchBox.x + w - SEARCH_ICON_RIGHT - SEARCH_ICON_SIZE;
         this._searchIcon.addEventListener(MouseEvent.CLICK,this.onSearchIcon);
         addChild(this._searchIcon);
         // the tip's area over both, nested a Sprite deeper (LocalPlayerProfile.reasonTip); a click
         // on it is a click on the box
         _searchTip = new Sprite();
         this._searchTip.x = this._searchBox.x;
         _searchTipArea = new ReasonsTip();
         this._searchTipArea.graphics.beginFill(0,0.01);
         this._searchTipArea.graphics.drawRect(0,0,w,h);
         this._searchTipArea.graphics.endFill();
         this._searchTipArea.focusable = false;
         // just above the box, its left edge on the box's: off the item panel's buttons below
         this._searchTipArea.anchor = this._searchBox;
         this._searchTip.addChild(this._searchTipArea);
         this._searchTip.addEventListener(MouseEvent.CLICK,this.onSearchIcon);
         addChild(this._searchTip);
         this._searchTipArea.validateNow();
         this._searchTipArea.tooltipRendererName = "SrvProfileTipRendererStyled";
         black_gradient.y -= SEARCH_ROW;
         this.placeSearch();
      }
      
      // The box (and its magnifier) centred in its row: from the grid's foot to the item panel's
      // buttons.
      private function placeSearch() : void
      {
         var top:Number = itemsTileList.y + itemsTileList.height;
         var bottom:Number = this.itemControlPanel.y + SEARCH_PANEL_TOP;
         var h:Number = this._searchBox.height;
         this._searchBox.y = Math.round(top + (bottom - top - h) / 2);
         this._searchIcon.y = this._searchBox.y + Math.round((h - SEARCH_ICON_SIZE) / 2);
         this._searchTip.y = this._searchBox.y;
      }
      
      private function listenSearchKey(e:Event) : void
      {
         stage.addEventListener(KeyboardEvent.KEY_DOWN,this.onSearchKey,false,0,true);
         stage.addEventListener(KeyboardEvent.KEY_UP,this.onSearchKeyUp,false,0,true);
      }
      
      // A window key (S, I, C) acted on this key press (LobbyMenu.windowKeysOff): it may have just
      // opened this list, and its letter is not the search's. Until the key comes up.
      private var _windowKey:Boolean;
      
      public function windowKeyActed() : void
      {
         _windowKey = true;
      }
      
      private function onSearchKeyUp(e:KeyboardEvent) : void
      {
         _windowKey = false;
      }
      
      // Over an open item list (the shop, the inventory, the craft and upgrade windows' list), while
      // no other text box has the keys and no message or popup is up (the upgrade window aside):
      // - typing a letter, a digit or a key of a letter of another layout gives the box the keys and
      //   puts that key's character at its end. The keys go to the box on the next render (a focus
      //   set here does not hold, and the key's own character is gone by then), so the characters
      //   typed until then are kept here (_searchTyped): the key's charCode, else its letter or
      //   digit;
      // - Ctrl+F gives the box the keys with its text chosen (or chooses it, when it has them).
      // The exe sends Ctrl with each key (ctrlKey); the lobby also keeps whether Ctrl is down
      // (MainScene.isCtrl), which can stay stuck (Ctrl let go outside the game): only typing then
      // is off.
      private function onSearchKey(e:KeyboardEvent) : void
      {
         var ctrl:Boolean = e.ctrlKey || MainScene.isCtrl;
         if((e.keyCode == Keyboard.W || e.keyCode == Keyboard.U) && e.ctrlKey && this.searchFocused())
         {
            this.deleteLeft(e.keyCode == Keyboard.W);
            return;
         }
         var find:Boolean = e.keyCode == KeyCode.F && ctrl;
         if(!find && (ctrl || e.altKey || this._windowKey || !typesSearch(e.keyCode)) || !this.takesTyping())
         {
            return;
         }
         if(this.searchFocused())
         {
            if(find && e.ctrlKey)
            {
               this._searchBox.textField.setSelection(0,this._searchBox.textField.length);
            }
            return;
         }
         if(stage.focus is TextField)
         {
            return;
         }
         if(!find)
         {
            _searchTyped += e.charCode > 32 ? String.fromCharCode(e.charCode) : keyLetter(e.keyCode,e.shiftKey);
            this._searchBox.addEventListener(Event.RENDER,this.focusTyped);
            stage.invalidate();
            return;
         }
         // Ctrl+F: the keys go to the box on the next render, as the exe sends the F's character
         // after the key (as the chat's box takes them: LobbyChatTab.onRenderFocus)
         this._searchBox.addEventListener(Event.RENDER,this.focusSearch);
         stage.invalidate();
      }
      
      // A key that types a letter or a digit: A to Z, 0 to 9 (the row and the pad), and the keys
      // other layouts put letters on (; = , - . / ` [ \ ] '), and the pad's + (a "+" word starts).
      private static function typesSearch(code:uint) : Boolean
      {
         return code >= 65 && code <= 90 || code >= 48 && code <= 57 || code >= 96 && code <= 105 || code == 107 || code >= 186 && code <= 192 || code >= 219 && code <= 222;
      }
      
      // Whether typing over the list would go to its search (LobbyMenu.windowKeysOff: the exe's
      // window keys then do nothing, as their letters are the search's).
      public function takesTyping() : Boolean
      {
         if(this._searchBox == null || !visible || stage == null || this.editingReticle)
         {
            return false;
         }
         if(Message.isAnyMessage() != -1 || MainScene.activePop != null && MainScene.activePop != this.findUpgradeWindow())
         {
            return false;
         }
         return !(stage.focus is TextField) || this.searchFocused();
      }
      
      // In the box (owner 2026-10-22): Ctrl+W deletes the word before the caret, with the spaces
      // after it; Ctrl+U everything before the caret.
      private function deleteLeft(word:Boolean) : void
      {
         var field:TextField = this._searchBox.textField;
         var text:String = this._searchBox.text;
         var end:int = Math.min(field.caretIndex,text.length);
         var start:int = word ? end : 0;
         while(start > 0 && text.charAt(start - 1) == " ")
         {
            start--;
         }
         while(start > 0 && text.charAt(start - 1) != " ")
         {
            start--;
         }
         if(start == end)
         {
            return;
         }
         this._searchBox.text = text.substring(0,start) + text.substring(end);
         this._searchBox.validateNow();
         field.setSelection(start,start);
         this.onSearchChange(null);
      }
      
      // the characters typed before the box had the keys (onSearchKey)
      private var _searchTyped:String = "";
      
      // A letter key's lower case letter, a digit key's digit, the pad's + and Shift+= (the US
      // layout's +: a key the exe sends without its character; other layouts' + comes as the
      // exe's charCode); "" for the others.
      private static function keyLetter(code:uint, shift:Boolean) : String
      {
         if(code == 107 || code == 187 && shift)
         {
            return "+";
         }
         if(code >= 65 && code <= 90)
         {
            return String.fromCharCode(code + 32);
         }
         if(code >= 48 && code <= 57)
         {
            return String.fromCharCode(code);
         }
         if(code >= 96 && code <= 105)
         {
            return String.fromCharCode(code - 48);
         }
         return "";
      }
      
      private function focusTyped(e:Event) : void
      {
         this._searchBox.removeEventListener(Event.RENDER,this.focusTyped);
         var typed:String = this._searchTyped;
         _searchTyped = "";
         if(!visible || stage == null)
         {
            return;
         }
         stage.focus = this._searchBox.textField;
         if(typed != "")
         {
            this._searchBox.text += typed;
            this._searchBox.validateNow();
            this.onSearchChange(null);
         }
         this._searchBox.textField.setSelection(this._searchBox.textField.length,this._searchBox.textField.length);
      }
      
      private function focusSearch(e:Event) : void
      {
         this._searchBox.removeEventListener(Event.RENDER,this.focusSearch);
         if(!visible || stage == null)
         {
            return;
         }
         stage.focus = this._searchBox.textField;
         this._searchBox.textField.setSelection(0,this._searchBox.textField.length);
      }
      
      // Whether the search box has the keys (LobbyMenu.close_active_window: Esc clears it then).
      public function searchFocused() : Boolean
      {
         return this._searchBox != null && stage != null && (stage.focus == this._searchBox.textField || stage.focus == this._searchBox);
      }
      
      // Esc in the box, or the list closing: the box empty, without the keys, and the list shows
      // everything again.
      public function clearSearch() : void
      {
         if(this._searchBox == null)
         {
            return;
         }
         if(this.searchFocused())
         {
            stage.focus = this;
         }
         if(this._searchBox.text != "")
         {
            this._searchBox.text = "";
         }
         this.showSearchTip();
         if(this._search != null)
         {
            _search = null;
            this.applySearch();
         }
      }
      
      // A magnifier SEARCH_ICON_SIZE square: a ring (two circles, even-odd) and a handle down to the
      // right, fills only (a line style would draw a stray line from the pen).
      private function makeSearchIcon() : Sprite
      {
         var icon:Sprite = new Sprite();
         var r:Number = SEARCH_ICON_SIZE * 0.36;
         var c:Number = r + 0.5;
         icon.graphics.beginFill(SEARCH_ICON_COLOUR);
         icon.graphics.drawCircle(c,c,r);
         icon.graphics.drawCircle(c,c,r - 1.6);
         icon.graphics.endFill();
         var a:Number = c + r * 0.7;
         var b:Number = SEARCH_ICON_SIZE - 0.5;
         var t:Number = 1.1;
         icon.graphics.beginFill(SEARCH_ICON_COLOUR);
         icon.graphics.moveTo(a - t,a + t);
         icon.graphics.lineTo(a + t,a - t);
         icon.graphics.lineTo(b + t,b - t);
         icon.graphics.lineTo(b - t,b + t);
         icon.graphics.lineTo(a - t,a + t);
         icon.graphics.endFill();
         // the whole square takes the click
         icon.graphics.beginFill(0,0.01);
         icon.graphics.drawRect(0,0,SEARCH_ICON_SIZE,SEARCH_ICON_SIZE);
         icon.graphics.endFill();
         icon.buttonMode = true;
         return icon;
      }
      
      // the magnifier gives the box the keys
      private function onSearchIcon(e:MouseEvent) : void
      {
         if(stage != null)
         {
            stage.focus = this._searchBox.textField;
         }
      }
      
      // Enter leaves the box: the list stays as found, and the lobby's keys work again.
      private function onSearchBoxKey(e:KeyboardEvent) : void
      {
         if(e.keyCode == Keyboard.ENTER && this.searchFocused())
         {
            stage.focus = this;
         }
      }
      
      private function onSearchChange(e:Event) : void
      {
         this.showSearchTip();
         var query:SearchQuery = this.searchQuery(this._searchBox.text);
         if(query == null && this._search == null)
         {
            return;
         }
         _search = query;
         this.applySearch();
      }

      // The tip's area on the list while the box is empty, off it (the tip gone with it: ToolTip's
      // REMOVED_FROM_STAGE) once something is typed.
      private function showSearchTip() : void
      {
         var empty:Boolean = this._searchBox.text == "";
         if(empty && this._searchTip.parent != this)
         {
            addChild(this._searchTip);
         }
         else if(!empty && this._searchTip.parent == this)
         {
            removeChild(this._searchTip);
         }
      }
      
      // The craft window's slots hold these items: its list leaves them out.
      public function hideCraftSlotted(itemIds:Array) : void
      {
         _craftSlotted = itemIds;
         if(this._filterDictId != -1)
         {
            this.applySearch();
         }
      }

      // The list again with the search's words (as filterItem asks it), the item chosen kept chosen
      // while it is still listed, from the top.
      private function applySearch() : void
      {
         if(DeskMode.on)
         {
            this.deskRows();
            scrollBar.position = 0;
            return;
         }
         var dataProvider:DataProvider = itemsTileList.dataProvider as DataProvider;
         var chosen:Object = dataProvider != null && itemsTileList.selectedIndex >= 0 && itemsTileList.selectedIndex < dataProvider.length ? dataProvider[itemsTileList.selectedIndex] : null;
         var supper:Array = optionControl.getSelectedIndexes();
         var filterOptions:Object = optionControl.getFilterOptions();
         var seller:int = sellersTabPage.selectedIndex != -1 ? (sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id) : Faction.NONE;
         this.ApplyInventoryFilter(supper,this._filterDictId != -1 ? SuperCategory.ALL : (inventoryTabPage.selectedIndex),seller,filterOptions);
         dataProvider = itemsTileList.dataProvider as DataProvider;
         var index:int = -1;
         for(var i:int = 0; chosen != null && dataProvider != null && i < dataProvider.length; i++)
         {
            if(dataProvider[i] == chosen)
            {
               index = i;
               break;
            }
         }
         itemsTileList.selectedIndex = index;
         itemsTileList.scrollBar.position = 0;
      }
      
      // The items of a list the "+" words let through whose name matches every other word typed,
      // best first, in the list's own order among equals; the whole list without a search. The
      // loose matches of the name's words (letters spread, typos)
      // only when nothing matches otherwise (owner 2026-10-22: "mask" listed Master's gloves).
      private function searchItems(items:Array) : Array
      {
         if(this._search == null)
         {
            return items;
         }
         var found:Array = [];
         var exact:Boolean = false;
         for(var i:int = 0; i < items.length; i++)
         {
            var score:int = this.searchScore(items[i]);
            if(score > 0)
            {
               exact ||= !this._searchLoose;
               found.push({
                  item:items[i],
                  score:score,
                  index:i,
                  loose:this._searchLoose
               });
            }
         }
         if(exact)
         {
            found = found.filter(function(f:Object, i:int, a:Array):Boolean
            {
               return !f.loose;
            });
         }
         found.sort(byScore);
         for(i = 0; i < found.length; i++)
         {
            found[i] = found[i].item;
         }
         return found;
      }
      
      private static function byScore(a:Object, b:Object) : int
      {
         return b.score != a.score ? b.score - a.score : a.index - b.index;
      }
      
      // whether the last item searchScore matched took a loose match (spread letters, typos)
      private var _searchLoose:Boolean;
      
      // An item against the text typed: 0 when a "+" word leaves it out (searchAdmits) or a word of
      // the name does not match; else 1 and each name word's match (only the name's, owner
      // 2026-11-06: a number is a part of it, a level only "+<number>", a kind only "+<kind>").
      private function searchScore(item:Object) : int
      {
         _searchLoose = false;
         if(!searchAdmits(this._search,item))
         {
            return 0;
         }
         // a renamed item by its stock name and its own together, every word in either, any order
         // ("pkp feather"; item-names.md): the name players give several weapons is a tag
         var name:String = item.name == null ? "" : String(item.name);
         if(item.stockName != null && item.stockName != item.name)
         {
            name = item.stockName + " " + name;
         }
         var best:int = this.nameScore(name);
         var loose:Boolean = _searchLoose;
         // a scope, muzzle device or grip is found by the name of a gun it fits too (the owner,
         // 2026-11-22: "vikhr ... I should see all attachments that fit that weapon")
         if(int(item.category) == ItemCategory.SCOPES)
         {
            for each(var gun:String in this.fitNames(int(item.dictId)))
            {
               var score:int = this.nameScore(gun);
               if(score > best || score == best && score > 0 && loose && !_searchLoose)
               {
                  best = score;
                  loose = _searchLoose;
               }
            }
         }
         _searchLoose = loose;
         return best;
      }

      // The search's score of one name: 0 when a word of the search is not in it; _searchLoose set
      // when a word matched only loosely.
      private function nameScore(text:String) : int
      {
         _searchLoose = false;
         var words:Array = this._search.words;
         var form:Array = this._searchNames[text] as Array;
         if(form == null)
         {
            form = searchForm(text);
            this._searchNames[text] = form;
         }
         var total:int = 1;
         for(var i:int = 0; i < words.length; i++)
         {
            var score:int = wordScore(words[i],form[0],form[1]);
            if(score == 0)
            {
               _searchLoose = false;
               return 0;
            }
            _searchLoose ||= score < MATCH_PART;
            total += score;
         }
         return total;
      }

      // The names of the guns an attachment fits (its card's "Can be installed on"), by its dict id.
      private var _fitNames:Object = {};

      private function fitNames(dictId:int) : Array
      {
         var names:Array = this._fitNames[dictId] as Array;
         if(names == null)
         {
            names = [];
            for each(var weaponId:int in UpgradeWindow.weaponsFor(dictId))
            {
               var description:Object = Boolean(_itemDescriptor) ? _itemDescriptor.getItemDescription(weaponId) : null;
               if(Boolean(description) && Boolean(description.name) && names.indexOf(String(description.name)) == -1)
               {
                  names.push(String(description.name));
               }
            }
            this._fitNames[dictId] = names;
         }
         return names;
      }
      
      // The kinds a "+" word names (SEARCH_KINDS' indexes): a kind's word starts with it.
      private static function searchKinds(word:String) : Array
      {
         var kinds:Array = [];
         if(word.length < SEARCH_KIND_LEAST)
         {
            return kinds;
         }
         if(_kindForms == null)
         {
            _kindForms = [];
            for each(var kind:Object in SEARCH_KINDS)
            {
               var forms:Array = [];
               for each(var name:String in kind.words)
               {
                  forms.push(searchForm(name)[0]);
               }
               _kindForms.push(forms);
            }
         }
         for(var i:int = 0; i < SEARCH_KINDS.length; i++)
         {
            for each(var f:String in _kindForms[i])
            {
               if(f.indexOf(word) == 0)
               {
                  kinds.push(i);
                  break;
               }
            }
         }
         return kinds;
      }

      // Whether the item is of a kind (an index of SEARCH_KINDS).
      private static function isKind(kind:int, item:Object) : Boolean
      {
         var k:Object = SEARCH_KINDS[kind];
         return k.group != null ? item.superCategory == k.group : item.category == k.category;
      }

      // The tip's lists from the list's own items (owner 2026-11-06: "many return nothing and as
      // such should not be mentioned"; "bonuses should be sorted by type"): a word for each bonus
      // some shop or inventory item has (bonusLines; its BonusOrder row's first word, once), by
      // the group of the first item group (SuperCategory: the shop's tab order) whose items have
      // it, in BonusOrder's order within a group; and each kind some item is (its SEARCH_KINDS row's
      // first word), in the table's order. Sets, not counts: an item listed twice (the shop's, once
      // a seller) changes nothing. Made when the items come (setupShopItems, setupInventoryData),
      // not as the player types. A bonus or kind no item has still matches; it is not listed.
      private function listSearchWords() : void
      {
         var wordOf:Object = {};
         var order:Array = [];
         for each(var row:Object in BonusOrder.lines)
         {
            var first:String = bonusWords(row)[0];
            wordOf[row.prop] = first;
            if(order.indexOf(first) == -1)
            {
               order.push(first);
            }
         }
         // a word's group: the lowest SuperCategory of the items that have it
         var group:Object = {};
         var kinds:Array = [];
         var sold:Object = {};
         for each(var items:Array in [this._shopItems,this._inventoryItems])
         {
            for each(var item:Object in items != null ? items : [])
            {
               // the rounds are in no list (checkBaseOptions): no word of theirs
               if(item.superCategory == SuperCategory.AMMO)
               {
                  continue;
               }
               for each(var seller:Object in item.sellers is Array ? item.sellers : [])
               {
                  sold[int(seller.faction_id)] = true;
               }
               for each(var prop:Object in bonusLines(item))
               {
                  var word:String = wordOf[prop.prop_id];
                  if(word != null && (group[word] == null || int(item.superCategory) < group[word]))
                  {
                     group[word] = int(item.superCategory);
                  }
               }
               for(var k:int = 0; k < SEARCH_KINDS.length; k++)
               {
                  if(kinds.indexOf(k) == -1 && isKind(k,item))
                  {
                     kinds.push(k);
                  }
               }
            }
         }
         var bonuses:Array = order.filter(function(w:String, i:int, a:Array):Boolean
         {
            return group[w] != null;
         });
         bonuses.sort(function(a:String, b:String):int
         {
            return group[a] != group[b] ? group[a] - group[b] : order.indexOf(a) - order.indexOf(b);
         });
         kinds.sort(Array.NUMERIC);
         _searchBonusWords = bonuses.map(function(w:String, i:int, a:Array):String
         {
            return "+" + w;
         }).join(" ");
         _searchKindWords = kinds.map(function(kind:int, i:int, a:Array):String
         {
            return "+" + SEARCH_KINDS[kind].words[0];
         }).join(" ");
         var factions:Array = [];
         var tabs:DataProvider = sellersTabPage.dataProvider as DataProvider;
         for(var t:int = 0; tabs != null && t < tabs.length; t++)
         {
            if(sold[int(tabs[t].faction_id)] && tabs[t].name != null)
            {
               factions.push(this.factionWord(String(tabs[t].name),int(tabs[t].faction_id)));
            }
         }
         _searchFactionWords = factions.join(" ");
         this.fillSearchTip();
      }

      // A faction's "+" word for the tip (owner 2026-11-06: "there should be every faction"): the
      // first word of its seller tab's name, from 3 letters on, that names it alone (as searchQuery
      // reads a "+" word: no level, no kind, no other faction: "The Renaissance Army" is
      // +renaissance), lower case.
      private function factionWord(name:String, id:int) : String
      {
         var words:Array = name.split(/[\s"'«»„“”().,:;!?\/-]+/);
         for each(var word:String in words)
         {
            var form:String = searchForm(word)[0];
            if(form.length >= SEARCH_KIND_LEAST && !/^[0-9]+$/.test(form) && searchKinds(form).length == 0 && this.searchFactions(form).join() == String(id))
            {
               return "+" + word.toLowerCase();
            }
         }
         return "+" + String(words[0]).toLowerCase();
      }

      // the tip's lists (listSearchWords): "+word +word …"; "" until the items (and the seller
      // tabs) come
      private var _searchBonusWords:String = "";

      private var _searchKindWords:String = "";

      private var _searchFactionWords:String = "";

      // The tip's rows (SEARCH_TIP: the bonus's first, the faction's in the middle, owner
      // 2026-11-06: "faction is the least interesting one"), each with its list (listSearchWords)
      // under its meaning, dim, no label (owner 2026-11-06: a row and its list read as one), when
      // the list has a word.
      private function fillSearchTip() : void
      {
         if(this._searchTipArea == null)
         {
            return;
         }
         var rows:Array = SEARCH_TIP.map(function(key:String, i:int, a:Array):Array
         {
            return [LocalizationData.getName(key + "_example"),LocalizationData.getName(key)];
         });
         // each list under its row, from the last row up (a splice moves the rows after it)
         var lists:Array = [["st_srp_inventory_search_tip_faction",this._searchFactionWords],["st_srp_inventory_search_tip_bonus",this._searchBonusWords],["st_srp_inventory_search_tip_kind",this._searchKindWords]];
         lists.sort(function(a:Array, b:Array):int
         {
            return SEARCH_TIP.indexOf(b[0]) - SEARCH_TIP.indexOf(a[0]);
         });
         for each(var list:Array in lists)
         {
            if(list[1] != "")
            {
               rows.splice(SEARCH_TIP.indexOf(list[0]) + 1,0,["",list[1],true]);
            }
         }
         // name: the renderer's own text (TextTipRenderer.invalidateData), none beside the rows
         this._searchTipArea.tipData = {name:"",rows:rows};
      }
      
      // The words typed as the search compares them; null when there are none.
      private static function searchWords(text:String) : Array
      {
         var form:Array = searchForm(text == null ? "" : text);
         var letters:String = form[0];
         var starts:Array = form[1];
         var words:Array = [];
         for(var i:int = 0; i < starts.length; i++)
         {
            var word:String = letters.substring(starts[i],i + 1 < starts.length ? starts[i + 1] : letters.length);
            if(word.length > 0)
            {
               words.push(word);
            }
         }
         return words.length > 0 ? words : null;
      }

      // The text typed, read once (docs/notes/item-search.md): a "+" starts a filter word, up to the
      // next space or "+", read in this order: +<number> an item level, +<the start of a kind's word>
      // that kind (searchKinds), +<the start of a seller's name> that faction, any other +<word> a
      // bonus (searchBonuses); the rest is the name's words (searchWords).
      // null: nothing to search.
      private function searchQuery(text:String) : SearchQuery
      {
         var query:SearchQuery = new SearchQuery();
         var plain:Array = [];
         for each(var token:String in (text == null ? "" : text).split(/\s+/))
         {
            var parts:Array = token.split("+");
            plain.push(parts[0]);
            for(var i:int = 1; i < parts.length; i++)
            {
               var word:String = searchForm(parts[i])[0];
               if(word == "")
               {
                  continue;
               }
               if(/^[0-9]+$/.test(word))
               {
                  query.levels.push(int(word));
                  continue;
               }
               var kinds:Array = searchKinds(word);
               if(kinds.length > 0)
               {
                  query.kinds = query.kinds.concat(kinds);
                  continue;
               }
               var factions:Array = this.searchFactions(word);
               if(factions.length > 0)
               {
                  query.factions = query.factions.concat(factions);
               }
               else
               {
                  query.bonuses.push(searchBonuses(word));
               }
            }
         }
         query.words = searchWords(plain.join(" "));
         if(query.words == null)
         {
            query.words = [];
         }
         return query.words.length + query.levels.length + query.kinds.length + query.factions.length + query.bonuses.length > 0 ? query : null;
      }

      // The factions whose name, as the seller tabs show it, has a word starting with the word.
      private function searchFactions(word:String) : Array
      {
         var ids:Array = [];
         var sellers:DataProvider = sellersTabPage.dataProvider as DataProvider;
         for(var i:int = 0; sellers != null && i < sellers.length; i++)
         {
            if(sellers[i].name != null && startsWord(word,searchForm(String(sellers[i].name))))
            {
               ids.push(int(sellers[i].faction_id));
            }
         }
         return ids;
      }

      // A BonusOrder row's English words, small letters: its `words` (the one players type first),
      // then its name's. A "+" word names a bonus by these, whatever the game's language (owner
      // 2026-11-06: the words players use), and the tip lists the first; every property a card
      // shows has a row, so a new one is in the search with no edit here.
      private static function bonusWords(row:Object) : Array
      {
         return String(row.words + " " + row.name).toLowerCase().match(/[a-z]+/g);
      }

      // The bonuses a word names: the properties (by id, a set) whose card name (in the game's
      // language) or English words (bonusWords) have a word starting with it.
      private static function searchBonuses(word:String) : Object
      {
         var texts:Object = {};
         var descriptor:PropertiesDescriptor = PropertiesDescriptor.getPropertiesDescriptor("properties");
         for each(var description:Object in descriptor != null ? descriptor.descriptions() : [])
         {
            texts[description.prop_id] = description.prop_name != null ? String(description.prop_name) : "";
         }
         for each(var row:Object in BonusOrder.lines)
         {
            texts[row.prop] = (texts[row.prop] != null ? texts[row.prop] + " " : "") + bonusWords(row).join(" ");
         }
         var ids:Object = {};
         for(var id:String in texts)
         {
            if(startsWord(word,searchForm(texts[id])))
            {
               ids[id] = true;
            }
         }
         return ids;
      }

      // Whether the item has what the "+" words ask: a level of theirs, a kind of theirs, a seller of
      // theirs, and each bonus word's bonus among its bonus lines (bonusLines: rolled or built-in,
      // no defect, no line worse than none).
      private static function searchAdmits(query:SearchQuery, item:Object) : Boolean
      {
         if(query.levels.length > 0 && query.levels.indexOf(int(item.equipmentLevel)) == -1)
         {
            return false;
         }
         if(query.kinds.length > 0 && !query.kinds.some(function(kind:int, i:int, a:Array):Boolean
         {
            return isKind(kind,item);
         }))
         {
            return false;
         }
         if(query.factions.length > 0 && !(item.sellers is Array && (item.sellers as Array).some(function(seller:Object, i:int, a:Array):Boolean
         {
            return query.factions.indexOf(int(seller.faction_id)) != -1;
         })))
         {
            return false;
         }
         for each(var ids:Object in query.bonuses)
         {
            if(!hasBonus(item,ids))
            {
               return false;
            }
         }
         return true;
      }

      private static function hasBonus(item:Object, ids:Object) : Boolean
      {
         for each(var prop:Object in bonusLines(item))
         {
            if(ids[prop.prop_id])
            {
               return true;
            }
         }
         return false;
      }

      // What an item's place in the list is decided by (ApplyInventoryFilter: its order LIST_ORDER,
      // checkBaseOptions's fields).
      private static function listKey(item:ItemData) : String
      {
         var key:Array = [];
         for each(var field:String in LIST_ORDER)
         {
            key.push(item[field]);
         }
         key.push(item.oneHanded,item.descriptor,item.canBuy,item.enabled);
         return key.join(",");
      }

      // An item's bonus lines' kinds, which the search's words are made of.
      private static function bonusKey(item:Object) : String
      {
         return bonusLines(item).map(function(prop:Object, i:int, a:Array):String
         {
            return String(prop.prop_id);
         }).sort().join(",");
      }

      // An item's bonus lines: its modifications' (rolled, built-in, the defaults), each
      // only when it helps: the card shows it green (ModificationRolls.style, not red: a value
      // worse than none, as a weapon's built-in "Movement speed -5%" or a weight's +2 kg, is no
      // bonus; owner 2026-11-06).
      private static function bonusLines(item:Object) : Array
      {
         var lines:Array = [];
         var descriptor:PropertiesDescriptor = PropertiesDescriptor.getPropertiesDescriptor("properties");
         for each(var modifier:Object in item.modifiers is Array ? item.modifiers : [])
         {
            for each(var prop:Object in modifier.props)
            {
               if(descriptor != null && descriptor.knows(prop.prop_id) && ModificationRolls.style(descriptor.getPropertyDescription(prop.prop_id),prop.prop_id,ModificationRolls.value(prop)) != "red")
               {
                  lines.push(prop);
               }
            }
         }
         return lines;
      }

      // Whether a word starts a word of a text as the search compares it (searchForm).
      private static function startsWord(word:String, form:Array) : Boolean
      {
         for each(var at:int in form[1])
         {
            if(String(form[0]).substr(at,word.length) == word)
            {
               return true;
            }
         }
         return false;
      }
      
      // A text as the search compares it: [its letters and digits (SEARCH_LETTERS), where each
      // word starts in them].
      private static function searchForm(text:String) : Array
      {
         var letters:String = "";
         var starts:Array = [];
         var inWord:Boolean = false;
         for(var i:int = 0; i < text.length; i++)
         {
            var code:int = text.charCodeAt(i);
            if(code >= 0x41 && code <= 0x5A || code >= 0xC0 && code <= 0xDE && code != 0xD7 || code >= 0x410 && code <= 0x42F)
            {
               code += 0x20;
            }
            else if(code >= 0x400 && code <= 0x40F)
            {
               code += 0x50;
            }
            else if(code == 0x490)
            {
               code = 0x491;
            }
            var letter:String = String.fromCharCode(code);
            var latin:* = SEARCH_LETTERS[letter];
            if(latin == null)
            {
               var digitOrLetter:Boolean = code >= 0x30 && code <= 0x39 || code >= 0x61 && code <= 0x7A || code >= 0xC0 && code != 0xD7 && code != 0xF7 && !(code >= 0x2000 && code <= 0x206F) && code != 0x2116;
               if(!digitOrLetter)
               {
                  inWord = false;
                  continue;
               }
               latin = letter;
            }
            if(!inWord)
            {
               starts.push(letters.length);
               inWord = true;
            }
            letters += latin;
         }
         return [letters,starts];
      }
      
      // One word typed against a name's letters (MATCH_*); 0: no match.
      private static function wordScore(word:String, letters:String, starts:Array) : int
      {
         var at:int = letters.indexOf(word);
         if(at != -1)
         {
            // the best of its places: a word's start (the name's own the best), a whole word more
            var best:int = MATCH_PART;
            for(; at != -1; at = letters.indexOf(word,at + 1))
            {
               if(starts.indexOf(at) != -1)
               {
                  var end:int = at + word.length;
                  var whole:Boolean = end == letters.length || starts.indexOf(end) != -1;
                  best = Math.max(best,(at == 0 ? MATCH_START : MATCH_WORD) + (whole ? MATCH_WHOLE : 0));
               }
            }
            return best;
         }
         if(word.length >= SEARCH_SPREAD)
         {
            var span:int = spreadSpan(word,letters);
            if(span != -1 && span <= word.length * SEARCH_SPREAD_MOST)
            {
               return Math.max(MATCH_SPREAD_LEAST,MATCH_SPREAD - (span - word.length));
            }
         }
         if(word.length >= SEARCH_TYPO)
         {
            var typos:int = typoCount(word,letters,word.length >= SEARCH_TYPO_TWO ? 2 : 1);
            if(typos != -1)
            {
               return MATCH_TYPO - typos * MATCH_TYPO_EACH;
            }
         }
         return 0;
      }
      
      // The shortest stretch of the letters that holds the word's letters in order; -1: none does.
      private static function spreadSpan(word:String, letters:String) : int
      {
         var best:int = -1;
         var first:String = word.charAt(0);
         for(var from:int = letters.indexOf(first); from != -1; from = letters.indexOf(first,from + 1))
         {
            var at:int = from;
            for(var k:int = 1; k < word.length && at != -1; k++)
            {
               at = letters.indexOf(word.charAt(k),at + 1);
            }
            if(at == -1)
            {
               // a later start finds the rest no sooner
               break;
            }
            if(best == -1 || at - from + 1 < best)
            {
               best = at - from + 1;
            }
         }
         return best;
      }
      
      // The fewest typos (a letter wrong, missing, extra, or two swapped) that make the word a part
      // of the letters, when at most `most`; -1 otherwise.
      private static function typoCount(word:String, letters:String, most:int) : int
      {
         var m:int = word.length;
         var n:int = letters.length;
         var i:int;
         var j:int;
         var missing:int = 0;
         for(i = 0; i < m; i++)
         {
            if(letters.indexOf(word.charAt(i)) == -1 && ++missing > most)
            {
               return -1;
            }
         }
         // rows of the edit distance from the word's first i letters to a part of the letters
         // ending at j (a part may start anywhere: row 0 is all 0)
         var before:Array = new Array(n + 1);
         var last:Array = new Array(n + 1);
         var row:Array = new Array(n + 1);
         for(j = 0; j <= n; j++)
         {
            last[j] = 0;
         }
         for(i = 1; i <= m; i++)
         {
            row[0] = i;
            var least:int = i;
            var w:int = word.charCodeAt(i - 1);
            for(j = 1; j <= n; j++)
            {
               var t:int = letters.charCodeAt(j - 1);
               var d:int = last[j - 1] + (w == t ? 0 : 1);
               if(last[j] + 1 < d)
               {
                  d = last[j] + 1;
               }
               if(row[j - 1] + 1 < d)
               {
                  d = row[j - 1] + 1;
               }
               if(i > 1 && j > 1 && w == letters.charCodeAt(j - 2) && word.charCodeAt(i - 2) == t && before[j - 2] + 1 < d)
               {
                  d = before[j - 2] + 1;
               }
               row[j] = d;
               if(d < least)
               {
                  least = d;
               }
            }
            if(least > most)
            {
               return -1;
            }
            var spare:Array = before;
            before = last;
            last = row;
            row = spare;
         }
         var result:int = most + 1;
         for(j = 0; j <= n; j++)
         {
            if(last[j] < result)
            {
               result = last[j];
            }
         }
         return result <= most ? result : -1;
      }
      
      private function showCompareCheckbox(e:ButtonEvent) : void
      {
         AllOW_COMPARE = this.checkboxCompareItems.selected;
      }
      
      private function onItemDoubleClick(e:ListEvent) : void
      {
         if(DeskMode.on) return;
         trace("onItemDoubleClick::DOUBLE_CLICK");
         if(this.editingReticle || itemsTileList.enabled == false)
         {
            return;
         }
         var item:ItemData = e.itemData as ItemData;
         // the shooting range's sandbox takes every double click (an attachment into its slot, for
         // nothing); nothing is worn or bought
         if(UpgradeWindow.sandboxTakes(item))
         {
            return;
         }
         // The craft list owns this click even if a result just arrived. Never
         // equip or buy the item underneath the upgrade window.
         var craft:MessageCraftItem = this.findCraftWindow();
         if(craft != null)
         {
            if(e.buttonIdx == MouseEventEx.LEFT_BUTTON)
            {
               this.placeCraftItem(item,craft,false);
            }
            return;
         }
         var itemAvailable:Boolean = item.descriptor == ItemPlace.INVENTORY;
         var pp:ILocalPlayerProfile;
         var availableSlots:uint;
         var newSlot:int;
         var id:uint;
         var profile:uint;
         var dict_id:uint;
         var targetSlot:uint;
         var _relocateArray:Array;
         if(itemAvailable)
         {
            // the upgrade window open: a camouflage, a decal or a scope goes into its slot there,
            // as a drop on it would
            if(UpgradeWindow.attach(item))
            {
               return;
            }
            if((item) && item.isStack == false)
            {
               this.wearElement(item);
            }
            else
            {
               pp = parent["player_profile"];
               availableSlots = pp.paperDoll.hasAgreements(item.category);
               // a pocket item goes into its own pocket, else the next free one, and fills it; with
               // every pocket taken by other items the player picks the one to replace
               if(availableSlots > 1 && pp.paperDoll.pocketOf(item.dictId) == -1)
               {
                  (e.itemRenderer as IInventoryItemRenderer).startItemDrag();
               }
               else if(availableSlots >= 1)
               {
                  newSlot = pp.paperDoll.getSlot(item,true);
                  trace("newSlot:",newSlot);
                  if(newSlot != -1)
                  {
                     id = item.itemId;
                     profile = (pp.profileId);
                     dict_id = item.dictId;
                     targetSlot = (newSlot);
                     _relocateArray = [Relocation.move(profile,id,dict_id,item.descriptor,targetSlot,newSlot >= ProfileSlot.QUICK_1 && newSlot <= ProfileSlot.QUICK_6 ? LocalPaperDoll.pocketUnits(item) : 1)];
                     pp.relocate(_relocateArray);
                  }
               }
               else
               {
                  return;
               }
            }
         }
         // the upgrade window open: an attachment's shop entry is bought into its slot there
         else if(!UpgradeWindow.buyAttachment(item))
         {
            this.buyElement();
         }
      }
      
      private function onBtnSelectAllClick(e:MouseEvent) : void
      {
         trace("onBtnSelectAllClick::DOUBLE_CLICK");
         optionControl.checkbox_all_traders.selected = true;
         optionControl.dispatchEvent(new ListEvent(ListEvent.INDEX_CHANGE));
      }
      
      protected function updateTileListSize(e:Event = null) : void
      {
         this.onFilterShowed();
      }
      
      protected function onFilterShowed(e:Event = null) : void
      {
         if(DeskMode.on) return;
         var pos:int = Math.max(optionControl.y,217 - 116);
         var newHeight:int = 600 - SEARCH_ROW;
         itemsTileList.height = newHeight;
         trace("onFilterShowed::",optionControl.y,newHeight,newHeight / itemsTileList.rowHeight,int(newHeight / itemsTileList.rowHeight) * itemsTileList.rowHeight);
         scrollBar.setSize(scrollBar.width,newHeight - 8);
         addChild(black_gradient);
         if(this._searchBox != null)
         {
            this.placeSearch();
            setChildIndex(this._searchBox,numChildren - 1);
            setChildIndex(this._searchIcon,numChildren - 1);
            if(this._searchTip.parent == this)
            {
               setChildIndex(this._searchTip,numChildren - 1);
            }
         }
         if(this._ownedToggle != null)
         {
            setChildIndex(this._ownedToggle,numChildren - 1);
         }
      }
      
      
      protected function onMouseItemClick(e:MouseEventEx) : void
      {
         if(DeskMode.on) return;
         var activeItem:DragSlot = e.target as DragSlot;
         trace("onMouseItemClick:::",itemsTileList.selectedIndex,e.target,e.currentTarget,(activeItem) ? activeItem.enabled : "null");
         if(!enabled || e.buttonIdx == MouseEventEx.LEFT_BUTTON || itemsTileList.enabled == false)
         {
            return;
         }
         this.showContextMenu(activeItem);
      }
      
      public function showContextMenu(activeItem:DragSlot) : void
      {
         if(!activeItem || !activeItem.data)
         {
            return;
         }
         var itemData:ItemData = activeItem.data as ItemData;
         if(this.editingReticle)
         {
            if(this.reticleOffer(itemData as ItemData))
            {
               this.showWindowMenu(itemData,null,null,this._reticleEditor);
            }
            else if(itemData && itemData.descriptor <= ItemPlace.INVENTORY && itemData.reticle && this.owns(itemData.itemId))
            {
               this.showWindowMenu(this.getInventoryItem(itemData.itemId),null,null,this._reticleEditor);
            }
            return;
         }
         var options:Array;
         var itemAvailable:Boolean;
         var owned:Boolean;
         var rerollable:Boolean;
         var br:Boolean;
         var modifiersLength:uint;
         var i:uint;
         var modifier:Object;
         // A window working on the inventory (craft, upgrade) has its own
         // menu while it is open, whatever the inventory's lock says (the
         // server locks and unlocks it around every buy and sell).
         var craft:MessageCraftItem = this.findCraftWindow();
         var upgrade:UpgradeWindow = this.findUpgradeWindow();
         // the shooting range's sandbox: no Buy, Sell or anything else for what it lists
         if(RangeSandbox.isOpen)
         {
            return;
         }
         // Choosing a weapon at the desk goes straight to its attachments.
         if(DeskMode.on)
         {
            return;
         }
         if(craft != null || upgrade != null)
         {
            this.showWindowMenu(itemData,craft,upgrade);
            return;
         }
         if(this._inventoryLocked)
         {
            return;
         }
         trace("itemData::",itemData.enabled);
         _menuItem = itemData;
         // The entries; a shop entry the account cannot buy (locked at its seller) gets only the
         // shooting range's (below).
         options = [];
         if((itemData) && (itemData.enabled || this.buyable(itemData)))
         {
            itemAvailable = itemData.descriptor <= ItemPlace.INVENTORY && itemData.enabled;
            // Repair, Modification, Upgrade and Attachments: only for an item the account owns
            // (the server refuses any other)
            owned = this.owns(itemData.itemId);
            if(itemAvailable)
            {
               if(!itemData.isStack && itemData.enabled)
               {
                  if(!itemData.equipped && itemData.superCategory != SuperCategory.UPGRADES)
                  {
                     if(itemData.descriptor == ItemPlace.INVENTORY)
                     {
                        options.push({
                           name:LocalizationData.getName("wear"),
                           click_function:this.wearItem
                        });
                     }
                     else
                     {
                        options.push({
                           name:LocalizationData.getName("drop"),
                           click_function:(activeItem as IPaperDollSlot).dropSlot
                        });
                     }
                  }
                  if(this.setMoves(itemData).length != 0)
                  {
                     options.push({
                        name:LocalizationData.getName("st_srp_wear_set"),
                        click_function:this.wearSet
                     });
                  }
                  // No Fix entry: srp has no repair (the owner, 2026-11-08).
                  rerollable = false;
                  br = false;
                  if((itemData.modifiers))
                  {
                     modifiersLength = itemData.modifiers.length;
                     for(i = 0; i < modifiersLength; i++)
                     {
                        modifier = itemData.modifiers[i];
                        if(Boolean(modifier) && modifier.state == ModificationState.MODIFICATION && !modifier.isDefault)
                        {
                           rerollable = true;
                           break;
                        }
                     }
                  }
                  if(owned && (rerollable || itemData.reticle != null))
                  {
                     options.push({
                        name:LocalizationData.getName("btn_reroll_label"),
                        click_function:itemData.reticle ? function(e:* = null):void { editReticle(itemData as ItemData); } : this.upgradeItem
                     });
                  }
                  if(owned && UpgradeWindow.isUpgradeable(itemData))
                  {
                     if(!UpgradeWindow.isWeaponCategory(int(itemData.category)))
                     {
                        options.push({
                           name:LocalizationData.getName("btn_upgrade_label"),
                           click_function:this.upgradeElelemnt
                        });
                     }
                     else
                     {
                        // a weapon: its window's two pages, each its own entry (the owner, 2026-11-22)
                        if(UpgradeWindow.hasAttachments(int(itemData.dictId)))
                        {
                           options.push({
                              name:LocalizationData.getName("scope_window_title"),
                              click_function:this.attachmentsElement
                           });
                        }
                        if(UpgradeWindow.hasAppearance(itemData))
                        {
                           options.push({
                              name:LocalizationData.getName("btn_upgrade_label"),
                              click_function:this.appearanceElement
                           });
                        }
                     }
                  }
               }
            }
            // The Keeper's visor closed or open (docs/notes/visor-switch.md).
            if(itemAvailable && owned && formLabel(int(itemData.dictId)) != null)
            {
               options.push({
                  name:LocalizationData.getName(formLabel(int(itemData.dictId))),
                  click_function:this.switchForm
               });
            }
            if(ItemFactory.isItemCraftable(itemData) && itemAvailable && owned)
            {
               options.push({
                  name:LocalizationData.getName("craft"),
                  click_function:this.craftElement
               });
            }
            trace("IL::context:",itemData.name,itemData.canBuy,itemData.descriptor,itemData.enabled,itemData.cost);
            if((itemData) && this.buyable(itemData))
            {
               if(itemData.isStack || !itemData.isStack && (!itemData.rank || itemAvailable))
               {
                  trace("addBuyOPtion");
                  options.push({
                     name:LocalizationData.getName("buy"),
                     click_function:this.buyMenuItem
                  });
               }
            }
            // Sell: every owned item, a row of the inventory or a kit's item, in the inventory and in
            // the shop alike (the owner, 2026-11-27: "when in shop rmb on equipment there is no sell
            // button"; the shop shows the kits since shop-character-menu.md, and the menu left Sell
            // out there). A shop entry or a bundle (not owned: the shop's list holds only those)
            // offers Buy only. An item a kit wears is sold as from the inventory: the server takes
            // it off every kit (rules::sell), and the sale's question names the loadouts using it.
            // A round is no one's to sell (docs/notes/ammo.md).
            if(owned && itemData.descriptor <= ItemPlace.INVENTORY && itemData.superCategory != SuperCategory.AMMO)
            {
               options.push({
                  name:LocalizationData.getName("sell"),
                  click_function:this.sellMenuItem
               });
            }
         }
         if(itemData && this.offersRange(itemData))
         {
            options.push({
               name:LocalizationData.getName("st_srp_range_go"),
               click_function:this.goToRange
            });
         }
         if((options.length))
         {
            SrvContextMenu.show(options,0,0,this);
         }
      }

      // "Go to shooting range" (survarium.range): on every weapon that is no stack, owned or not,
      // while the player can go (RangeEntry.offered, the owned workshop's button's gate too).
      private function offersRange(item:ItemData) : Boolean
      {
         return RangeEntry.offered(item);
      }

      private function ownedWeapon(item:ItemData) : Boolean
      {
         return item.descriptor <= ItemPlace.INVENTORY && this.owns(item.itemId);
      }

      // The menu's "Go to shooting range": the weapon is handed on (RangeEntry.CHOSEN) for the
      // workshop's sandbox, an owned one as the inventory's item (what it wears is the sandbox's
      // start). Nothing is sent.
      protected function goToRange(event:Event = null) : void
      {
         var item:ItemData = this._menuItem;
         if(item == null || !(DeskMode.on || RangeLaunch.canGo()))
         {
            return;
         }
         dispatchEvent(new RangeEntry(RangeEntry.CHOSEN,this.ownedWeapon(item) ? this.getInventoryItem(item.itemId) : item));
      }

      // The rounds a weapon takes (docs/notes/ammo.md: every account's, in the inventory's push),
      // their dict ids ascending: the shooting range sandbox's choice.
      public function roundsFor(weaponDictId:int) : Array
      {
         var rounds:Array = [];
         for each(var item:ItemData in this._inventoryItems)
         {
            if(item != null && item.superCategory == SuperCategory.AMMO && ItemFactory.getPair(int(item.dictId),weaponDictId) && rounds.indexOf(int(item.dictId)) == -1)
            {
               rounds.push(int(item.dictId));
            }
         }
         rounds.sort(Array.NUMERIC);
         return rounds;
      }
      
      protected function changeActiveItems(e:Event) : void
      {
         _activeItems = mainTabBar.selectedIndex;
         this.handleLockedWindow();
         this.changeInventoryFilterFromFilters(null);
      }
      
      protected function changeInventoryFilterFromSeller(e:Event) : void
      {
         trace("changeInventoryFilterFromSeller::-1");
         itemsTileList.selectedIndex = -1;
         itemsTileList.validateNow();
         this.changeInventoryFilterFromFilters(null);
      }
      
      override protected function changeInventoryFilterFromFilters(e:Event) : void
      {
         if(DeskMode.on)
         {
            this.deskRows();
            scrollBar.position = 0;
            return;
         }
         var supper:Array = optionControl.getSelectedIndexes();
         var filterOptions:Object = optionControl.getFilterOptions();
         var allFaction:Boolean = (filterOptions.allTraders);
         trace("fromFilter",supper,"|",sellersTabPage.selectedIndex,allFaction,sellersTabPage.mouseEnabled);
         if(allFaction && sellersTabPage.mouseEnabled)
         {
            sellersTabPage.enabled = false;
         }
         else if(!allFaction && !sellersTabPage.mouseEnabled)
         {
            sellersTabPage.enabled = true;
         }
         if((sellersTabPage.dataProvider[sellersTabPage.selectedIndex]))
         {
            this.ApplyInventoryFilter(supper,inventoryTabPage.selectedIndex,sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id,filterOptions);
         }
      }
      
      override protected function changeInventoryFilter(e:Event) : void
      {
         if(DeskMode.on) return;
         super.changeInventoryFilter(e);
         var supper:Array = optionControl.getSelectedIndexes();
         optionControl.reset(false);
         var filterOptions:Object = optionControl.getFilterOptions();
         this.ApplyInventoryFilter(supper,inventoryTabPage.selectedIndex,sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id,filterOptions);
      }
      
      protected function sellAll(e:ButtonEvent) : void
      {
         var dataProvider:Array = (itemsTileList.dataProvider as DataProvider).slice();
         var itemsCount:int = (dataProvider.length);
         for(var i:uint = 0; i < itemsCount; i++)
         {
            var itemData:ItemData;
            itemData = dataProvider[i] as ItemData;
            if((itemData))
            {
               // shown at once (lobby-prediction.md): a step of each, a quarter of its cost
               LocalPlayerProfile.sell(uint(itemData.itemId),1,uint(uint(itemData.cost) / ItemPrice.SELL_DIVISOR),itemData.isStack,uint(itemData.clipSize));
            }
         }
      }
      
      protected function checkReskin(e:Event) : void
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
      
      public function filterItems(value:Array) : void
      {
         _filterItems = value;
         var supper:Array = optionControl.getSelectedIndexes();
         var filterOptions:Object = optionControl.getFilterOptions();
         var seller:int = sellersTabPage.selectedIndex != -1 ? (sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id) : Faction.NONE;
         this.ApplyInventoryFilter(supper,inventoryTabPage.selectedIndex,seller,filterOptions);
      }
      
      public function filterItem(itemDictId:int) : void
      {
         _filterDictId = itemDictId;
         if(itemDictId == -1)
         {
            _craftSlotted = [];
         }
         var supper:Array = optionControl.getSelectedIndexes();
         var filterOptions:Object = optionControl.getFilterOptions();
         var seller:int = sellersTabPage.selectedIndex != -1 ? (sellersTabPage.dataProvider[sellersTabPage.selectedIndex].faction_id) : Faction.NONE;
         trace("filterItem::",this._filterDictId,inventoryTabPage.selectedIndex);
         this.ApplyInventoryFilter(supper,this._filterDictId != -1 ? SuperCategory.ALL : (inventoryTabPage.selectedIndex),seller,filterOptions);
         if((itemDictId))
         {
            _filterselectedId = itemsTileList.selectedIndex;
         }
         else
         {
            itemsTileList.selectedIndex = this._filterselectedId;
         }
      }
      
      protected function filterInventoryItems() : void
      {
         var inventoryCount:uint = this._inventoryItems.length;
         var filtered:Object = new Object();
         var filteredItems:Array = [];
         for(var i:uint = 0; i < inventoryCount; i++)
         {
            var itemData:ItemData;
            var isFiltered:Boolean;
            itemData = this._inventoryItems[i];
            isFiltered = !filtered[itemData.dictId] && this._filterItems.indexOf(itemData.dictId) != -1;
            if(isFiltered)
            {
               filtered[itemData.dictId] = true;
               filteredItems.push(itemData);
            }
         }
         filteredItems.sortOn(["buyValue","superCategory","category","dictId","rank","value","factionId"],Array.NUMERIC);
         trace("fillItems::",filteredItems.length);
         itemsTileList.dataProvider = new DataProvider(filteredItems);
         itemsTileList.validateNow();
         this.tellNear();
      }
      
      protected function ApplyInventoryFilter(categoryes:Array = null, category:uint = SuperCategory.ALL, seller:int = Faction.NONE, options:Object = null) : void
      {
         if(DeskMode.on)
         {
            this.deskRows();
            scrollBar.position = 0;
            return;
         }
         function sortItems(inventory:Array, shop:Array):void
         {
            // the shop's entries; while the upgrade window is open for a weapon, in the inventory
            // too, those of the attachments that fit it (UpgradeWindow.offersToBuy)
            shopCount = shop.length;
            // the shooting range's sandbox: a shop entry only of what is not owned (one tile a kind)
            var listed:Object = {};
            if(UpgradeWindow.sandboxOpen)
            {
               for each(var shown:ItemData in filteredItems)
               {
                  listed[shown.dictId] = true;
               }
            }
            for(i = 0; i < shopCount; ++i)
            {
               itemData = shop[i];
               if((shopFilter || UpgradeWindow.offersToBuy(itemData)) && !inventoryDict[itemData.dictId] && !listed[itemData.dictId])
               {
                  filteredItems.push(itemData);
               }
            }
            shop.length = 0;
            filteredItems.sortOn(LIST_ORDER,Array.NUMERIC);
         }
         function isEnabled(value:ItemData):Boolean
         {
            if(value.descriptor == ItemPlace.INVENTORY || value.canBuy)
            {
               return true;
            }
            return false;
         }
         function isStacked(value:ItemData):Boolean
         {
            if(value.isStack && value.value == 0 && value.descriptor != ItemPlace.SHOP && value.descriptor != ItemPlace.BUNDLE)
            {
               return false;
            }
            return true;
         }
         function isSeller(data:Object, value:int):Boolean
         {
            var i:int;
            if(value != Faction.ANY)
            {
               return value == seller;
            }
            if(data.sellers is Array)
            {
               for(i = 0; i < data.sellers.length; i++)
               {
                  if(seller == data.sellers[i].faction_id)
                  {
                     return true;
                  }
               }
            }
            return false;
         }
         // A round is in no list, the search's either: every account has every round, chosen in a
         // kit's ammo window (docs/notes/ammo.md).
         function checkBaseOptions(value:ItemData):Boolean
         {
            if(value.superCategory == SuperCategory.AMMO)
            {
               return false;
            }
            // the shooting range's sandbox lists every attachment that fits, whoever sells it
            if(UpgradeWindow.sandboxLists(value))
            {
               return true;
            }
            var isWeapon:Boolean = options.weapons == WeaponHands.ALL || ItemFactory.getCategory(value.category) != SuperCategory.WEAPONS || (value.oneHanded && options.weapons == WeaponHands.ONE_HANDED || value.oneHanded == false && options.weapons == WeaponHands.TWO_HANDED);
            return (options.allTraders || isSeller(value,value.factionId)) && isWeapon && (isStacked(value)) && (!options.onlyEnabled || (isEnabled(value))) && !leftOutAsOwned(value) && UpgradeWindow.listsItem(value);
         }
         if(this.editingReticle) return;
         var leftOutAsOwned:Function = this.hiddenAsOwned;
         if((this._filterItems))
         {
            this.filterInventoryItems();
            return;
         }
         var currentItems:Array = this._activeItems == InventoryTab.SHOP ? this._shopItems : this._inventoryItems;
         var sellerId:int;
         var filteredItems:Array;
         stackTrace("ApplyInventoryFilter");
         trace("ApplyInventoryFilter",(currentItems) ? currentItems.length : "no_items","cat::",category,options.onlyEnabled,this._filterDictId,seller);
         if(currentItems == null)
         {
            return;
         }
         filteredItems = new Array();
         var filteredItemsShop:Array = new Array();
         var inventoryCount:uint = this._inventoryItems.length;
         var shopCount:uint;
         var inventoryDict:Dictionary;
         shopCount = this._shopItems.length;
         inventoryDict = new Dictionary();
         var shopDict:Dictionary = new Dictionary();
         var itemData:ItemData;
         var relativeItem:ItemData;
         var i:uint;
         var shopFilter:Boolean;
         sellerId = (options.allTraders) ? Faction.ANY : seller;
         shopFilter = options.shopItems == ShopFilter.SHOP_AND_INVENTORY || options.shopItems == ShopFilter.SHOP;
         var inventoryFilter:Boolean = options.shopItems == ShopFilter.SHOP_AND_INVENTORY || options.shopItems == ShopFilter.INVENTORY;
         if(category == SuperCategory.ALL || this._filterDictId != -1)
         {
            if(this._filterDictId == -1)
            {
               for(i = 0; i < shopCount; i++)
               {
                  itemData = this._shopItems[i];
                  if((checkBaseOptions(itemData)))
                  {
                     filteredItemsShop.push(itemData);
                  }
               }
               this.deleteDoubleItems(filteredItemsShop,sellerId,shopDict);
            }
            if(this._filterDictId == -1)
            {
               for(i = 0; i < this._bundleItems.length; i++)
               {
                  itemData = this._bundleItems[i];
                  if(shopFilter && (sellerId == Faction.ANY || sellerId == Faction.NONE))
                  {
                     filteredItems.push(itemData);
                  }
               }
            }
            if(inventoryFilter)
            {
               for(i = 0; i < inventoryCount; i++)
               {
                  itemData = this._inventoryItems[i];
                  // The craft's donors: the server's (another form of the item too); not
                  // one in the window's slots, nor one at the most modifications (craft-menu.md).
                  isFiltered = this._filterDictId == -1 ? checkBaseOptions(itemData) : this.craftCandidate(itemData);
                  if(isFiltered)
                  {
                     relativeItem = shopDict[itemData.dictId];
                     if((relativeItem))
                     {
                        itemData.canBuy = relativeItem.canBuy;
                        itemData.unlockLevelLabel = relativeItem.unlockLevelLabel;
                        itemData.lockText = relativeItem.lockText;
                     }
                     if((itemData.isStack || !itemData.rank) && itemData.canBuy)
                     {
                        inventoryDict[itemData.dictId] = true;
                     }
                     filteredItems.push(itemData);
                  }
               }
            }
            sortItems(filteredItems,filteredItemsShop);
            filteredItems = this.searchItems(filteredItems);
            trace("fillItems::",filteredItems.length);
            itemsTileList.dataProvider = new DataProvider(filteredItems);
            itemsTileList.validateNow();
            this.tellNear();
            return;
         }
         var fullCheck:Boolean = !(categoryes == null || categoryes.length == 0);
         var isFiltered:Boolean;
         var j:uint;
         var cat:int;
         if(fullCheck)
         {
            for(i = 0; i < shopCount; i++)
            {
               itemData = this._shopItems[i];
               for(j = 0; j < categoryes.length; j++)
               {
                  cat = (categoryes[j]);
                  if(cat == UpgradeWindow.filterCategory(itemData) && (checkBaseOptions(itemData)))
                  {
                     filteredItemsShop.push(itemData);
                     break;
                  }
               }
            }
            this.deleteDoubleItems(filteredItemsShop,sellerId,shopDict);
            if(inventoryFilter)
            {
               for(i = 0; i < inventoryCount; i++)
               {
                  itemData = this._inventoryItems[i];
                  for(j = 0; j < categoryes.length; j++)
                  {
                     cat = (categoryes[j]);
                     if(cat == UpgradeWindow.filterCategory(itemData) && (checkBaseOptions(itemData)))
                     {
                        relativeItem = shopDict[itemData.dictId];
                        if((relativeItem))
                        {
                           itemData.canBuy = relativeItem.canBuy;
                           itemData.unlockLevelLabel = relativeItem.unlockLevelLabel;
                           itemData.lockText = relativeItem.lockText;
                        }
                        if((itemData.isStack || !itemData.rank) && itemData.canBuy)
                        {
                           inventoryDict[itemData.dictId] = true;
                        }
                        filteredItems.push(itemData);
                        break;
                     }
                  }
               }
            }
         }
         else
         {
            for(i = 0; i < shopCount; i++)
            {
               itemData = this._shopItems[i];
               if(category == ItemFactory.filterGroup(itemData.category) && (checkBaseOptions(itemData)))
               {
                  filteredItemsShop.push(itemData);
               }
            }
            this.deleteDoubleItems(filteredItemsShop,sellerId,shopDict);
            if(inventoryFilter)
            {
               for(i = 0; i < inventoryCount; i++)
               {
                  itemData = this._inventoryItems[i];
                  if(category == ItemFactory.filterGroup(itemData.category) && (checkBaseOptions(itemData)))
                  {
                     relativeItem = shopDict[itemData.dictId];
                     if((relativeItem))
                     {
                        itemData.canBuy = relativeItem.canBuy;
                        itemData.unlockLevelLabel = relativeItem.unlockLevelLabel;
                        itemData.lockText = relativeItem.lockText;
                     }
                     if((itemData.isStack || !itemData.rank) && itemData.canBuy)
                     {
                        inventoryDict[itemData.dictId] = true;
                     }
                     filteredItems.push(itemData);
                  }
               }
            }
         }
         sortItems(filteredItems,filteredItemsShop);
         filteredItems = this.searchItems(filteredItems);
         trace("fillItems::",filteredItems.length);
         itemsTileList.dataProvider = new DataProvider(filteredItems);
         itemsTileList.validateNow();
         this.tellNear();
         trace("items:Filled::");
      }
      
      private function craftCandidate(item:ItemData) : Boolean
      {
         return item.rank < ItemRank.MAX && this._craftSlotted.indexOf(item.itemId) == -1 &&
            ItemFactory.isCraftDonor(item.dictId,this._filterDictId);
      }

      // Recheck the account's copy when the menu action runs. The list can
      // refresh or the window can close while the menu is up.
      private function craftChoice(item:ItemData, craft:MessageCraftItem) : ItemData
      {
         if(!item || !craft.choosingItems || this._filterDictId == -1 || item.descriptor > ItemPlace.INVENTORY ||
            !this.owns(item.itemId))
         {
            return null;
         }
         var current:ItemData = this.getInventoryItem(item.itemId);
         return current.enabled && this.craftCandidate(current) ? current : null;
      }

      private function placeCraftItem(item:ItemData, craft:MessageCraftItem, donor:Boolean) : void
      {
         var current:ItemData = this.craftChoice(item,craft);
         if(current)
         {
            dispatchEvent(new Event(HIDE_ITEM_HINT));
            craft.placeItem(current,donor);
         }
      }

      // Fixed slots carry a display copy. Resolve the real account item before offering
      // Buy so the regular price dialog gets the correct model even on an unselected slot.
      public function showAttachmentMenu(item:ItemData, upgrade:UpgradeWindow) : void
      {
         if(item && this.owns(item.itemId))
         {
            this.showWindowMenu(this.getInventoryItem(item.itemId),null,upgrade);
         }
      }

      private function showWindowMenu(item:Object, craft:MessageCraftItem, upgrade:UpgradeWindow, picker:ReticlePanel = null) : void
      {
         if(item == null || !(item.enabled || this.buyable(item)))
         {
            return;
         }
         var owned:Boolean = item.descriptor <= ItemPlace.INVENTORY;
         var held:Boolean = craft != null ? craft.holds(item.itemId) : upgrade != null && item.itemId == upgrade.getItemId();
         var options:Array = [];
         if(craft && this.craftChoice(item as ItemData,craft))
         {
            dispatchEvent(new Event(HIDE_ITEM_HINT));
            options.push({
               name:LocalizationData.getName("st_srp_craft_donor"),
               click_function:function(e:* = null):void
               {
                  placeCraftItem(item as ItemData,craft,true);
               }
            });
         }
         if((picker || upgrade) && owned && item.reticle && item.enabled && this.owns(item.itemId))
         {
            options.push({
               name:LocalizationData.getName("btn_reroll_label"),
               click_function:function(e:* = null):void
               {
                  editReticle(item as ItemData);
               }
            });
         }
         // As the menu's own: Buy for an owned item (the one the window
         // works on too), a stack or an item of no rarity. Sell for every
         // owned item, the window's own too, unless it is the account's last
         // of its kind (a stack always); selling the window's item closes
         // the window, which would name an item no longer owned.
         if(this.buyable(item) && (item.isStack || !item.rank || owned))
         {
            options.push({
               name:LocalizationData.getName("buy"),
               click_function:function(e:* = null):void
               {
                  if(picker && !owned) picker.buy(item as ItemData);
                  else buyFromCraftMenu(item);
               }
            });
         }
         if(owned && (picker || (!this.isShop && (item.isStack || this.ownedCopies(item.dictId) > 1))))
         {
            options.push({
               name:LocalizationData.getName("sell"),
               click_function:function(e:* = null):void
               {
                  sellItem(item.itemId);
                  if(held)
                  {
                     if(craft != null)
                     {
                        craft.dispatchEvent(new Event("closeCraft"));
                     }
                     else
                     {
                        upgrade.dispatchEvent(new Event(Event.CLOSE));
                     }
                  }
               }
            });
         }
         if(options.length > 0)
         {
            SrvContextMenu.show(options,0,0,picker ? picker : (craft != null ? craft : upgrade));
         }
      }

      // The craft window's slots (the item being upgraded, the donor): a click gives Buy, by the
      // list's rule for an owned item, to buy another of the kind without leaving the window
      // (craft-menu.md, "Buy from the slots"). No Sell: the slot's item is the craft's. Not sold:
      // no menu, as in the list.
      public function showCraftSlotMenu(item:Object, craft:MessageCraftItem) : void
      {
         if(item == null || !this.buyable(item))
         {
            return;
         }
         SrvContextMenu.show([{
            name:LocalizationData.getName("buy"),
            click_function:function(e:* = null):void
            {
               buyFromCraftMenu(item);
            }
         }],0,0,craft);
      }

      private function findUpgradeWindow() : UpgradeWindow
      {
         var lobby:LobbyMenu = parent as LobbyMenu;
         if(lobby == null || lobby.modifierWindow == null || !lobby.modifierWindow.visible)
         {
            return null;
         }
         return lobby.modifierWindow;
      }
      
      // Whether the shop sells this item now. An item's own canBuy is copied from
      // the shop only when the list is filtered, so one bought since (in the
      // upgrade window, whose list stays as it is) had none and showed no Buy.
      private function buyable(item:Object) : Boolean
      {
         return item.canBuy || GangShop.getInstance().getItemBuyable(item.dictId);
      }

      // How many items of this kind the account owns.
      private function ownedCopies(dictId:uint) : int
      {
         var count:int = 0;
         for each(var owned:ItemData in this._inventoryItemsDict)
         {
            if(owned != null && owned.dictId == dictId && owned.descriptor <= ItemPlace.INVENTORY)
            {
               count++;
            }
         }
         return count;
      }
      
      private function findCraftWindow() : MessageCraftItem
      {
         var lobby:DisplayObjectContainer = parent;
         if(lobby == null)
         {
            return null;
         }
         for(var i:int = 0; i < lobby.numChildren; i++)
         {
            if(lobby.getChildAt(i) is MessageCraftItem)
            {
               return lobby.getChildAt(i) as MessageCraftItem;
            }
         }
         return null;
      }
      
      // The upgrade window's buy of an attachment's shop entry (UpgradeWindow.buyInto): as the window
      // menu's Buy; `bought(ids)` after the dialog's OK with the guessed ids of the items it made
      // (LocalPlayerProfile.bought; null when it guessed none).
      public function buyForWindow(item:Object, bought:Function) : void
      {
         this.buyFromCraftMenu(item,bought);
      }

      // As the item card's Buy: by the dictionary id, at the shop's price,
      // no seller (the exe fills in the first price record's; Faction.ANY
      // had GangShop.getItemSeller read ItemData.seller, which is no field:
      // 0 in the game too). Started in the window: an item owned already is
      // not asked about (LobbyMenu.try_buy_item). `bought`: try_buy_item's onBought.
      private function buyFromCraftMenu(item:Object, bought:Function = null) : void
      {
         var profile:* = parent != null ? parent["player_profile"] : null;
         if(profile == null)
         {
            return;
         }
         var price:int = item.category == ItemCategory.BUNDLE ? int(item.cost) : int(GangShop.getInstance().getItemPrice(item.dictId));
         GangShop.buyFunction(profile.profileId,item.itemId,item.dictId,item.descriptor,ItemPlace.INVENTORY,1,price,BuyOrigin.UPGRADE,Faction.NONE,null,bought);
      }
   }
}

// The text typed into an item list's search, read once (InventoryList.searchQuery,
// docs/notes/item-search.md). An item is listed when it has one of the levels (when any), is sold by
// one of the factions (when any) and a bonus of each set, is of one of the kinds (when any); then its name's words rank it.
class SearchQuery
{
   // the name's words, as the search compares them (InventoryList.searchWords)
   public var words:Array = [];

   // +<number>: item levels, any of them
   public var levels:Array = [];

   // +<a kind's word>: SEARCH_KINDS' indexes, any of them (an item is one kind)
   public var kinds:Array = [];

   // +<a faction's name>: the faction ids named, any of them
   public var factions:Array = [];

   // +<a bonus>: for each word, the property ids it names (a set); the item has one of each
   public var bonuses:Array = [];
}


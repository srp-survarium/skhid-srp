package
{
   import flash.display.BitmapData;
   import flash.display.Loader;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.events.UncaughtErrorEvent;
   import flash.net.URLRequest;
   import flash.system.ApplicationDomain;
   import flash.system.LoaderContext;

   // The right-click menu's Buy and Sell (InventoryList.showContextMenu, docs/notes/shop-character-menu.md)
   // with the lobby movie's own inventory list, item card, character menu and shop: Buy buys the item
   // the menu was opened on, whatever the list has selected.
   // - a row of the inventory list;
   // - the kit's medkit and rifle in the inventory (the character menu selects the item's row);
   // - the kit's rifle in the shop, whose list holds the shop's entries only, none selected (the
   //   character menu shows there too: shop-character-menu.md);
   // - a bundle whose id is an owned item's id too (a bundle's item id is its bundle id);
   // - a shop entry locked at its seller, the item sold unlocked by another seller (the menu lists
   //   Buy for an item the shop sells at any seller).
   // Each buy is caught at GangShop.buyFunction (LobbyMenu.try_buy_item in the game, which opens
   // the buy dialog).
   // Sell (the owner, 2026-11-27: "when in shop rmb on equipment there is no sell button"): every
   // owned item's menu lists it, in the inventory and in the shop: the kit's weapon, helmet,
   // body armour and medkit in both (not its round, every account's: docs/notes/ammo.md), and in the inventory the rows of a body armour, an artefact, a
   // camouflage and a decal (none of those three goes in a kit: the kit's artefact places are closed
   // placeholders, PaperDollBase.handleQuickSlots); Sell opens the sale's question (MessageAskSell)
   // for that item, at a quarter of its cost. The shop's own entries (a helmet's, a camouflage's, a
   // decal's) list no Sell.
   // Equip whole set (the owner, 2026-12-06; InventoryList.setMoves): the menu of a piece of a set
   // (ArmourSets, here the helmet, the mask, the body armour, a container and the gloves)
   // lists it while another owned piece of the set is not worn; it asks the game for one list of
   // moves: the item the menu was opened on into its own slot (over another copy worn there), each
   // other slot's piece (the set's container over another backpack worn), of its copies the one
   // of the highest grade (a rolled bonus over none), of one grade the one the list shows first;
   // no mask under a helmet form that covers its slot, and no such helmet with the mask's menu.
   // With the set worn no menu lists it.
   // Go to shooting range (docs/notes/shooting-range-menu.md): rangeStep.
   // Prints "INVMENU ..." lines and ends with "INVMENU RESULT pass" or "INVMENU RESULT fail: ...".
   public class InventoryMenuHarness extends Sprite
   {
      private static const RIFLE:int = 9001;

      private static const MEDKIT:int = 9002;

      private static const HELMET:int = 9003;

      private static const ARMOUR:int = 9004;

      private static const AMMO:int = 9005;

      private static const ARTEFACT:int = 9006;

      private static const CAMO:int = 9007;

      private static const DECAL:int = 9008;

      private static const GLOVES:int = 9009;

      // Two containers (the back slot): one of the set (the Pilgrim's, edge_back_6), one of none.
      private static const CONTAINER:int = 9010;

      private static const BACKPACK:int = 9011;

      // A mask of the set (the Heavy armour's armored mask, eq046_bm_mask_10: the mask's slot).
      private static const MASK:int = 9012;

      // A form of the set's helmet that covers the mask's slot (the Keeper's closed helmet).
      private static const CLOSED_HELMET:int = 9013;

      // A second rifle the shop sells only at the locked seller, at a level the account has not
      // reached: no seller sells it unlocked (no Buy at all).
      private static const LOCKED_GUN:int = 9014;

      // What an item costs at the shop (offer), and what it sells for (a quarter: ItemPrice.SELL_DIVISOR).
      private static const COST:int = 100;

      private static const SELL_PRICE:int = 25;

      // A bundle's id, the owned rifle's id too (a bundle's id is its own: 8 and up).
      private static const BUNDLE:int = 11;

      // The rifle's second seller, whose entry the account has not unlocked.
      private static const LOCKED_SELLER:int = 1;

      private var loader:Loader = new Loader();

      private var domain:ApplicationDomain;

      private var lobby:MovieClip;

      private var inventory:*;

      private var card:*;

      private var shop:*;

      private var bought:Array = [];

      // The moves the game was last asked for (the profile's relocate function).
      private var moved:Array = null;

      // The Equip whole set checks (setStep), after the Sell checks.
      private var setAt:int = 0;

      // The shooting range checks (rangeStep), after those.
      private var rangeAt:int = 0;

      private var craftAt:int = 0;
      private var craft:*;

      // The RangeEntry.CHOSEN events the inventory list dispatched (the items' dict and item ids).
      private var unowned:Array = [];

      private var boxes:Sprite;

      // The Sell checks (sellCases), one a step pair: open the menu, then choose Sell.
      private var sells:Array;

      private var sellAt:int = 0;

      // The sale's question last shown, closed a step later (once it has drawn).
      private var asked:* = null;

      private var failures:Array = [];

      private var frames:int = 0;

      private var step:int = 0;

      private var wait:int = 0;

      public function InventoryMenuHarness()
      {
         loader.contentLoaderInfo.addEventListener(Event.INIT,this.loaded);
         loader.contentLoaderInfo.addEventListener("ioError",function(e:Event):void
         {
            finish("fail: " + e);
         });
         // the lobby's own root fails outside the game (no exe): only its classes are used
         loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void
         {
            e.preventDefault();
            if(frames > 0)
            {
               trace("INVMENU error " + e.error);
            }
         });
         loader.load(new URLRequest("lobby_menu.swf"),new LoaderContext(false,new ApplicationDomain()));
      }

      private function C(name:String) : Class
      {
         return domain.getDefinition(name) as Class;
      }

      private function Slot(name:String) : int
      {
         return domain.getDefinition("survarium.constants.ProfileSlot")[name];
      }

      private function Category(name:String) : int
      {
         return domain.getDefinition("survarium.constants.ItemCategory")[name];
      }

      private function loaded(e:Event) : void
      {
         var at:String = "the classes";
         try
         {
            domain = loader.contentLoaderInfo.applicationDomain;
            domain.getDefinition("MainScene").stage = this;
            domain.getDefinition("survarium.data.LocalizationData").setData({buy:"Buy",sell:"Sell",wear:"Wear",drop:"Drop",fix:"Repair",non_faction_items:"Any",item_piece_postfix:" pcs",st_srp_wear_set:"Equip whole set"});
            at = "the icons";
            var Container:Class = C("survarium.data.IconContainer");
            for each(var icons:String in ["weapons","equipment","consumables","decals","camo","factionItemIcons","bundles"])
            {
               new Container(icons,1,1,new BitmapData(1,1,true,0),false,1,0,0,false);
            }
            at = "the items";
            var descriptor:* = new (C("survarium.data.ItemDescriptor"))("inventory-menu-check");
            descriptor.setItemsDictionary([item(RIFLE,Category("ASSAULT_RIFLES"),"Rifle",false),item(MEDKIT,Category("MEDKITS"),"Medkit",true),item(HELMET,Category("HELMETS"),"Helmet",false),item(ARMOUR,Category("BODY_ARMOR"),"Armour",false),item(AMMO,Category("ASSAULT_RIFLE_AMMO"),"Ammo",true),item(ARTEFACT,Category("ARTEFACTS"),"Artefact",false),item(CAMO,Category("CAMOUFLAGES"),"Camo",false),item(DECAL,Category("DECALS"),"Decal",false),item(GLOVES,Category("GLOVES"),"Gloves",false),item(CONTAINER,Category("RIGS"),"Container",false),item(BACKPACK,Category("RIGS"),"Backpack",false),item(MASK,Category("MASKS"),"Mask",false),item(CLOSED_HELMET,Category("HELMETS"),"Closed helmet",false),item(LOCKED_GUN,Category("ASSAULT_RIFLES"),"Locked rifle",false)]);
            at = "the shop";
            var Shop:Class = C("survarium.controls.GangShop");
            shop = new Shop();
            shop.registerItemDescriptor(descriptor);
            // The locked seller's level 5 by its name, as the game gives it: a locked tile shows it.
            shop.setupLevelData([{faction_id:LOCKED_SELLER,level:5,name:"Level 5",reputation:100}]);
            // Each item at seller 0 (always unlocked), the rifle also at a seller's level 5.
            shop.setupShopItems([offer(RIFLE,0,0),offer(MEDKIT,0,0),offer(HELMET,0,0),offer(ARMOUR,0,0),offer(AMMO,0,0),offer(ARTEFACT,0,0),offer(CAMO,0,0),offer(DECAL,0,0),offer(RIFLE,LOCKED_SELLER,5),offer(LOCKED_GUN,LOCKED_SELLER,5)]);
            Shop.buyFunction = this.buy;
            at = "the lobby";
            // The lobby's root as the list and the card find it (parent["player_profile"]).
            lobby = new MovieClip();
            addChild(lobby);
            domain.getDefinition("survarium.controls.SrvContextMenu").registerStage(stage,lobby);
            var profile:* = new (C("SrvLocalPlayerProfile"))();
            profile.setAmmoShare(domain.getDefinition("survarium.ammo.AmmoShareLite").getInstance());
            lobby.player_profile = profile;
            lobby.addChild(profile);
            card = new (C("SrvSelectedItemControl"))();
            lobby.item_control = card;
            inventory = new (C("SrvInventoryReskin"))();
            inventory.name = "inventory_list";
            lobby.inventory_list = inventory;
            lobby.addChild(inventory);
            lobby.addChild(card);
            card.setInventory(inventory);
            inventory.registerItemDescriptor(descriptor);
            profile.registerInventory(inventory);
            profile.paperDoll.ammoControl = new (C("survarium.ammo.AmmoShareControll"))();
            profile.paperDoll.ammoControl.registerInventory(inventory);
            inventory.item_control = card;
            at = "the boxes";
            // The sale's question, the game's own (LobbyMenu registers it as "asks").
            var Message:* = C("survarium.controls.Message");
            boxes = new Sprite();
            lobby.addChild(boxes);
            Message.initStage(boxes);
            // the dimming behind a box (the lobby's own; a closed box takes it away)
            Message.registerBackground(Sprite);
            Message.registerMessage("asks",C("survarium.messages.MessageAskSell"));
            sells = this.sellCases();
            addEventListener(Event.ENTER_FRAME,this.tick);
         }
         catch(err:Error)
         {
            finish("fail: " + at + ": " + err);
         }
      }

      private static function item(dictId:int, category:int, name:String, stack:Boolean) : Object
      {
         return {dictId:dictId,category:category,name:name,level:1,icon_row:1,icon_column:1,is_stack:stack,modifiers:[],item_properties:[]};
      }

      private static function offer(dictId:int, seller:int, level:int) : Object
      {
         return {dictId:dictId,faction_id:seller,level:level,cost:COST,condition_or_stack:10000};
      }

      private static function owned(id:int, dictId:int, value:int, rank:int = 0) : Object
      {
         return {id:id,dictId:dictId,faction_id:0,condition_or_stack:value,modifiers:[],rarity_level:rank,repair_time:0,reroll_time:0,is_attached_to:0};
      }

      private function buy(... args) : Boolean
      {
         trace("INVMENU buy: dict " + args[2] + ", from slot " + args[3] + ", price " + args[6]);
         bought.push(args[2]);
         return true;
      }

      // One step a few frames apart: the list applies a selection and draws its rows when the
      // frame renders, as in the game.
      private function tick(e:Event) : void
      {
         if(++frames < 10 || --wait > 0)
         {
            return;
         }
         wait = 5;
         try
         {
            switch(step++)
            {
               case 0:
                  // The inventory tab, every seller's items: the rifle, a medkit, a helmet.
                  inventory.fillSellers([{faction_id:LOCKED_SELLER,name:"Seller"}]);
                  inventory.sellersTabPage.selectedIndex = 0;
                  inventory.toggleShopMode(false);
                  inventory.filterItems(null);
                  inventory.optionControl.checkbox_all_traders.selected = true;
                  var offers:Array = [];
                  shop.forEachItem(function(entry:*):Boolean
                  {
                     offers.push(entry);
                     return false;
                  });
                  inventory.setupShopItems(offers);
                  // A bundle whose id is an owned item's too (the rifle's).
                  inventory.setupBundleData([{bundle_id:BUNDLE,bundle_icon:0,bundle_name:"Bundle",bundle_descr:"",bundle_properties:[],currency_type:false,cost:500,bundle_items:[]}]);
                  inventory.setupInventoryData([owned(11,RIFLE,10000),owned(12,MEDKIT,3),owned(13,HELMET,10000),owned(14,ARMOUR,10000),owned(15,AMMO,60),owned(16,ARTEFACT,10000),owned(17,CAMO,10000),owned(18,DECAL,10000)]);
                  break;
               case 1:
                  // The kit: the rifle in hand with its ammo, the helmet and the body armour on, the
                  // medkit in the first pocket.
                  lobby.player_profile.paperDoll.setSlotsRestrictions([{slot_id:Slot("HEAD"),category_id:Category("HELMETS")},{slot_id:Slot("BODY"),category_id:Category("BODY_ARMOR")},{slot_id:Slot("WEAPON_1"),category_id:Category("ASSAULT_RIFLES")},{slot_id:Slot("WEAPON_1_AMMO_1"),category_id:Category("ASSAULT_RIFLE_AMMO")},{slot_id:Slot("QUICK_1"),category_id:Category("MEDKITS")}]);
                  lobby.player_profile.fillProfileItems({profileId:1,items:[{itemId:11,slotId:Slot("WEAPON_1"),condition_or_stack:10000},{itemId:15,slotId:Slot("WEAPON_1_AMMO_1"),condition_or_stack:30},{itemId:13,slotId:Slot("HEAD"),condition_or_stack:10000},{itemId:14,slotId:Slot("BODY"),condition_or_stack:10000},{itemId:12,slotId:Slot("QUICK_1"),condition_or_stack:3}],item_slots:4,artifact_slots:0});
                  trace("INVMENU the inventory's rows: " + names());
                  break;
               case 2:
                  rightClick(row(13));
                  break;
               case 3:
                  choose(HELMET,"the helmet's row");
                  kitClick(Slot("QUICK_1"));
                  break;
               case 4:
                  choose(MEDKIT,"the kit's medkit");
                  kitClick(Slot("WEAPON_1"));
                  break;
               case 5:
                  choose(RIFLE,"the kit's rifle");
                  // The shop: its list holds the shop's entries, none selected.
                  inventory.toggleShopMode(true);
                  inventory.itemsTileList.selectedIndex = -1;
                  break;
               case 6:
                  // The kit's rifle there (the character menu: LocalPaperDoll puts it on the card and
                  // opens the list's menu on its slot); the shop's list has no row for it.
                  kitClick(Slot("WEAPON_1"));
                  break;
               case 7:
                  choose(RIFLE,"the kit's rifle in the shop");
                  // Every group of the shop again (the kit's rifle chose the rifles'): the bundles show.
                  inventory.inventoryTabPage.selectedIndex = 0;
                  break;
               case 8:
                  rightClick(bundleRow());
                  break;
               case 9:
                  choose(BUNDLE,"the bundle whose id is the rifle's");
                  // The locked seller's items only: the rifle's entry there is locked, the rifle
                  // sold unlocked at seller 0.
                  inventory.optionControl.checkbox_all_traders.selected = false;
                  inventory.sellersTabPage.selectedIndex = 1;
                  break;
               case 10:
                  var entry:* = lockedRow(RIFLE);
                  rightClick(entry);
                  break;
               case 11:
                  choose(RIFLE,"the rifle's entry locked at its seller");
                  // Every seller's items again, every group, for Sell.
                  inventory.optionControl.checkbox_all_traders.selected = true;
                  inventory.sellersTabPage.selectedIndex = 0;
                  break;
               default:
                  // The Sell checks, one a pair of steps: the menu opened, then Sell chosen.
                  var sell:Object = sellAt < sells.length * 2 ? sells[sellAt >> 1] : null;
                  if(sell != null)
                  {
                     if((sellAt++ & 1) == 0)
                     {
                        closeAsked();
                        sell.open();
                     }
                     else
                     {
                        chooseSell(sell.itemId,sell.what);
                     }
                     break;
                  }
                  closeAsked();
                  if(setStep(setAt++))
                  {
                     break;
                  }
                  if(rangeStep(rangeAt++))
                  {
                     break;
                  }
                  if(craftStep(craftAt++))
                  {
                     break;
                  }
                  removeEventListener(Event.ENTER_FRAME,this.tick);
                  finish(failures.length == 0 ? "pass" : "fail: " + failures.join("; "));
            }
         }
         catch(err:Error)
         {
            removeEventListener(Event.ENTER_FRAME,this.tick);
            finish("fail: step " + (step - 1) + ": " + err);
         }
      }

      // Upgrade uses the real inventory rows, menu and drop slots. No upgrade is submitted.
      private function craftStep(at:int) : Boolean
      {
         var Menu:Object = domain.getDefinition("survarium.controls.SrvContextMenu");
         var donor:String = HarnessText.DATA["english"]["st_srp_craft_donor"];
         switch(at)
         {
            case 0:
               inventory.toggleShopMode(false);
               inventory.setupInventoryData([owned(41,HELMET,10000),owned(42,HELMET,10000),owned(43,HELMET,10000),owned(44,ARMOUR,10000)]);
               craft = new (C("SrvMessageCraftItemSkinned"))();
               craft.setMessageData(0,inventory.getInventoryItem(41).clone());
               craft.dragItemSlot1.setData(inventory.getInventoryItem(41).clone());
               lobby.addChild(craft);
               inventory.lockControls(true);
               inventory.hideCraftSlotted([41]);
               inventory.filterItem(HELMET);
               return true;
            case 1:
               rightClick(row(42));
               return true;
            case 2:
               var entries:* = Menu.getInstance().contextList.list.dataProvider;
               var chooseDonor:Function = entries[0].click_function;
               var options:Array = menu("a spare in Upgrade");
               require(options[0] == donor && options.indexOf("Sell") != -1,"Upgrade menu: " + options);
               chooseDonor();
               require(craft.dragItemSlot1.data.itemId == 41 && craft.dragItemSlot2.data.itemId == 42,"Donor changed the wrong slot");
               require(craft.dragItemSlot2.data != inventory.getInventoryItem(42),"Donor moved the owned copy");
               return true;
            case 3:
               require(rows().length == 1 && row(43).data.itemId == 43,"slotted copies still listed: " + names());
               craft.dragItemSlot1.dropSlot();
               return true;
            case 4:
               row(43).dispatchEvent(new MouseEvent(MouseEvent.DOUBLE_CLICK));
               require(craft.dragItemSlot1.data.itemId == 43 && craft.dragItemSlot2.data.itemId == 42,"double-click skipped the empty main slot");
               return true;
            case 5:
               row(41).dispatchEvent(new MouseEvent(MouseEvent.DOUBLE_CLICK));
               require(craft.dragItemSlot1.data.itemId == 43 && craft.dragItemSlot2.data.itemId == 41,"double-click failed to replace the donor");
               return true;
            case 6:
               require(rows().length == 1 && row(42).data.itemId == 42,"replaced donor missing: " + names());
               craft.dragItemSlot3.visible = true;
               row(42).dispatchEvent(new MouseEvent(MouseEvent.DOUBLE_CLICK));
               require(craft.dragItemSlot2.data.itemId == 41,"double-click changed a completed upgrade");
               rightClick(row(42));
               return true;
            case 7:
               require(menu("Upgrade result").indexOf(donor) == -1,"result offered Donor");
               lobby.removeChild(craft);
               inventory.filterItem(-1);
               inventory.lockControls(false);
               trace("INVMENU Upgrade donor and main slots checked");
               return true;
         }
         return false;
      }

      // The Sell checks: where the menu is opened and the owned item its Sell must sell (0: the menu
      // lists no Sell). Each opens the menu in its tab (the inventory, then the shop).
      private function sellCases() : Array
      {
         var cases:Array = [];
         var add:Function = function(shopTab:Boolean, what:String, itemId:int, open:Function):void
         {
            cases.push({itemId:itemId,what:what + (shopTab ? " in the shop" : " in the inventory"),open:function():void
            {
               if(inventory.isShop != shopTab)
               {
                  inventory.toggleShopMode(shopTab);
               }
               inventory.inventoryTabPage.selectedIndex = 0;
               if(shopTab)
               {
                  inventory.itemsTileList.selectedIndex = -1;
               }
               open();
            }});
         };
         var kit:Function = function(slot:String):Function
         {
            return function():void
            {
               kitClick(Slot(slot));
            };
         };
         var inventoryRow:Function = function(itemId:int):Function
         {
            return function():void
            {
               rightClick(row(itemId));
            };
         };
         var entry:Function = function(dictId:int):Function
         {
            return function():void
            {
               rightClick(shopRow(dictId));
            };
         };
         for each(var shopTab:Boolean in [false,true])
         {
            add(shopTab,"the kit's rifle",11,kit("WEAPON_1"));
            add(shopTab,"the kit's round",0,kit("WEAPON_1_AMMO_1"));
            add(shopTab,"the kit's helmet",13,kit("HEAD"));
            add(shopTab,"the kit's body armour",14,kit("BODY"));
            add(shopTab,"the kit's medkit",12,kit("QUICK_1"));
         }
         add(false,"the body armour's row",14,inventoryRow(14));
         add(false,"the artefact's row",16,inventoryRow(16));
         add(false,"the camouflage's row",17,inventoryRow(17));
         add(false,"the decal's row",18,inventoryRow(18));
         add(true,"the helmet's shop entry",0,entry(HELMET));
         add(true,"the camouflage's shop entry",0,entry(CAMO));
         add(true,"the decal's shop entry",0,entry(DECAL));
         return cases;
      }

      // Chooses Sell in the open right-click menu: it must ask to sell the owned item `itemId` (0:
      // the menu must list no Sell), at a quarter of its cost, one of an item or the whole stack.
      private function chooseSell(itemId:int, what:String) : void
      {
         var Menu:Object = domain.getDefinition("survarium.controls.SrvContextMenu");
         var shown:* = Menu.visisble ? Menu.getInstance().contextList.list.dataProvider : null;
         var options:Array = [];
         var chosen:Object = null;
         for(var i:int = 0; shown != null && i < shown.length; i++)
         {
            options.push(shown[i].name);
            if(shown[i].name == "Sell")
            {
               chosen = shown[i];
            }
         }
         trace("INVMENU the menu of " + what + ": " + options.join(", ") + "; the card shows " + cardName());
         if(shown == null)
         {
            require(false,what + ": no menu");
            return;
         }
         Menu.hide();
         if(itemId == 0)
         {
            require(chosen == null,what + ": Sell listed");
            return;
         }
         if(chosen == null)
         {
            require(false,what + ": no Sell");
            return;
         }
         try
         {
            chosen.click_function();
         }
         catch(err:Error)
         {
            trace("INVMENU Sell threw " + err);
         }
         // Each question is closed before the next menu opens, so one shown is this Sell's.
         var ask:* = sellDialog();
         if(ask == null)
         {
            require(false,what + ": Sell asked nothing");
            return;
         }
         var data:Object = ask.getMessageData();
         trace("INVMENU Sell asks: item " + data.id + " (dict " + data.uid + "), count " + data.count + ", price " + data.price + ", stack " + data.is_stack);
         require(data.sell == true && data.id == itemId,what + ": Sell asked about item " + data.id + ", not " + itemId);
         require(data.price == SELL_PRICE,what + ": the price is " + data.price + ", not " + SELL_PRICE);
         // A stack offers all the inventory has (the kit's pocket holds less of the ammo), else one.
         var count:int = itemId == 15 ? 60 : (itemId == 12 ? 3 : 1);
         require(data.count == count,what + ": " + data.count + " to sell, not " + count);
         asked = ask;
      }

      private function closeAsked() : void
      {
         if(asked != null)
         {
            domain.getDefinition("survarium.controls.Message").close(asked.getMessageId(),true);
            asked = null;
         }
      }

      // The sale's question on top of the boxes.
      private function sellDialog() : *
      {
         var Ask:Class = C("survarium.messages.MessageAskSell");
         for(var i:int = boxes.numChildren - 1; i >= 0; i--)
         {
            if(boxes.getChildAt(i) is Ask)
            {
               return boxes.getChildAt(i);
            }
         }
         return null;
      }

      // The Equip whole set checks, a step a call; false when they are done.
      private function setStep(at:int) : Boolean
      {
         switch(at)
         {
            case 0:
               // The set, as the build's table of the game data would have it: the helmet (and its
               // closed form, which covers the mask's slot), the mask, the body armour, the
               // container and the gloves. The inventory has a second helmet, a second body armour
               // of one rolled bonus and two pairs of gloves; the kit wears the first helmet and a
               // backpack of no set, no mask, no body armour and no gloves.
               var sets:Object = domain.getDefinition("survarium.data.ArmourSets");
               for each(var piece:Array in [[HELMET,"HEAD"],[MASK,"MASK"],[ARMOUR,"BODY"],[CONTAINER,"BACK"],[GLOVES,"ARMS"]])
               {
                  sets.set[String(piece[0])] = "harness@1";
                  sets.slot[String(piece[0])] = String(Slot(piece[1]));
               }
               sets.set[String(CLOSED_HELMET)] = "harness@1";
               sets.slot[String(CLOSED_HELMET)] = String(Slot("HEAD"));
               sets.covers[String(CLOSED_HELMET)] = String(Slot("MASK"));
               lobby.player_profile.registerRelocateFunction(function(moves:Array):Boolean
               {
                  moved = moves;
                  return true;
               });
               inventory.toggleShopMode(false);
               inventory.inventoryTabPage.selectedIndex = 0;
               inventory.setupInventoryData([owned(11,RIFLE,10000),owned(12,MEDKIT,3),owned(13,HELMET,10000),owned(14,ARMOUR,10000),owned(15,AMMO,60),owned(19,HELMET,10000),owned(21,GLOVES,10000),owned(20,GLOVES,10000),owned(22,CONTAINER,10000),owned(23,BACKPACK,10000),owned(24,MASK,10000),owned(25,ARMOUR,10000,1)]);
               lobby.player_profile.paperDoll.setSlotsRestrictions([{slot_id:Slot("HEAD"),category_id:Category("HELMETS")},{slot_id:Slot("MASK"),category_id:Category("MASKS")},{slot_id:Slot("BODY"),category_id:Category("BODY_ARMOR")},{slot_id:Slot("BACK"),category_id:Category("RIGS")},{slot_id:Slot("ARMS"),category_id:Category("GLOVES")},{slot_id:Slot("WEAPON_1"),category_id:Category("ASSAULT_RIFLES")},{slot_id:Slot("WEAPON_1_AMMO_1"),category_id:Category("ASSAULT_RIFLE_AMMO")},{slot_id:Slot("QUICK_1"),category_id:Category("MEDKITS")}]);
               lobby.player_profile.fillProfileItems({profileId:1,items:[{itemId:11,slotId:Slot("WEAPON_1"),condition_or_stack:10000},{itemId:15,slotId:Slot("WEAPON_1_AMMO_1"),condition_or_stack:30},{itemId:13,slotId:Slot("HEAD"),condition_or_stack:10000},{itemId:23,slotId:Slot("BACK"),condition_or_stack:10000},{itemId:12,slotId:Slot("QUICK_1"),condition_or_stack:3}],item_slots:4,artifact_slots:0});
               return true;
            case 1:
               rightClick(row(19));
               return true;
            case 2:
               // The second helmet over the first, the mask, the body armour of a rolled bonus over
               // the plain one the list shows first, the container over the backpack, the first
               // pair of gloves (the two of one grade).
               chooseSet("the second helmet's row",[[19,Slot("HEAD")],[24,Slot("MASK")],[25,Slot("BODY")],[22,Slot("BACK")],[20,Slot("ARMS")]]);
               return true;
            case 3:
               // The guess shows the set worn: nothing more to put on.
               kitClick(Slot("ARMS"));
               return true;
            case 4:
               chooseSet("the kit's gloves, the set worn",null);
               rightClick(row(21));
               return true;
            case 5:
               // The other pair alone would change: that is Equip.
               chooseSet("the other gloves' row, the set worn",null);
               // The helmet owned only in the form that covers the mask's slot, two copies of each
               // piece (fresh ones: the kit's guess still wears the first), no piece of the set worn.
               inventory.inventoryTabPage.selectedIndex = 0;
               inventory.setupInventoryData([owned(11,RIFLE,10000),owned(12,MEDKIT,3),owned(15,AMMO,60),owned(23,BACKPACK,10000)].concat(covering(26),covering(31)));
               lobby.player_profile.fillProfileItems({profileId:1,items:[{itemId:11,slotId:Slot("WEAPON_1"),condition_or_stack:10000},{itemId:15,slotId:Slot("WEAPON_1_AMMO_1"),condition_or_stack:30},{itemId:23,slotId:Slot("BACK"),condition_or_stack:10000},{itemId:12,slotId:Slot("QUICK_1"),condition_or_stack:3}],item_slots:4,artifact_slots:0});
               return true;
            case 6:
               rightClick(row(30));
               return true;
            case 7:
               // The mask's own menu: the mask goes on, the helmet that would cover it does not.
               chooseSet("the mask's row, the closed helmet owned",[[30,Slot("MASK")],[27,Slot("BODY")],[29,Slot("BACK")],[28,Slot("ARMS")]]);
               rightClick(row(32));
               return true;
            case 8:
               // The other body armour's menu, the mask worn: the closed helmet goes on (the game
               // takes the mask off under it), no other mask.
               chooseSet("the other body armour's row, the mask worn",[[26,Slot("HEAD")],[32,Slot("BODY")]]);
               return true;
            case 9:
               // Two helmets at different grades share one suit. Choose the wrap
               // itself. It must stay on when selecting a second body.
               // Settle the previous kit's predicted moves before replacing its inventory.
               domain.getDefinition("survarium.player.LocalPlayerProfile").answerTake([{place:2097500000,nickname:"K1;0"}]);
               sets = domain.getDefinition("survarium.data.ArmourSets");
               sets.set[String(ARMOUR)] = "pair1 pair2";
               sets.set[String(HELMET)] = "pair1";
               sets.set[String(CLOSED_HELMET)] = "pair2";
               inventory.inventoryTabPage.selectedIndex = 0;
               inventory.setupInventoryData([owned(11,RIFLE,10000),owned(12,MEDKIT,3),owned(15,AMMO,60),owned(23,BACKPACK,10000),owned(36,HELMET,10000,1),owned(37,CLOSED_HELMET,10000),owned(38,ARMOUR,10000),owned(39,ARMOUR,10000)]);
               lobby.player_profile.fillProfileItems({profileId:1,items:[{itemId:11,slotId:Slot("WEAPON_1"),condition_or_stack:10000},{itemId:15,slotId:Slot("WEAPON_1_AMMO_1"),condition_or_stack:30},{itemId:23,slotId:Slot("BACK"),condition_or_stack:10000},{itemId:12,slotId:Slot("QUICK_1"),condition_or_stack:3}],item_slots:4,artifact_slots:0});
               return true;
            case 10:
               rightClick(row(37));
               return true;
            case 11:
               chooseSet("the second helmet and the shared body",[[37,Slot("HEAD")],[38,Slot("BODY")]]);
               return true;
            case 12:
               rightClick(row(39));
               return true;
            case 13:
               chooseSet("the shared body keeps the worn variant",null);
               return true;
         }
         return false;
      }

      // The set's closed helmet (`first`), a body armour, gloves, a container and a mask, owned, the
      // ids from `first` on.
      private static function covering(first:int) : Array
      {
         return [owned(first,CLOSED_HELMET,10000),owned(first + 1,ARMOUR,10000),owned(first + 2,GLOVES,10000),owned(first + 3,CONTAINER,10000),owned(first + 4,MASK,10000)];
      }

      // Chooses Equip whole set in the open right-click menu: the game must be asked for the
      // moves `wanted` ([item id, slot] each, from the inventory, in order); null: the menu must
      // not list it.
      private function chooseSet(what:String, wanted:Array) : void
      {
         var Menu:Object = domain.getDefinition("survarium.controls.SrvContextMenu");
         var shown:* = Menu.visisble ? Menu.getInstance().contextList.list.dataProvider : null;
         var options:Array = [];
         var chosen:Object = null;
         for(var i:int = 0; shown != null && i < shown.length; i++)
         {
            options.push(shown[i].name);
            if(shown[i].name == "Equip whole set")
            {
               chosen = shown[i];
            }
         }
         trace("INVMENU the menu of " + what + ": " + options.join(", "));
         require(shown != null,what + ": no menu");
         Menu.hide();
         if(wanted == null || chosen == null)
         {
            require((chosen == null) == (wanted == null),what + (chosen == null ? ": no Equip whole set" : ": Equip whole set listed"));
            return;
         }
         moved = null;
         chosen.click_function();
         var said:Array = [];
         for each(var move:Object in moved)
         {
            said.push(move.id + " from " + move.sourceSlot + " to " + move.targetSlot + " x" + move.count + " of kit " + move.profile);
         }
         trace("INVMENU Equip whole set asks: " + said.join("; "));
         var expected:Array = [];
         for each(var pair:Array in wanted)
         {
            expected.push(pair[0] + " from 100 to " + pair[1] + " x1 of kit 1");
         }
         require(said.join("; ") == expected.join("; "),what + ": asked [" + said.join("; ") + "], not [" + expected.join("; ") + "]");
      }

      // The shooting range checks (docs/notes/shooting-range-menu.md), a step a call; false when they
      // are done. The menu's "Go to shooting range" on an owned rifle's row, the kit's rifle and the
      // rifle's buyable and locked shop entries, never on a medkit: it hands the item on as
      // RangeEntry.CHOSEN (the workshop's sandbox opens for it: range-sandbox's check) and sends
      // nothing; none in a squad, with the inventory locked or while a launch runs. Then the launch
      // (RangeLaunch.start with the short form) against scripted lobby answers (RangeLaunch.take, as
      // PlayerRanking.fillPlayers gives it the `91` rows): the polls, `prepare` clicking the link once,
      // `starting` and the game leaving the lobby (the range's results closed, a later one's not),
      // `no;<code>` with its text, `none`, Cancel (Esc) and the time-out after 210 polls.
      private function rangeStep(at:int) : Boolean
      {
         var Launch:Object = domain.getDefinition("survarium.range.RangeLaunch");
         var Entry:Object = domain.getDefinition("survarium.range.RangeEntry");
         var english:Object = HarnessText.DATA["english"];
         var go:String = String(english["st_srp_range_go"]);
         var entry:Object = null;
         var start:int = 0;
         switch(at)
         {
            case 0:
               var words:Object = {buy:"Buy",sell:"Sell",wear:"Wear",drop:"Drop",fix:"Repair",non_faction_items:"Any",item_piece_postfix:" pcs",st_srp_wear_set:"Equip whole set",close:"Close",cancel:"Cancel",ok:"OK"};
               for(var k:String in english)
               {
                  words[k] = english[k];
               }
               domain.getDefinition("survarium.data.LocalizationData").setData(words);
               domain.getDefinition("survarium.controls.Message").registerMessage("apply",C("survarium.messages.MessageApply"));
               inventory.addEventListener(String(Entry.CHOSEN),function(e:*):void
               {
                  unowned.push(e.item.dictId + "#" + e.item.itemId);
               });
               inventory.toggleShopMode(false);
               inventory.inventoryTabPage.selectedIndex = 0;
               rightClick(row(11));
               return true;
            case 1:
               require(menu("the rifle's row").indexOf(go) != -1,"the rifle's row: no " + go);
               rightClick(row(12));
               return true;
            case 2:
               require(menu("the medkit's row").indexOf(go) == -1,"the medkit's row lists " + go);
               kitClick(Slot("WEAPON_1"));
               return true;
            case 3:
               require(menu("the kit's rifle").indexOf(go) != -1,"the kit's rifle: no " + go);
               inventory.toggleShopMode(true);
               inventory.inventoryTabPage.selectedIndex = 0;
               inventory.optionControl.checkbox_all_traders.selected = true;
               inventory.sellersTabPage.selectedIndex = 0;
               inventory.itemsTileList.selectedIndex = -1;
               return true;
            case 4:
               rightClick(buyableRow(RIFLE));
               return true;
            case 5:
               var buyable:Array = menu("the rifle's shop entry");
               require(buyable.indexOf("Buy") != -1 && buyable.indexOf(go) != -1,"the rifle's shop entry: [" + buyable.join(", ") + "]");
               rightClick(buyableRow(RIFLE));
               return true;
            case 6:
               calls().length = 0;
               chooseRange("the rifle's shop entry");
               require(unowned.join(",") == RIFLE + "#0","the rifle's shop entry handed on [" + unowned.join(",") + "], not " + RIFLE + "#0");
               require(sent().length == 0,"the rifle's shop entry sent [" + sent().join("; ") + "]");
               unowned.length = 0;
               // The locked seller's items only: the locked rifle's entry there.
               inventory.optionControl.checkbox_all_traders.selected = false;
               inventory.sellersTabPage.selectedIndex = 1;
               return true;
            case 7:
               // a weapon sold only there: locked, no seller sells it unlocked (no Buy)
               entry = shopRow(LOCKED_GUN);
               require(entry.data.canBuy == false,"the locked rifle's entry is locked at its seller");
               rightClick(entry);
               return true;
            case 8:
               chooseRange("the locked rifle's entry",true);
               require(unowned.join(",") == LOCKED_GUN + "#0","the locked entry handed on [" + unowned.join(",") + "], not " + LOCKED_GUN + "#0");
               unowned.length = 0;
               return true;
            case 9:
               inventory.optionControl.checkbox_all_traders.selected = true;
               inventory.sellersTabPage.selectedIndex = 0;
               inventory.toggleShopMode(false);
               inventory.inventoryTabPage.selectedIndex = 0;
               domain.getDefinition("survarium.controls.PlayerInfo").isInSquad = true;
               return true;
            case 10:
               rightClick(row(11));
               return true;
            case 11:
               require(menu("the rifle's row in a squad").indexOf(go) == -1,"the rifle's row lists " + go + " in a squad");
               domain.getDefinition("survarium.controls.PlayerInfo").isInSquad = false;
               inventory.lockControls(true);
               rightClick(row(11));
               return true;
            case 12:
               require(menu("the rifle's row, the inventory locked") == null,"a menu with the inventory locked");
               inventory.lockControls(false);
               rightClick(row(11));
               return true;
            case 13:
               calls().length = 0;
               chooseRange("the rifle's row");
               require(unowned.join(",") == RIFLE + "#11","the rifle's row handed on [" + unowned.join(",") + "], not " + RIFLE + "#11");
               require(sent().length == 0,"the rifle's row sent [" + sent().join("; ") + "]");
               unowned.length = 0;
               // the launch (the sandbox's Go starts it so, with the long form)
               Launch.start(Launch.ownedText(RIFLE,11));
               require(sent().join("; ") == "find_players SR1;" + RIFLE + ";11","the launch sent [" + sent().join("; ") + "], not find_players SR1;" + RIFLE + ";11");
               require(Launch.running == true,"no launch after the entry");
               require(Launch.shownText == english["st_srp_range_preparing"],"the box shows " + Launch.shownText);
               require(Launch.start(Launch.ownedText(RIFLE,11)) == false,"a second launch started");
               rightClick(row(11));
               return true;
            case 14:
               require(menu("the rifle's row, a launch running").indexOf(go) == -1,"the rifle's row lists " + go + " while a launch runs");
               calls().length = 0;
               Launch.tick();
               require(polls() >= 1,"a second's tick sent no poll: [" + calls().join("; ") + "]");
               answer("R1;prepare");
               answer("R1;prepare");
               // a replay's answer is not the range's
               require(Launch.take([{place:2200000000,nickname:"R1;ready;0000002a;1"}]) == false,"the range took a replay's answer");
               answer("R1;starting");
               require(count("video_tutorial_link_clicked") == 1,"the link clicked " + count("video_tutorial_link_clicked") + " times, not once");
               require(Launch.shownText == english["st_srp_range_preparing"],"after starting the box shows " + Launch.shownText);
               Launch.lobbyGone();
               require(Launch.running == false && Launch.shownText == null,"the launch runs on after the lobby went");
               require(Launch.takeResults() == true,"the range's results were not closed");
               require(Launch.takeResults() == false,"a second results screen was closed");
               // refused: busy, an unknown code; the entry is offered again
               refusal("R1;no;3",english["st_srp_range_refused_busy"]);
               refusal("R1;no;99",english["st_srp_range_failed"]);
               // starting, then refused: the next results are no range's
               start = calls().length;
               Launch.start(Launch.ownedText(RIFLE,11));
               answer("R1;starting");
               answer("R1;no;5");
               require(Launch.shownText == english["st_srp_range_refused_host"],"no;5 shows " + Launch.shownText);
               Launch.lobbyGone();
               require(Launch.takeResults() == false,"a match after a refused range was taken for the range's");
               // none: stops, nothing shown
               Launch.start(Launch.ownedText(RIFLE,11));
               answer("R1;none");
               require(Launch.running == false && Launch.shownText == null,"none: the launch runs on or a box is up");
               // Cancel by Esc: the polling stops
               Launch.start(Launch.ownedText(RIFLE,11));
               domain.getDefinition("survarium.controls.Modals").escape();
               require(Launch.running == false && Launch.shownText == null,"Esc did not cancel the launch");
               start = calls().length;
               Launch.tick();
               require(calls().length == start,"a poll after Cancel: [" + calls().slice(start).join("; ") + "]");
               // no answer: 210 polls, then the time-out's text
               start = calls().length;
               Launch.start(Launch.ownedText(RIFLE,11));
               for(var i:int = 0; i <= 210; i++)
               {
                  Launch.tick();
               }
               var polled:int = calls().slice(start).filter(function(c:String, n:int, a:Array):Boolean
               {
                  return c == "request_players_range 2085000000 1";
               }).length;
               require(polled == 210,polled + " polls before the time-out, not 210");
               require(Launch.running == false && Launch.shownText == english["st_srp_range_no_answer"],"after 210 polls the box shows " + Launch.shownText);
               require(Launch.canGo() == true,"the entry is not offered after the time-out");
               trace("INVMENU the range's launch: " + calls().length + " calls, the link clicked " + count("video_tutorial_link_clicked") + " time(s)");
               domain.getDefinition("survarium.controls.Modals").escape();
               return true;
         }
         return false;
      }

      // The lobby's `91` row at the range's start, as PlayerRanking.fillPlayers hands it on.
      private function answer(name:String) : void
      {
         var Launch:Object = domain.getDefinition("survarium.range.RangeLaunch");
         require(Launch.take([{place:2085000000,nickname:name}]) == true,"the range did not take " + name);
      }

      // A launch refused with `name`: its box shows `text`, the entry is offered again.
      private function refusal(name:String, text:String) : void
      {
         var Launch:Object = domain.getDefinition("survarium.range.RangeLaunch");
         Launch.start(Launch.ownedText(RIFLE,11));
         answer(name);
         require(Launch.running == false && Launch.shownText == text,name + ": the box shows " + Launch.shownText + ", not " + text);
         require(Launch.canGo() == true,name + ": the entry is not offered again");
      }

      // ExternalInterface's calls the movie made (HarnessExternal).
      private function calls() : Array
      {
         return domain.getDefinition("HarnessExternal").calls;
      }

      // Those calls but the interface's sounds (a box opening plays one).
      private function sent() : Array
      {
         return calls().filter(function(c:String, n:int, a:Array):Boolean
         {
            return c.indexOf("sound_play ") != 0;
         });
      }

      private function polls() : int
      {
         return count("request_players_range 2085000000 1");
      }

      private function count(call:String) : int
      {
         var n:int = 0;
         for each(var c:String in calls())
         {
            if(c == call)
            {
               n++;
            }
         }
         return n;
      }

      // The open right-click menu's entries (null: none), the menu closed.
      private function menu(what:String) : Array
      {
         var Menu:Object = domain.getDefinition("survarium.controls.SrvContextMenu");
         var shown:* = Menu.visisble ? Menu.getInstance().contextList.list.dataProvider : null;
         if(shown == null)
         {
            trace("INVMENU the menu of " + what + ": none");
            return null;
         }
         var options:Array = [];
         for(var i:int = 0; i < shown.length; i++)
         {
            options.push(shown[i].name);
         }
         trace("INVMENU the menu of " + what + ": " + options.join(", "));
         Menu.hide();
         return options;
      }

      // Chooses "Go to shooting range" in the open menu (alone: the menu's only entry).
      private function chooseRange(what:String, alone:Boolean = false) : void
      {
         var Menu:Object = domain.getDefinition("survarium.controls.SrvContextMenu");
         var go:String = String(HarnessText.DATA["english"]["st_srp_range_go"]);
         var shown:* = Menu.visisble ? Menu.getInstance().contextList.list.dataProvider : null;
         var options:Array = [];
         var chosen:Object = null;
         for(var i:int = 0; shown != null && i < shown.length; i++)
         {
            options.push(shown[i].name);
            if(shown[i].name == go)
            {
               chosen = shown[i];
            }
         }
         trace("INVMENU the menu of " + what + ": " + options.join(", "));
         if(chosen == null)
         {
            require(false,what + ": no " + go);
            return;
         }
         require(!alone || options.length == 1,what + ": [" + options.join(", ") + "], not " + go + " alone");
         Menu.hide();
         chosen.click_function();
      }

      private function require(ok:Boolean, why:String) : void
      {
         if(!ok)
         {
            failures.push(why);
            trace("INVMENU FAIL " + why);
         }
      }

      private function rows() : Array
      {
         var list:* = inventory.itemsTileList;
         var out:Array = [];
         for(var i:int = 0; i < list.dataProvider.length; i++)
         {
            var r:* = list.getRendererAt(i,0);
            if(r != null && r.data != null)
            {
               out.push(r);
            }
         }
         return out;
      }

      private function names() : String
      {
         return rows().map(function(r:*, i:int, a:Array):String
         {
            return r.data.name + "#" + r.data.itemId;
         }).join(", ");
      }

      // The list's row of an owned item, by its id.
      private function row(itemId:int) : *
      {
         for each(var r:* in rows())
         {
            if(r.data.itemId == itemId)
            {
               return r;
            }
         }
         throw new Error("no row for item " + itemId);
      }

      // The shop list's row of an item, by its dictionary id.
      private function shopRow(dictId:int) : *
      {
         for each(var r:* in rows())
         {
            if(r.data.dictId == dictId)
            {
               return r;
            }
         }
         throw new Error("no shop row for item " + dictId);
      }

      // The shop list's row of an item the account can buy there, by its dictionary id.
      private function buyableRow(dictId:int) : *
      {
         for each(var r:* in rows())
         {
            if(r.data.dictId == dictId && r.data.canBuy == true)
            {
               return r;
            }
         }
         throw new Error("no buyable shop row for item " + dictId + ": " + names());
      }

      // The shop list's row of an item locked at the seller shown, by its dictionary id.
      private function lockedRow(dictId:int) : *
      {
         for each(var r:* in rows())
         {
            if(r.data.dictId == dictId && r.data.canBuy == false)
            {
               return r;
            }
         }
         throw new Error("no locked shop row for item " + dictId + ": " + names());
      }

      // The shop list's row of the bundle.
      private function bundleRow() : *
      {
         var Category:Object = domain.getDefinition("survarium.constants.ItemCategory");
         for each(var r:* in rows())
         {
            if(r.data.category == Category.BUNDLE)
            {
               return r;
            }
         }
         throw new Error("no bundle row: " + names());
      }

      // A right click on a row: its press and release as Scaleform sends them to it
      // (InventoryItem: its ButtonEvent, the list selects the row), then the list's menu for it
      // (InventoryList.onMouseItemClick, which the list's CLICK reaches in the game).
      private function rightClick(renderer:*) : void
      {
         var Ex:Class = C("scaleform.gfx.MouseEventEx");
         for each(var type:String in ["mouseDown","click"])
         {
            var e:* = new Ex(type);
            e.buttonIdx = 1;
            renderer.dispatchEvent(e);
         }
         inventory.showContextMenu(renderer);
      }

      // A right click on a kit slot, as Scaleform sends it to the slot (LocalPaperDoll: it
      // selects the item in the list, puts it on the card and opens the list's menu for the slot).
      private function kitClick(slotId:int) : void
      {
         var slot:* = lobby.player_profile.paperDoll.getSlotAt(slotId);
         if(slot == null || slot.data == null)
         {
            throw new Error("no kit item in slot " + slotId);
         }
         var e:* = new (C("scaleform.gfx.MouseEventEx"))("click");
         e.buttonIdx = 1;
         slot.dispatchEvent(e);
      }

      // Chooses Buy in the open right-click menu: it must buy `dictId`.
      private function choose(dictId:int, what:String) : void
      {
         var Menu:Object = domain.getDefinition("survarium.controls.SrvContextMenu");
         var shown:* = Menu.visisble ? Menu.getInstance().contextList.list.dataProvider : null;
         var options:Array = [];
         var chosen:Object = null;
         for(var i:int = 0; shown != null && i < shown.length; i++)
         {
            options.push(shown[i].name);
            if(shown[i].name == "Buy")
            {
               chosen = shown[i];
            }
         }
         trace("INVMENU the menu of " + what + ": " + options.join(", ") + "; the list selects " + selected() + ", the card shows " + cardName());
         if(chosen == null)
         {
            require(false,what + ": no Buy");
            return;
         }
         bought.length = 0;
         Menu.hide();
         try
         {
            chosen.click_function();
         }
         catch(err:Error)
         {
            trace("INVMENU Buy threw " + err);
         }
         require(bought.length == 1 && bought[0] == dictId,what + ": Buy bought [" + bought.join(",") + "], not " + dictId);
      }

      private function selected() : String
      {
         var list:* = inventory.itemsTileList;
         var at:* = list.selectedIndex >= 0 && list.selectedIndex < list.dataProvider.length ? list.dataProvider[list.selectedIndex] : null;
         return at == null ? "nothing" : at.name + "#" + at.itemId;
      }

      private function cardName() : String
      {
         var shown:* = card.getItemData();
         return shown == null ? "nothing" : shown.name + "#" + shown.itemId;
      }

      private function finish(result:String) : void
      {
         trace("INVMENU RESULT " + result);
      }
   }
}

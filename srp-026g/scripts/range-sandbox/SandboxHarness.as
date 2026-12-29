package
{
   import flash.display.BitmapData;
   import flash.display.Loader;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.UncaughtErrorEvent;
   import flash.net.URLRequest;
   import flash.system.ApplicationDomain;
   import flash.system.LoaderContext;

   // The shooting range's sandbox (docs/notes/shooting-range-menu.md, "The sandbox") with the lobby
   // movie's own workshop window (SrvModifiersControlReskin, UpgradeWindow), inventory list, shop and
   // profile; every ExternalInterface call the movie makes is recorded (check.sh: HarnessExternal).
   // - The stock workshop of an owned AK-74 first: a grip double-clicked sends relocate_upgrade_item,
   //   its drop drop_upgrade_item (as before the sandbox; again after it, at the end).
   // - The right-click menu's "Go to shooting range" on the owned AK-74 hands it on
   //   (RangeEntry.CHOSEN); the harness opens the window's sandbox for it as LobbyMenu.openRangeSandbox
   //   does. It starts from what the rifle wears (its scope, its muzzle device, its magazine part),
   //   the game told so (srp_range_preview with the parts mask); the list shows every attachment that
   //   fits, owned ones once, a shop entry locked at its seller too, no price. A locked grip and an
   //   owned one double-clicked into the grip's slot, the device's drop button, a part that excludes the
   //   device (refused while the device is on, and the device while it is), a shop device dropped on its
   //   slot, the scope's removal, the round's arrows, Reset: each shown at once and told to the bench.
   //   No right-click menu; a double click on what does not fit buys nothing; the profile's item
   //   calls, moves and sales asked directly while it is open go nowhere (itemCallTold told DROP).
   //   Go: the bench's exit, then the launch with the long SR1 text.
   // - A buyable shop HK416 (no item id): from nothing; the second sight's slot chosen and an optic
   //   double-clicked into it, its side switched to the right; a scope; Go's text.
   // - A pistol sold only locked, nothing fits it: the window opens with its line, the round's choice
   //   and Go.
   // While a sandbox is open no call but the bench's, the interface's sounds and the list's look-ahead
   // (srp_near_items) may leave the movie, no buy may reach the shop's buy, no move the profile's
   // relocate function.
   // Prints "SANDBOX ..." lines and ends with "SANDBOX RESULT pass" or "SANDBOX RESULT fail: ...".
   public class SandboxHarness extends Sprite
   {
      private static const AK74:int = 2296;

      private static const HK416:int = 2218;

      // sold only at the locked seller, at a level the account has not reached; nothing fits it
      private static const PISTOL:int = 9014;

      private static const HELMET:int = 9003;

      // a shop scope, two optics (the HK416's second sights too)
      private static const SCOPE:int = 2150;

      private static const OPTIC_A:int = 2112;

      private static const OPTIC_B:int = 2116;

      // muzzle devices and grips (ModuleKinds): DEVICE_SHOP only sold, GRIP_LOCKED only at the locked
      // seller
      private static const DEVICE:int = 2601;

      private static const DEVICE_SHOP:int = 2602;

      private static const GRIP:int = 2659;

      private static const GRIP_LOCKED:int = 2660;

      // the AK-74's parts (derived/PartSlots.tsv): magazine (slot 7), long barrel (8, excludes a
      // muzzle device: derived/PartExcludes.tsv), legs (9), stock (10)
      private static const MAGAZINE:int = 2682;

      private static const BARREL:int = 2683;

      private static const LEGS:int = 2685;

      private static const STOCK:int = 2686;

      // rounds: two the rifles take, one the pistol
      private static const ROUND_A:int = 9101;

      private static const ROUND_B:int = 9102;

      private static const ROUND_PISTOL:int = 9201;

      // a round's id in the inventory's push (ammo.md)
      private static const ROUND_IDS:uint = 0x6F000000;

      // item ids
      private static const AK74_ID:int = 14;

      private static const HELMET_ID:int = 13;

      private static const SCOPE_ID:int = 31;

      private static const DEVICE_ID:int = 32;

      private static const GRIP_ID:int = 33;

      private static const MAGAZINE_ID:int = 41;

      private static const OPTIC_A_ID:int = 45;

      private static const LOCKED_SELLER:int = 1;

      private var loader:Loader = new Loader();

      private var domain:ApplicationDomain;

      private var lobby:MovieClip;

      private var inventory:*;

      private var window:*;

      private var shop:*;

      private var english:Object;

      // the shop's buys (GangShop.buyFunction), the profile's moves (its relocate function), the
      // RangeEntry.CHOSEN events
      private var buys:Array = [];

      private var moves:Array = [];

      private var chosen:Array = [];

      // the recorded calls' index where the sandbox open now opened (-1: none open)
      private var openedAt:int = -1;

      private var boxes:Sprite;

      private var failures:Array = [];

      private var frames:int = 0;

      private var step:int = 0;

      private var wait:int = 0;

      public function SandboxHarness()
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
               trace("SANDBOX error " + e.error + (e.error is Error ? " " + Error(e.error).getStackTrace() : ""));
            }
         });
         loader.load(new URLRequest("lobby_menu.swf"),new LoaderContext(false,new ApplicationDomain()));
      }

      private function C(name:String) : Class
      {
         return domain.getDefinition(name) as Class;
      }

      private function D(name:String) : Object
      {
         return domain.getDefinition(name);
      }

      private function Category(name:String) : int
      {
         return D("survarium.constants.ItemCategory")[name];
      }

      private function loaded(e:Event) : void
      {
         var at:String = "the classes";
         try
         {
            domain = loader.contentLoaderInfo.applicationDomain;
            var Scene:Object = D("MainScene");
            Scene.stage = this;
            Scene.scaleFactor = 1;
            english = HarnessText.DATA["english"];
            var words:Object = {buy:"Buy",sell:"Sell",wear:"Wear",drop:"Drop",fix:"Repair",non_faction_items:"Any",item_piece_postfix:" pcs",close:"Close",confirm:"Confirm",cancel:"Cancel",ok:"OK",scope_window_title:"Attachments",btn_upgrade_label:"Appearance"};
            for(var k:String in english)
            {
               words[k] = english[k];
            }
            D("survarium.data.LocalizationData").setData(words);
            at = "the icons";
            var Container:Class = C("survarium.data.IconContainer");
            for each(var icons:String in ["weapons","equipment","consumables","factionItemIcons","bundles","decals","camo","camo_paint","camo_big","vouchers","modifiers"])
            {
               new Container(icons,8,8,new BitmapData(8,8,true,0xff808080),false,1,0,0,false);
            }
            at = "the items";
            var S:int = Category("SCOPES");
            var descriptor:* = new (C("survarium.data.ItemDescriptor"))("InventoryItems");
            descriptor.setItemsDictionary([item(AK74,Category("ASSAULT_RIFLES"),"AK-74",false),item(HK416,Category("ASSAULT_RIFLES"),"HK416",false),item(PISTOL,Category("PISTOLS"),"Locked pistol",false),item(HELMET,Category("HELMETS"),"Helmet",false),item(SCOPE,S,"Scope",false),item(OPTIC_A,S,"DeltaPoint",false),item(OPTIC_B,S,"RSA-S",false),item(DEVICE,S,"Muzzle brake",false),item(DEVICE_SHOP,S,"Shop brake",false),item(GRIP,S,"Grip",false),item(GRIP_LOCKED,S,"Locked grip",false),item(MAGAZINE,S,"Paired magazine",false),item(BARREL,S,"Long barrel",false),item(LEGS,S,"Legs",false),item(STOCK,S,"Stock",false),item(ROUND_A,Category("ASSAULT_RIFLE_AMMO"),"5.45 PS",true),item(ROUND_B,Category("ASSAULT_RIFLE_AMMO"),"5.45 BP",true),item(ROUND_PISTOL,Category("PISTOL_AMMO"),"9x18",true)]);
            at = "the pairs";
            var Window:Object = D("survarium.upgrade.UpgradeWindow");
            for each(var fit:int in [SCOPE,DEVICE,DEVICE_SHOP,GRIP,GRIP_LOCKED,MAGAZINE,BARREL,LEGS,STOCK])
            {
               Window.addCompatibility(AK74,fit);
            }
            for each(fit in [OPTIC_A,OPTIC_B,SCOPE,DEVICE,DEVICE_SHOP,GRIP])
            {
               Window.addCompatibility(HK416,fit);
            }
            D("survarium.item.ItemFactory").setItemsCompatibility([pair(ROUND_A,AK74),pair(ROUND_B,AK74),pair(ROUND_A,HK416),pair(ROUND_PISTOL,PISTOL)]);
            at = "the shop";
            shop = new (C("survarium.controls.GangShop"))();
            shop.registerItemDescriptor(descriptor);
            shop.setupLevelData([{faction_id:LOCKED_SELLER,level:5,name:"Level 5",reputation:100}]);
            var offers:Array = [AK74,HK416,HELMET,SCOPE,OPTIC_A,OPTIC_B,DEVICE,DEVICE_SHOP,GRIP,MAGAZINE,BARREL,LEGS,STOCK].map(function(dictId:int, i:int, a:Array):Object
            {
               return offer(dictId,0,0);
            });
            shop.setupShopItems(offers.concat([offer(GRIP_LOCKED,LOCKED_SELLER,5),offer(PISTOL,LOCKED_SELLER,5)]));
            D("survarium.controls.GangShop").buyFunction = function(... args):Boolean
            {
               trace("SANDBOX buy asked: dict " + args[2]);
               buys.push(args[2]);
               return true;
            };
            at = "the lobby";
            lobby = new MovieClip();
            addChild(lobby);
            D("survarium.controls.SrvContextMenu").registerStage(stage,lobby);
            var profile:* = new (C("SrvLocalPlayerProfile"))();
            profile.setAmmoShare(D("survarium.ammo.AmmoShareLite").getInstance());
            lobby.player_profile = profile;
            lobby.addChild(profile);
            var card:* = new (C("SrvSelectedItemControl"))();
            lobby.item_control = card;
            inventory = new (C("SrvInventoryReskin"))();
            inventory.name = "inventory_list";
            inventory.x = 1110;
            lobby.inventory_list = inventory;
            lobby.addChild(inventory);
            lobby.addChild(card);
            card.setInventory(inventory);
            inventory.registerItemDescriptor(descriptor);
            profile.registerInventory(inventory);
            profile.paperDoll.ammoControl = new (C("survarium.ammo.AmmoShareControll"))();
            profile.paperDoll.ammoControl.registerInventory(inventory);
            inventory.item_control = card;
            profile.registerRelocateFunction(function(list:Array):Boolean
            {
               trace("SANDBOX move asked");
               moves.push(list);
               return true;
            });
            at = "the window";
            // as LobbyMenu makes it: the movie's window symbol, on the lobby, given the inventory
            window = new (C("SrvModifiersControlReskin"))();
            lobby.addChild(window);
            window.validateNow();
            window.setInventory(inventory);
            window.visible = false;
            // LobbyMenu.closeModifierWindow: the window hidden, its sandbox ended (not its
            // focusCategory: the filter tabs' buttons throw in Ruffle, colorTransform null)
            window.addEventListener(Event.CLOSE,function(e:Event):void
            {
               window.visible = false;
               window.endSandbox();
            });
            inventory.addEventListener(String(D("survarium.range.RangeEntry").CHOSEN),this.onChosen);
            at = "the boxes";
            var Message:* = D("survarium.controls.Message");
            boxes = new Sprite();
            lobby.addChild(boxes);
            Message.initStage(boxes);
            Message.registerBackground(Sprite);
            Message.registerMessage("apply",C("survarium.messages.MessageApply"));
            addEventListener(Event.ENTER_FRAME,this.tick);
         }
         catch(err:Error)
         {
            finish("fail: " + at + ": " + err + " " + err.getStackTrace());
         }
      }

      private static function item(dictId:int, category:int, name:String, stack:Boolean) : Object
      {
         return {dictId:dictId,category:category,name:name,level:1,icon_row:1,icon_column:1,is_stack:stack,modifiers:[],item_properties:[],decal_available:2,camo_available:1};
      }

      private static function pair(first:int, second:int) : Object
      {
         return {first_item_dict_id:first,second_item_dict_id:second};
      }

      private static function offer(dictId:int, seller:int, level:int) : Object
      {
         return {dictId:dictId,faction_id:seller,level:level,cost:100,condition_or_stack:10000};
      }

      private static function owned(id:uint, dictId:int, value:int = 10000) : Object
      {
         return {id:id,dictId:dictId,faction_id:0,condition_or_stack:value,modifiers:[],rarity_level:0,repair_time:0,reroll_time:0,is_attached_to:0,upgrades:[]};
      }

      // The account: the AK-74 (its magazine part rolled on: modification 101), its scope, muzzle
      // device and grip, the magazine, one DeltaPoint, a helmet, and every round (ammo.md).
      private function account() : Array
      {
         var rifle:Object = owned(AK74_ID,AK74);
         rifle.modifiers = [{id:101,state:0,props:[],icon:0}];
         return [rifle,owned(HELMET_ID,HELMET),owned(SCOPE_ID,SCOPE),owned(DEVICE_ID,DEVICE),owned(GRIP_ID,GRIP),owned(MAGAZINE_ID,MAGAZINE),owned(OPTIC_A_ID,OPTIC_A),owned(ROUND_IDS + ROUND_A,ROUND_A,100000),owned(ROUND_IDS + ROUND_B,ROUND_B,100000),owned(ROUND_IDS + ROUND_PISTOL,ROUND_PISTOL,100000)];
      }

      // The AK-74 as the account has it: its kit record (the scope its own, naming the device), the
      // magazine by its modification.
      private function wearKit() : void
      {
         inventory.getInventoryItem(AK74_ID).upgrades = [{id:SCOPE_ID,param:3,kit_own:3,kit_camo:0,kit_muzzle:DEVICE,kit_grip:0,kit_second:0,kit_side:0}];
      }

      // LobbyMenu.openRangeSandbox for the menu's weapon.
      private function onChosen(e:*) : void
      {
         chosen.push(e.item.dictId + "#" + e.item.itemId);
         if(inventory.isShop)
         {
            inventory.toggleShopMode(false);
         }
         window.visible = true;
         openedAt = calls().length;
         window.openSandbox(e.item);
      }

      private function tick(e:Event) : void
      {
         if(++frames < 10 || --wait > 0)
         {
            return;
         }
         wait = 5;
         try
         {
            if(!this.run(step++))
            {
               removeEventListener(Event.ENTER_FRAME,this.tick);
               finish(failures.length == 0 ? "pass" : "fail: " + failures.join("; "));
            }
         }
         catch(err:Error)
         {
            removeEventListener(Event.ENTER_FRAME,this.tick);
            finish("fail: step " + (step - 1) + ": " + err + " " + err.getStackTrace());
         }
      }

      // One step; false when they are done.
      private function run(at:int) : Boolean
      {
         var Profile:Object = D("survarium.player.LocalPlayerProfile");
         var Sandbox:Object = D("survarium.range.RangeSandbox");
         var Launch:Object = D("survarium.range.RangeLaunch");
         var go:String = String(english["st_srp_range_go"]);
         var start:int = 0;
         var told:Array = [];
         switch(at)
         {
            case 0:
               inventory.fillSellers([{faction_id:LOCKED_SELLER,name:"Seller"}]);
               inventory.sellersTabPage.selectedIndex = 0;
               inventory.toggleShopMode(false);
               inventory.filterItems(null);
               inventory.optionControl.checkbox_all_traders.selected = true;
               var entries:Array = [];
               shop.forEachItem(function(entry:*):Boolean
               {
                  entries.push(entry);
                  return false;
               });
               inventory.setupShopItems(entries);
               inventory.setupBundleData([]);
               inventory.setupInventoryData(account());
               // Answer the profile's initial loadout query as the lobby does. Its two-second
               // retry otherwise fires during the sandbox on slower runs.
               D("survarium.player.LocalPlayerProfile").presetsTake([
                  {place:2090000000,nickname:"P2;L;0;0;1;0;-1"},
                  {place:2090000001,nickname:"1;1;1;1"}
               ]);
               wearKit();
               require(inventory.roundsFor(AK74).join(",") == ROUND_A + "," + ROUND_B,"the AK-74's rounds are [" + inventory.roundsFor(AK74).join(",") + "]");
               return true;
            case 1:
               // the stock workshop of the owned rifle, as LobbyMenu.openModifierWindow opens it
               window.visible = true;
               window.setData(inventory.getInventoryItem(AK74_ID),true,-1);
               require(dictOf(window.camoSlot) == SCOPE && dictOf(window.muzzleSlot) == DEVICE && dictOf(window.partSlots[0]) == MAGAZINE,"the stock window shows what the rifle wears: [" + [dictOf(window.camoSlot),dictOf(window.muzzleSlot),dictOf(window.partSlots[0])].join(",") + "]");
               calls().length = 0;
               doubleClick(inventory.getInventoryItem(GRIP_ID));
               window.gripSlot.dropSlot();
               require(sent().join("; ") == "relocate_upgrade_item " + AK74_ID + " " + GRIP_ID + " 5; drop_upgrade_item " + AK74_ID + " " + GRIP_ID,"the stock window sent [" + sent().join("; ") + "]");
               window.closePopup();
               require(window.visible == false,"the stock window closed");
               // the sandbox from the menu: the owned rifle's row
               inventory.inventoryTabPage.selectedIndex = 0;
               rightClick(row(AK74_ID));
               return true;
            case 2:
               calls().length = 0;
               chooseRange("the AK-74's row");
               require(chosen.join(",") == AK74 + "#" + AK74_ID,"the AK-74's row handed on [" + chosen.join(",") + "]");
               require(window.visible && Sandbox.isOpen,"no sandbox opened for the AK-74");
               expectHeld("the AK-74 as it wears its kit",[SCOPE,DEVICE,0,0,MAGAZINE,0,0,0]);
               // the parts mask: the magazine is the first of 2682, 2683, 2685, 2686
               expectPreview("the AK-74 opened","2296 2150 2601 0 0 0 1 14");
               require(window.sandbox.round == ROUND_A && window.sandboxPanel.visible,"the round is " + window.sandbox.round + ", the strip shown " + window.sandboxPanel.visible);
               require(String(window.btnAccept.label) == "Close","the footer button says " + window.btnAccept.label);
               require(!window.rangeStrip.visible,"the sandbox shows the owned workshop's range button too");
               require(!window.deskTake.visible,"the desk's Take shown in the lobby's sandbox");
               require(!window.secondSightSlot.visible,"a rifle without second sights shows its slot");
               // the list: every attachment that fits, owned ones once, the locked grip too, no price
               var listed:Array = rows().map(function(r:*, i:int, a:Array):String
               {
                  return r.data.dictId + (r.data.descriptor == 200 ? "s" : "");
               });
               trace("SANDBOX the list: " + listed.join(", "));
               for each(var wanted:String in [String(SCOPE),String(DEVICE),String(GRIP),String(MAGAZINE),DEVICE_SHOP + "s",GRIP_LOCKED + "s",BARREL + "s",LEGS + "s",STOCK + "s"])
               {
                  require(listed.indexOf(wanted) != -1,"the list lacks " + wanted);
               }
               require(listed.indexOf(SCOPE + "s") == -1 && listed.indexOf(GRIP + "s") == -1,"an owned attachment listed twice");
               for each(var r:* in rows())
               {
                  if(r.data.descriptor == 200)
                  {
                     require(r.labelCost == null || r.labelCost.visible == false,"a price on the shop tile of " + r.data.name);
                  }
               }
               return true;
            case 3:
               // the locked grip, then the owned one, into the grip's slot
               doubleClick(shopEntry(GRIP_LOCKED));
               expectHeld("the locked grip",[SCOPE,DEVICE,GRIP_LOCKED,0,MAGAZINE,0,0,0]);
               expectPreview("the locked grip","2296 2150 2601 2660 0 0 1 14");
               doubleClick(inventory.getInventoryItem(GRIP_ID));
               expectHeld("the owned grip over it",[SCOPE,DEVICE,GRIP,0,MAGAZINE,0,0,0]);
               // the long barrel is refused while the device is on
               doubleClick(shopEntry(BARREL));
               expectHeld("the barrel with the device on",[SCOPE,DEVICE,GRIP,0,MAGAZINE,0,0,0]);
               // the device's drop button, then the barrel goes on and the device does not
               window.muzzleSlot.dropSlot();
               expectHeld("the device dropped",[SCOPE,0,GRIP,0,MAGAZINE,0,0,0]);
               doubleClick(shopEntry(BARREL));
               expectHeld("the barrel",[SCOPE,0,GRIP,0,MAGAZINE,BARREL,0,0]);
               expectPreview("the barrel","2296 2150 0 2659 0 0 3 14");
               start = previews();
               doubleClick(inventory.getInventoryItem(DEVICE_ID));
               expectHeld("the device with the barrel on",[SCOPE,0,GRIP,0,MAGAZINE,BARREL,0,0]);
               require(previews() == start,"a refused device told the bench");
               // the barrel off, a shop device dropped on its slot
               window.partSlots[1].dropSlot();
               dropOn(window.muzzleSlot,shopEntry(DEVICE_SHOP));
               expectHeld("the shop device dropped on its slot",[SCOPE,DEVICE_SHOP,GRIP,0,MAGAZINE,0,0,0]);
               // the legs and the stock, the scope off
               doubleClick(shopEntry(LEGS));
               doubleClick(shopEntry(STOCK));
               window.camoSlot.dropSlot();
               expectHeld("the legs and the stock, no scope",[0,DEVICE_SHOP,GRIP,0,MAGAZINE,0,LEGS,STOCK]);
               expectPreview("the legs and the stock","2296 0 2602 2659 0 0 13 14");
               // the round's arrows, round the list
               click(window.sandboxPanel.nextRound);
               require(window.sandbox.round == ROUND_B,"the next round is " + window.sandbox.round);
               click(window.sandboxPanel.nextRound);
               require(window.sandbox.round == ROUND_A,"the round after the last is " + window.sandbox.round);
               click(window.sandboxPanel.prevRound);
               require(window.sandbox.round == ROUND_B,"the round before the first is " + window.sandbox.round);
               // no right-click menu; a double click on what fits nothing buys nothing
               rightClick(shopRowOf(DEVICE_SHOP));
               require(menu("a shop device's tile in the sandbox") == null,"a right-click menu in the sandbox");
               doubleClick(shopEntry(HK416));
               // the account's doors asked directly: shut
               start = calls().length;
               Profile.itemCall("relocate_upgrade_item",AK74_ID,GRIP_ID,5);
               Profile.itemCallTold(function(step:int):void
               {
                  told.push(step);
               },"drop_upgrade_item",AK74_ID,GRIP_ID);
               lobby.player_profile.relocate([{id:HELMET_ID}]);
               Profile.sell(HELMET_ID,1,25,false,1);
               require(calls().length == start,"an item call, a move or a sale left the sandbox: [" + since(start) + "]");
               require(told.length == 1 && told[0] == D("survarium.data.Guesses").DROP,"itemCallTold was told [" + told.join(",") + "]");
               return true;
            case 4:
               // Reset: the rifle as it wears its kit, the first round
               click(window.sandboxPanel.resetButton);
               expectHeld("Reset",[SCOPE,DEVICE,0,0,MAGAZINE,0,0,0]);
               expectPreview("Reset","2296 2150 2601 0 0 0 1 14");
               require(window.sandbox.round == ROUND_A,"Reset's round is " + window.sandbox.round);
               doubleClick(inventory.getInventoryItem(GRIP_ID));
               click(window.sandboxPanel.nextRound);
               // Go
               checkSandboxCalls("the AK-74's sandbox");
               start = calls().length;
               click(window.sandboxPanel.goButton);
               var text:String = "SR1;2296;14;2150;2601;2659;0;0;" + ROUND_B + ";2682";
               require(since(start) == "srp_range_preview_exit; find_players " + text,"Go sent [" + since(start) + "], not the bench's exit and find_players " + text);
               require(!window.visible && !Sandbox.isOpen && Launch.running,"after Go: the window " + window.visible + ", the sandbox " + Sandbox.isOpen + ", the launch " + Launch.running);
               checkDoors("the AK-74's sandbox");
               D("survarium.controls.Modals").escape();
               // the buyable HK416 in the shop
               chosen.length = 0;
               inventory.toggleShopMode(true);
               inventory.inventoryTabPage.selectedIndex = 0;
               inventory.itemsTileList.selectedIndex = -1;
               return true;
            case 5:
               rightClick(shopRowOf(HK416));
               return true;
            case 6:
               chooseRange("the HK416's shop entry");
               require(chosen.join(",") == HK416 + "#0","the HK416's entry handed on [" + chosen.join(",") + "]");
               require(Sandbox.isOpen && window.secondSightSlot.visible,"no sandbox, or no second sight's slot, for the HK416");
               expectHeld("the HK416 from nothing",[0,0,0,0,0,0,0,0]);
               expectPreview("the HK416 opened","2218 0 0 0 0 0 0 0");
               var optics:int = rows().filter(function(r:*, i:int, a:Array):Boolean
               {
                  return r.data.dictId == OPTIC_A;
               }).length;
               require(optics == 1,"the owned optic listed " + optics + " times");
               // the second sight's slot chosen, the shop optic into it, then the right side
               choose(window.secondSightSlot);
               doubleClick(shopEntry(OPTIC_B));
               expectHeld("the second sight",[0,0,0,OPTIC_B,0,0,0,0]);
               expectPreview("the second sight","2218 0 0 0 2116 0 0 0");
               require(window.placement.visible,"no side switch for the second sight");
               click(window.placement.sideButtons[1]);
               require(window.sandbox.side == 1,"the side is " + window.sandbox.side);
               expectPreview("the right side","2218 0 0 0 2116 1 0 0");
               // the scope's slot chosen, the owned optic into it
               choose(window.camoSlot);
               doubleClick(inventory.getInventoryItem(OPTIC_A_ID));
               expectHeld("the optic as the scope",[OPTIC_A,0,0,OPTIC_B,0,0,0,0]);
               checkSandboxCalls("the HK416's sandbox");
               start = calls().length;
               require(window.sandboxGo() == true,"the HK416's Go started nothing");
               text = "SR1;2218;0;2112;0;0;2116;1;" + ROUND_A + ";";
               require(since(start) == "srp_range_preview_exit; find_players " + text,"the HK416's Go sent [" + since(start) + "], not find_players " + text);
               checkDoors("the HK416's sandbox");
               D("survarium.controls.Modals").escape();
               // the pistol sold only locked: the locked seller's items
               chosen.length = 0;
               inventory.toggleShopMode(true);
               inventory.inventoryTabPage.selectedIndex = 0;
               inventory.optionControl.checkbox_all_traders.selected = false;
               inventory.sellersTabPage.selectedIndex = 1;
               return true;
            case 7:
               var locked:* = shopRowOf(PISTOL);
               require(locked.data.canBuy == false,"the pistol's entry is locked");
               require(locked.lockedText.visible && locked.itemRenderer.labelCost.visible,"the real shop needs the lock and price");
               rightClick(locked);
               return true;
            case 8:
               chooseRange("the locked pistol's entry",true);
               require(chosen.join(",") == PISTOL + "#0","the pistol's entry handed on [" + chosen.join(",") + "]");
               require(Sandbox.isOpen && window.visible,"no sandbox for the locked pistol");
               var shown:Array = [window.camoSlot,window.secondSightSlot,window.muzzleSlot,window.gripSlot].concat(window.partSlots).filter(function(s:*, i:int, a:Array):Boolean
               {
                  return s.visible;
               });
               require(shown.length == 0,shown.length + " slots shown for a pistol nothing fits");
               var line:* = window.container.getChildByName("sandboxNothingFits");
               require(line != null && line.visible && line.text == english["st_srp_range_nothing_fits"],"the pistol's window shows no line saying nothing fits");
               require(window.sandboxPanel.visible && window.sandbox.round == ROUND_PISTOL && window.sandboxPanel.goButton.enabled,"the pistol's strip: shown " + window.sandboxPanel.visible + ", round " + window.sandbox.round);
               expectPreview("the pistol opened","9014 0 0 0 0 0 0 0");
               checkSandboxCalls("the pistol's sandbox");
               start = calls().length;
               click(window.sandboxPanel.goButton);
               text = "SR1;9014;0;0;0;0;0;0;" + ROUND_PISTOL + ";";
               require(since(start) == "srp_range_preview_exit; find_players " + text,"the pistol's Go sent [" + since(start) + "]");
               checkDoors("the pistol's sandbox");
               D("survarium.controls.Modals").escape();
               inventory.optionControl.checkbox_all_traders.selected = true;
               inventory.sellersTabPage.selectedIndex = 0;
               inventory.toggleShopMode(false);
               inventory.inventoryTabPage.selectedIndex = 0;
               return true;
            case 9:
               // closed with no Go: the bench's exit, the doors open again; the stock window as before
               window.visible = true;
               openedAt = calls().length;
               window.openSandbox(inventory.getInventoryItem(AK74_ID));
               doubleClick(inventory.getInventoryItem(GRIP_ID));
               start = calls().length;
               window.closePopup();
               require(since(start) == "srp_range_preview_exit","the close sent [" + since(start) + "]");
               require(!Sandbox.isOpen && !window.visible && String(window.btnAccept.label) == "Confirm","after the close: the sandbox " + Sandbox.isOpen + ", the footer " + window.btnAccept.label);
               checkDoors("the closed sandbox");
               start = calls().length;
               window.visible = true;
               window.setData(inventory.getInventoryItem(AK74_ID),true,-1);
               require(dictOf(window.gripSlot) == 0,"the stock window shows the sandbox's grip");
               doubleClick(inventory.getInventoryItem(GRIP_ID));
               require(calls().slice(start).indexOf("relocate_upgrade_item " + AK74_ID + " " + GRIP_ID + " 5") != -1,"the stock window after the sandbox sent [" + since(start) + "]");
               window.closePopup();
               trace("SANDBOX the calls: " + calls().length + " recorded");
               return true;
            case 10:
               // The owned workshop's "Go to shooting range" (UpgradeWindow.rangeGo): on both pages,
               // clear of the window, the second sight's band and the preview hint
               openStock(-1);
               require(window.rangeStrip.visible && String(window.rangeStrip.goButton.caption.text) == go,"the owned AK-74's workshop: the range button shown " + window.rangeStrip.visible + ", says " + window.rangeStrip.goButton.caption.text);
               checkStripPlace("the attachments page");
               openStock(1);
               require(window.rangeStrip.visible,"no range button on the appearance page");
               checkStripPlace("the appearance page");
               // the round picker: the rifle's rounds, the first chosen (as the sandbox starts)
               var picker:* = window.rangeStrip.picker;
               require(window.rangeRound == ROUND_A && String(picker.roundName.text) == "5.45 PS" && picker.prevRound.enabled && picker.nextRound.enabled,"the picker: round " + window.rangeRound + ", shows " + picker.roundName.text);
               require(String(picker.ammoLabel.text) == english["st_srp_range_ammo"],"the picker's label says " + picker.ammoLabel.text);
               // pressed: the window closes, then the long form of the rifle as the account has it
               // (scope, muzzle device, magazine) with the round shown, nothing else
               var ownedAsk:String = "SR1;" + AK74 + ";" + AK74_ID + ";" + SCOPE + ";" + DEVICE + ";0;0;0;";
               start = calls().length;
               click(window.rangeStrip.goButton);
               require(asked(start) == "find_players " + ownedAsk + ROUND_A + ";" + MAGAZINE,"the range button sent [" + asked(start) + "], not find_players " + ownedAsk + ROUND_A + ";" + MAGAZINE);
               require(!window.visible && Launch.running && Launch.shownText == english["st_srp_range_preparing"],"after the range button: the window " + window.visible + ", the launch " + Launch.running + ", the box " + Launch.shownText);
               checkDoors("the range button");
               // while the launch runs: not offered, and a press does nothing
               openStock(-1);
               require(!window.rangeStrip.visible,"the range button shown while a launch runs");
               start = calls().length;
               require(window.rangeGo() == false && asked(start) == "" && window.visible,"a press while a launch runs sent [" + asked(start) + "]");
               window.closePopup();
               // refused (busy): the box says so, the button is offered again
               require(Launch.take([{place:2085000000,nickname:"R1;no;3"}]) == true,"the range did not take R1;no;3");
               require(!Launch.running && Launch.shownText == english["st_srp_range_refused_busy"],"no;3: the launch " + Launch.running + ", the box " + Launch.shownText);
               D("survarium.controls.Modals").escape();
               openStock(-1);
               require(window.rangeStrip.visible,"the range button is not offered again after a refusal");
               // another round: kept through the account's update, sent; the window opened again
               // starts from the first
               click(window.rangeStrip.picker.nextRound);
               require(window.rangeRound == ROUND_B && String(window.rangeStrip.picker.roundName.text) == "5.45 BP","the next round is " + window.rangeRound + ", shown " + window.rangeStrip.picker.roundName.text);
               start = calls().length;
               window.setData(inventory.getInventoryItem(AK74_ID),false);
               require(window.rangeRound == ROUND_B,"the account's update put the round back to " + window.rangeRound);
               click(window.rangeStrip.picker.nextRound);
               click(window.rangeStrip.picker.prevRound);
               require(window.rangeRound == ROUND_B && asked(start) == "","the arrows: round " + window.rangeRound + ", sent [" + asked(start) + "]");
               click(window.rangeStrip.goButton);
               require(asked(start) == "find_players " + ownedAsk + ROUND_B + ";" + MAGAZINE,"with another round the range button sent [" + asked(start) + "], not find_players " + ownedAsk + ROUND_B + ";" + MAGAZINE);
               checkDoors("the range button with another round");
               require(Launch.take([{place:2085000000,nickname:"R1;no;3"}]) == true,"the range did not take the second R1;no;3");
               D("survarium.controls.Modals").escape();
               openStock(-1);
               require(window.rangeStrip.visible && window.rangeRound == ROUND_A,"opened again: the button " + window.rangeStrip.visible + ", the round " + window.rangeRound);
               window.closePopup();
               return true;
            case 11:
               // where the inventory's entry is not offered, no button: in a squad, while a search runs
               var Info:Object = D("survarium.controls.PlayerInfo");
               var Scene:Object = D("MainScene");
               Info.isInSquad = true;
               openStock(-1);
               require(!window.rangeStrip.visible,"the range button shown in a squad");
               start = calls().length;
               require(window.rangeGo() == false && asked(start) == "","a press in a squad sent [" + asked(start) + "]");
               window.closePopup();
               Info.isInSquad = false;
               Scene.activeMatchMaking = true;
               openStock(-1);
               require(!window.rangeStrip.visible,"the range button shown while a search runs");
               window.closePopup();
               Scene.activeMatchMaking = false;
               // not a weapon: none
               window.visible = true;
               window.setData(inventory.getInventoryItem(HELMET_ID),true,-1);
               require(!window.rangeStrip.visible,"the range button shown for a helmet");
               window.closePopup();
               // the sandbox of the same rifle: its own Go only; its close leaves none behind
               window.visible = true;
               openedAt = calls().length;
               window.openSandbox(inventory.getInventoryItem(AK74_ID));
               require(!window.rangeStrip.visible && window.sandboxPanel.visible,"the sandbox: the range button " + window.rangeStrip.visible + ", its strip " + window.sandboxPanel.visible);
               window.closePopup();
               require(!window.rangeStrip.visible,"the range button left shown after the sandbox closed");
               openStock(-1);
               require(window.rangeStrip.visible,"the range button not offered after the sandbox");
               window.closePopup();
               D("survarium.controls.Modals").escape();
               return true;
            case 12:
               checkDesk();
               return true;
         }
         return false;
      }

      private function deskTiles() : Object
      {
         var items:* = inventory.itemsTileList.dataProvider;
         var found:Object = {};
         for each(var item:* in items)
         {
            require(!found[item.name],"duplicate tile " + item.name);
            found[item.name] = item;
         }
         return found;
      }

      // A locked shop offer uses the same recycled renderer at the desk and in the lobby.
      // Test its actual child clips. Keeping canBuy intact is essential when the desk closes.
      private function checkTrialCard(dictId:int) : void
      {
         var tile:* = shopRowOf(dictId);
         tile.validateNow();
         var card:* = tile.itemRenderer;
         require(!tile.data.canBuy && tile.data.cost > 0,"changed the shop offer " + dictId);
         require(!tile.lockedText.visible && !card.labelCost.visible,"price or unlock condition on " + dictId);
         require(!card.textLevel.visible && !card.sellerIcon.visible,"seller or rank on " + dictId);
         require(card.iconRenderer.alpha == 1 && card.alpha == 1,"dimmed a trial item " + dictId);
         require(!card.bottomBackground || card.bottomBackground.y == 95,"reserved a price row on " + dictId);
      }

      private function pressDesk(item:*) : void
      {
         var EventType:Class = C("scaleform.clik.events.ListEvent");
         var list:* = inventory.itemsTileList;
         var index:int = list.dataProvider.indexOf(item);
         require(index >= 0,"clicked an unlisted item " + item);
         list.dispatchEvent(new EventType(EventType.ITEM_CLICK,false,true,index,-1,-1,list.getRendererAt(index,0),item));
      }

      // The size the lobby draws the two windows at that the desk borrows: the list's frame, and
      // the workshop's column of an owned rifle.
      private function borrowedSizes(when:String) : String
      {
         openStock(-1);
         var sizes:String = "list " + inventory.background.getBounds(lobby) + ", workshop's scale " + window.container.scaleX + " " + window.container.scaleY;
         window.closePopup();
         trace("SANDBOX " + when + ": " + sizes);
         return sizes;
      }

      private function checkDesk() : void
      {
         openStock(-1);
         var stockFoot:String = foot();
         window.closePopup();
         var desk:Object = D("survarium.range.DeskMode");
         var sizes:String = borrowedSizes("before the desk");
         var start:int = calls().length;
         var held:Object = {};
         held[7] = inventory.listedByDictId(MAGAZINE);
         inventory.visible = false;
         var oldX:Number = inventory.x;
         var oldY:Number = inventory.y;
         var oldItems:* = inventory.itemsTileList.dataProvider;
         var oldRows:* = inventory.itemsTileList.getBounds(lobby);
         desk.begin(lobby,inventory,window,AK74,{held:held,side:0,round:ROUND_B});
         var list:* = inventory.itemsTileList;
         require(inventory.visible && list.visible && !window.visible && !desk.fitting,"the desk opens the lobby's weapons list");
         require(!inventory.inventoryTabPage.visible && !inventory.sellersTabPage.visible && !inventory.checkboxCompareItems.visible && !inventory.itemControlPanel.visible && !lobby.player_profile.visible,"general inventory controls at the desk");
         require(inventory.optionControl.visible && rows().length > 0,"no gun filters or rendered lobby items");
         var tiles:Object = deskTiles();
         require(tiles["AK-74"] && tiles["HK416"] && tiles["Locked pistol"] && !tiles["Helmet"] && !tiles["Grip"],"weapons only, including the locked pistol");
         checkTrialCard(PISTOL);
         require(!shopRowOf(HK416).itemRenderer.labelCost.visible,"price on a buyable gun");
         require(list.selectedIndex >= 0 && list.dataProvider[list.selectedIndex] == tiles["AK-74"],"selected lobby tile " + list.selectedIndex);
         require(since(start).indexOf("srp_desk_preview " + AK74 + " 0 0 0 0 0 1 " + ROUND_B) >= 0,"the previous build preview on opening: " + since(start));
         pressDesk(tiles["AK-74"]);
         require(inventory.visible && desk.fitting && window.sandbox.round == ROUND_B,"choosing the in-hand gun lost its round");
         var column:* = window.container.getBounds(lobby);
         var bounds:* = inventory.background.getBounds(lobby);
         require(bounds.left >= column.right && bounds.right <= 1280 && bounds.top >= 0 && bounds.bottom <= 720,"desk list " + bounds + " covers the fitting slots " + column);
         require(column.top >= 0 && column.bottom <= 720,"fitting slots leave the screen " + column);
         // TileListSmoothR keeps extra rows outside the viewport for smooth scrolling.
         var viewport:* = list.mask.getBounds(lobby);
         require(viewport.top > inventory.label.getBounds(lobby).bottom && viewport.bottom < bounds.bottom,"list viewport " + viewport + " outside " + bounds);
         expectHeld("the desk build in hand",[0,0,0,0,MAGAZINE,0,0,0]);
         tiles = deskTiles();
         require(tiles["Locked grip"] && !tiles["AK-74"] && !tiles["RSA-S"],"only fitting parts for this weapon");
         choose(window.gripSlot);
         tiles = deskTiles();
         require(tiles["Grip"] && !tiles["Scope"],"choosing a slot filters the list");
         checkTrialCard(GRIP_LOCKED);
         pressDesk(tiles["Locked grip"]);
         expectHeld("the desk fitted a locked grip",[0,0,GRIP_LOCKED,0,MAGAZINE,0,0,0]);
         start = calls().length;
         click(window.sandboxPanel.goButton);
         require(since(start) == "srp_desk_pick " + AK74 + " 0 0 " + GRIP_LOCKED + " 0 0 1 " + ROUND_B,"the desk took [" + since(start) + "]");
         // the column's own Take over Back: the same order, clear of the slots and inside the frame
         window.deskTake.validateNow();
         window.btnAccept.validateNow();
         var take:* = window.deskTake.getBounds(window.container);
         var back:* = window.btnAccept.getBounds(window.container);
         var frame:* = window.container.background.getBounds(window.container);
         trace("SANDBOX desk column: frame " + frame + ", Take " + take + ", Back " + back);
         require(window.deskTake.visible && window.deskTake.enabled && window.deskTake.label == english["st_srp_desk_take_short"] && window.btnAccept.label == english["st_srp_rooms_back"],"the column's buttons say " + window.deskTake.label + ", " + window.btnAccept.label);
         require(take.bottom <= back.top && take.left == back.left && take.width == back.width && back.bottom <= frame.bottom,"Take " + take + " is not right above Back " + back + " in " + frame);
         var shown:Array = [window.camoSlot,window.muzzleSlot,window.gripSlot].concat(window.partSlots).filter(function(slot:*, n:int, a:Array):Boolean
         {
            return slot.visible;
         }).sortOn("y",Array.NUMERIC);
         // LABEL_BOTTOM: a slot's label ends 136 under its place
         require(shown[3].y + 136 <= take.top,"the fourth slot at " + shown[3].y + " reaches Take " + take);
         start = calls().length;
         click(window.deskTake);
         require(since(start) == "srp_desk_pick " + AK74 + " 0 0 " + GRIP_LOCKED + " 0 0 1 " + ROUND_B,"the column's Take sent [" + since(start) + "]");
         desk.end(false);
         require(!desk.on && !window.visible && !window.sandbox && !inventory.visible,"the desk left a window behind");
         require(inventory.x == oldX && inventory.y == oldY && list.dataProvider == oldItems && list.getBounds(lobby).equals(oldRows),"the desk changed the lobby list");
         var once:String = borrowedSizes("after the desk");
         inventory.visible = false;
         start = calls().length;
         // Close over a shop row with the very same dictionary entry. Its lobby redraw
         // takes place before the desk releases the account guard.
         var Provider:Class = C("scaleform.clik.data.DataProvider");
         var savedOffer:* = shopEntry(PISTOL);
         list.dataProvider = new Provider([savedOffer]);
         list.validateNow();
         desk.begin(lobby,inventory,window,0,null);
         inventory.deskSearch = "pistoL";
         tiles = deskTiles();
         require(tiles["Locked pistol"] && !tiles["HK416"],"desk search");
         checkTrialCard(PISTOL);
         pressDesk(tiles["Locked pistol"]);
         require(window.sandbox.round == ROUND_PISTOL && window.sandboxPanel.goButton.enabled,"the pistol can be taken without parts");
         desk.back();
         require(!desk.fitting && !window.visible && inventory.visible && inventory.deskSearch == "pistoL","Back restores the weapon search");
         checkTrialCard(PISTOL);
         click(inventory.btnClose);
         require(!desk.on && since(start).indexOf("srp_desk_close") >= 0,"Close tells the running match");
         require(since(start).indexOf("srp_range_preview") < 0,"the desk reached the lobby bench");
         var returned:* = shopRowOf(PISTOL);
         require(returned.data == savedOffer && returned.lockedText.visible && returned.itemRenderer.labelCost.visible,"lost price or lock after returning to the lobby");
         // Each visit gives the windows back at the lobby's size, the second one too.
         var twice:String = borrowedSizes("after the desk again");
         require(once == sizes && twice == sizes,"the desk left the lobby's windows at another size: " + once + ", then " + twice + ", not " + sizes);
         list.dataProvider = oldItems;
         list.validateNow();
         checkDoors("the desk");
         // the workshop's own foot again: Confirm alone, where and as wide as it was
         openStock(-1);
         require(foot() == stockFoot && !window.deskTake.visible,"the workshop's foot after the desk: " + foot() + ", before " + stockFoot);
         window.closePopup();
         trace("SANDBOX desk preview, selection, attachments, take, search, back and close");
      }

      // The window's frame and its footer button, as shown.
      private function foot() : String
      {
         window.btnAccept.validateNow();
         return window.container.background.getBounds(window.container) + " " + window.btnAccept.getBounds(window.container);
      }

      // The owned AK-74's workshop, as LobbyMenu.openModifierWindow opens it, on a page (-1 its own).
      private function openStock(page:int) : void
      {
         window.visible = true;
         window.setData(inventory.getInventoryItem(AK74_ID),true,page);
      }

      // The range button's strip: inside the screen, clear of the window's column, above the second
      // sight's band (at the strips' scale) and the preview hint, clear of whatever of them shows.
      private function checkStripPlace(what:String) : void
      {
         var strip:* = window.rangeStrip;
         var r:* = strip.getBounds(window);
         var column:* = window.container.getBounds(window);
         var bottom:Number = Number(D("MainScene").stageHeight) - window.y;
         var band:Number = bottom - 96 - 56 * strip.scaleX;
         var onStage:* = strip.getBounds(this);
         trace("SANDBOX the range button on " + what + ": " + r + ", the column " + column + ", the band from " + band + ", the hint " + (window.previewHint.visible ? window.previewHint.getBounds(window) : "hidden") + ", on the stage " + onStage);
         require(onStage.left >= 0 && onStage.top >= 0 && onStage.right <= 1280 && onStage.bottom <= 720,what + ": the range button leaves the screen " + onStage);
         require(!r.intersects(column),what + ": the range button covers the window's column");
         require(r.bottom <= band + 0.5 && r.bottom <= bottom - 119 + 0.5,what + ": the range button reaches into the band below the model (" + r.bottom + ")");
         for each(var other:* in [window.placement,window.previewHint,window.sandboxPanel])
         {
            if(other.visible)
            {
               require(!r.intersects(other.getBounds(window)),what + ": the range button covers " + other.name);
            }
         }
      }

      // The calls since `start` that are no sound, look-ahead or reticle preview.
      private function asked(start:int) : String
      {
         return calls().slice(start).filter(function(c:String, n:int, a:Array):Boolean
         {
            return c.indexOf("sound_play ") != 0 && c.indexOf("srp_near_") != 0 && c.indexOf("srp_bench_reticles ") != 0;
         }).join("; ");
      }

      // The window's slots as the sandbox holds them: scope, muzzle device, grip, second sight, parts 7
      // to 10; each slot shows the same.
      private function expectHeld(what:String, dicts:Array) : void
      {
         var order:Array = [3,4,5,6,7,8,9,10];
         var held:Array = [];
         var shown:Array = [];
         var slotOf:Object = {3:window.camoSlot,4:window.muzzleSlot,5:window.gripSlot,6:window.secondSightSlot};
         for each(var index:int in order)
         {
            held.push(window.sandbox.dictIn(index));
            shown.push(dictOf(index >= 7 ? window.partSlots[index - 7] : slotOf[index]));
         }
         trace("SANDBOX " + what + ": [" + held.join(",") + "]");
         require(held.join(",") == dicts.join(","),what + ": the sandbox holds [" + held.join(",") + "], not [" + dicts.join(",") + "]");
         require(shown.join(",") == dicts.join(","),what + ": the slots show [" + shown.join(",") + "], not [" + dicts.join(",") + "]");
      }

      private function dictOf(slot:*) : int
      {
         if(slot == null || slot.data == null)
         {
            return 0;
         }
         if(slot.data.dictId != undefined)
         {
            return int(slot.data.dictId);
         }
         var owned:* = inventory.getInventoryItem(uint(slot.data.itemId));
         return owned != null ? int(owned.dictId) : -1;
      }

      // The bench was last told `args` (srp_range_preview's).
      private function expectPreview(what:String, args:String) : void
      {
         var last:String = null;
         for each(var c:String in calls())
         {
            if(c.indexOf("srp_range_preview ") == 0)
            {
               last = c;
            }
         }
         require(last == "srp_range_preview " + args,what + ": the bench was told [" + last + "], not [srp_range_preview " + args + "]");
      }

      private function previews() : int
      {
         return calls().filter(function(c:String, i:int, a:Array):Boolean
         {
            return c.indexOf("srp_range_preview ") == 0;
         }).length;
      }

      // The profile can still have a delayed read queued after its first presets answer.
      // Permit only that list read. Choices, edits, range launches and other polling must fail.
      private function checkSandboxCalls(what:String) : void
      {
         var made:Array = calls().slice(openedAt);
         var other:Array = made.filter(function(c:String, i:int, a:Array):Boolean
         {
            var name:String = c.split(" ")[0];
            return name != "srp_range_preview" && name != "sound_play" && name != "srp_near_items"
               && c != "request_players_range 2090000000 1";
         });
         trace("SANDBOX " + what + ": " + made.length + " calls, " + previews() + " to the bench in all");
         require(other.length == 0,what + ": calls left the movie [" + other.join("; ") + "]");
      }

      // No buy reached the shop, no move the profile's relocate function.
      private function checkDoors(what:String) : void
      {
         require(buys.length == 0,what + ": buys asked [" + buys.join(",") + "]");
         require(moves.length == 0,what + ": " + moves.length + " moves asked");
      }

      // The calls made since `start` but the interface's sounds (a box opening plays one).
      private function since(start:int) : String
      {
         return calls().slice(start).filter(function(c:String, n:int, a:Array):Boolean
         {
            return c.indexOf("sound_play ") != 0;
         }).join("; ");
      }

      private function calls() : Array
      {
         return D("HarnessExternal").calls;
      }

      private function sent() : Array
      {
         return calls().filter(function(c:String, n:int, a:Array):Boolean
         {
            return c.indexOf("sound_play ") != 0 && c.indexOf("srp_near_") != 0 && c.indexOf("srp_bench_reticles ") != 0;
         });
      }

      // A double click on an item of the list, as its tile list dispatches it (CoreList).
      private function doubleClick(item:*) : void
      {
         var ListEvent:Class = C("scaleform.clik.events.ListEvent");
         inventory.itemsTileList.dispatchEvent(new ListEvent(ListEvent.ITEM_DOUBLE_CLICK,false,true,-1,-1,-1,null,item));
      }

      // A drop of a list item on a slot: the drag lights the slots up (LobbyMenu.dragCallback), the
      // slot takes the drop.
      private function dropOn(slot:*, item:*) : void
      {
         var Drag:Class = C("scaleform.clik.events.DragEvent");
         window.onDrag(new Drag("dragStart",item,null,null,null));
         require(slot.highlighted,slot.name + " does not light up for " + item.name);
         var taken:Boolean = slot.handleDropEvent(new Drag(Drag.DROP,item,null,slot,null));
         window.onDrag(new Drag("dragEnd",item,null,slot,null));
         require(taken,slot.name + " does not take " + item.name);
      }

      private function click(button:*) : void
      {
         var ButtonEvent:Class = C("scaleform.clik.events.ButtonEvent");
         button.dispatchEvent(new ButtonEvent(ButtonEvent.CLICK));
      }

      // A left click on a slot: the slot chosen (its kind listed).
      private function choose(slot:*) : void
      {
         var e:* = new (C("scaleform.gfx.MouseEventEx"))("click");
         e.buttonIdx = 0;
         slot.dispatchEvent(e);
      }

      // The list's entry of an item: its shop tile (the dict id's), from the shop's data.
      private function shopEntry(dictId:int) : *
      {
         for each(var r:* in rows())
         {
            if(r.data.dictId == dictId && r.data.descriptor == 200)
            {
               return r.data;
            }
         }
         var found:* = null;
         shop.forEachItem(function(entry:*):Boolean
         {
            if(entry.dictId == dictId)
            {
               found = entry;
               return true;
            }
            return false;
         });
         if(found == null)
         {
            throw new Error("no shop entry of " + dictId);
         }
         return found;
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

      private function row(itemId:int) : *
      {
         for each(var r:* in rows())
         {
            if(r.data.itemId == itemId)
            {
               return r;
            }
         }
         throw new Error("no row for item " + itemId + ": " + names());
      }

      private function shopRowOf(dictId:int) : *
      {
         for each(var r:* in rows())
         {
            if(r.data.dictId == dictId && r.data.descriptor == 200)
            {
               return r;
            }
         }
         throw new Error("no shop row for item " + dictId + ": " + names());
      }

      // A right click on a row, as Scaleform sends it, then the list's menu for it.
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

      // The open right-click menu's entries (null: none), the menu closed.
      private function menu(what:String) : Array
      {
         var Menu:Object = D("survarium.controls.SrvContextMenu");
         var shown:* = Menu.visisble ? Menu.getInstance().contextList.list.dataProvider : null;
         if(shown == null)
         {
            trace("SANDBOX the menu of " + what + ": none");
            return null;
         }
         var options:Array = [];
         for(var i:int = 0; i < shown.length; i++)
         {
            options.push(shown[i].name);
         }
         trace("SANDBOX the menu of " + what + ": " + options.join(", "));
         Menu.hide();
         return options;
      }

      // Chooses "Go to shooting range" in the open menu (alone: the menu's only entry).
      private function chooseRange(what:String, alone:Boolean = false) : void
      {
         var Menu:Object = D("survarium.controls.SrvContextMenu");
         var go:String = String(english["st_srp_range_go"]);
         var shown:* = Menu.visisble ? Menu.getInstance().contextList.list.dataProvider : null;
         var options:Array = [];
         var picked:Object = null;
         for(var i:int = 0; shown != null && i < shown.length; i++)
         {
            options.push(shown[i].name);
            if(shown[i].name == go)
            {
               picked = shown[i];
            }
         }
         trace("SANDBOX the menu of " + what + ": " + options.join(", "));
         if(picked == null)
         {
            require(false,what + ": no " + go);
            return;
         }
         require(!alone || options.length == 1,what + ": [" + options.join(", ") + "], not " + go + " alone");
         Menu.hide();
         picked.click_function();
      }

      private function require(ok:Boolean, why:String) : void
      {
         if(!ok)
         {
            failures.push(why);
            trace("SANDBOX FAIL " + why);
         }
      }

      private function finish(result:String) : void
      {
         trace("SANDBOX RESULT " + result);
      }
   }
}

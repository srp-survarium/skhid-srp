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

   // A move shown at once (docs/notes/lobby-prediction.md), with the lobby movie's own Character
   // panel (SrvLocalPlayerProfile) and inventory list, fed as the exe feeds them: the inventory
   // (setup_inventory_data), the server's kit (fill_player_profile_items -> fillProfileItems), the
   // exe's relocate_item (the panel's _relocateFunction, here the harness's: it records what is
   // sent), and the marks' answers as `91` rows (PlayerRanking.fillPlayers ->
   // LocalPlayerProfile.answerTake). Checks:
   // - Relocation.placed: put on, take off, onto a taken slot (its item to the inventory), the two
   //   weapons changing places, the same move again changing nothing, no guess for another kit or
   //   the shop;
   // - a take-off and a put-on shown at once (the paper doll's items and the inventory's worn
   //   marks), the moves sent to the exe as given;
   // - the server's kit with the move, then the answer: shown the same throughout, no redraw at the
   //   answer;
   // - a refused move: the server's kit without it still shows the guess until the answer, then
   //   the server's kit;
   // - a burst of two guesses: the first's server kit and answer never show the first alone;
   // - a stack's move is sent and not guessed; `K1;0` drops every guess; rows of another range are
   //   not taken;
   // - buys and sales (Guesses, the exe's other calls and the root's unlock and silver recorded
   //   here): see buySell.
   // - a kit change draws what differs: see differences.
   // - the armour pieces of the list shown are told to the exe's lobby character: see nearItems.
   // Prints "PREDICTION ..." lines and ends with "PREDICTION RESULT pass" or "... fail: ...".
   public class PredictionHarness extends Sprite
   {
      private static const RIFLE:int = 9001;

      private static const PISTOL:int = 9002;

      private static const HELMET:int = 9003;

      private static const ROUNDS:int = 9004;

      private static const CARD:int = 9005;

      private static const RIFLE_ID:int = 11;

      private static const PISTOL_ID:int = 12;

      private static const HELMET_ID:int = 13;

      private static const OTHER_HELMET_ID:int = 14;

      private static const ROUNDS_ID:int = 15;

      private static const KIT:int = 3;

      private static const MARK:int = 2097500000;

      private var loader:Loader = new Loader();

      private var domain:ApplicationDomain;

      private var profile:*;

      private var inventory:*;

      private var shop:*;

      private var Slot:Object;

      private var Place:Object;

      private var Relocation:Object;

      private var Profile:Object;

      private var Lobby:Object;

      private var Guesses:Object;

      private var sent:Array = [];

      private var calls:Array = [];

      // Every srp_shown_kit call: the kit the exe's lobby character is told.
      private var views:Array = [];

      // Every srp_near_items call: the pieces whose looks the character makes ahead.
      private var nears:Array = [];

      private var unlocked:Array = [];

      private var money:Array = [];
      private var syncIcon:*;

      private var failures:Array = [];

      private var frames:int = 0;

      public function PredictionHarness()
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
               trace("PREDICTION error " + e.error + (e.error is Error ? " " + Error(e.error).getStackTrace() : ""));
            }
         });
         loader.load(new URLRequest("lobby_menu.swf"),new LoaderContext(false,new ApplicationDomain()));
      }

      private function C(name:String) : Class
      {
         return domain.getDefinition(name) as Class;
      }

      private function loaded(e:Event) : void
      {
         var at:String = "the classes";
         try
         {
            domain = loader.contentLoaderInfo.applicationDomain;
            var Category:Object = domain.getDefinition("survarium.constants.ItemCategory");
            Slot = domain.getDefinition("survarium.constants.ProfileSlot");
            Place = domain.getDefinition("survarium.constants.ItemPlace");
            Relocation = domain.getDefinition("survarium.data.Relocation");
            Profile = domain.getDefinition("survarium.player.LocalPlayerProfile");
            Lobby = domain.getDefinition("LobbyMenu");
            Guesses = domain.getDefinition("survarium.data.Guesses");
            var Scene:Object = domain.getDefinition("MainScene");
            Scene.stage = this;
            Scene.scaleFactor = 1;
            domain.getDefinition("survarium.data.LocalizationData").setData({st_srp_lobby_sync_pending:"Unconfirmed changes"});
            at = "the icons";
            var Container:Class = C("survarium.data.IconContainer");
            for each(var icons:String in ["weapons","equipment","consumables","factionItemIcons","bundles","decals","camo","camo_paint","camo_big","vouchers","modifiers"])
            {
               new Container(icons,8,8,new BitmapData(8,8,true,0xff808080),false,1,0,0,false);
            }
            at = "the items";
            var descriptor:* = new (C("survarium.data.ItemDescriptor"))("lobby-prediction-check");
            descriptor.setItemsDictionary([item(RIFLE,Category.ASSAULT_RIFLES,"Rifle",false),item(PISTOL,Category.PISTOLS,"Pistol",false),item(HELMET,Category.HELMETS,"Helmet",false),item(ROUNDS,Category.ASSAULT_RIFLE_AMMO,"Rounds",true),stashMap(Category.VOUCHERS)]);
            at = "the lobby";
            var lobby:MovieClip = new MovieClip();
            addChild(lobby);
            domain.getDefinition("survarium.controls.SrvContextMenu").registerStage(stage,lobby);
            profile = new (C("SrvLocalPlayerProfile"))();
            profile.setAmmoShare(domain.getDefinition("survarium.ammo.AmmoShareLite").getInstance());
            lobby.player_profile = profile;
            lobby.addChild(profile);
            var card:* = new (C("SrvSelectedItemControl"))();
            lobby.item_control = card;
            inventory = new (C("SrvInventoryReskin"))();
            inventory.name = "inventory_list";
            lobby.inventory_list = inventory;
            lobby.addChild(inventory);
            lobby.addChild(card);
            card.setInventory(inventory);
            inventory.registerItemDescriptor(descriptor);
            profile.registerInventory(inventory);
            var shop:* = new (C("survarium.controls.GangShop"))();
            shop.registerItemDescriptor(descriptor);
            shop.setupShopItems([RIFLE,PISTOL,HELMET,ROUNDS].map(function(dictId:int, i:int, a:Array):Object
            {
               return {dictId:dictId,faction_id:0,level:0,cost:100,condition_or_stack:10000};
            }));
            this.shop = shop;
            profile.paperDoll.ammoControl = new (C("survarium.ammo.AmmoShareControll"))();
            profile.paperDoll.ammoControl.registerInventory(inventory);
            inventory.item_control = card;
            // the exe's relocate_item, as the exe sets it; its other calls (a sale, a buy, a mark),
            // the root's unlock of a panel and its silver
            profile._relocateFunction = function(moves:Array):void
            {
               sent.push(moves);
            };
            Profile.exe = function(... call):*
            {
               // the kit told to the exe's lobby character (patch 300) is no request: kept apart
               (call[0] == "srp_shown_kit" ? views : call[0] == "srp_near_items" ? nears : calls).push(call);
               return true;
            };
            profile.unlockElement = function(element:uint):void
            {
               unlocked.push(element);
            };
            var status:* = new (C("SrvTopMenuContainer"))();
            var panel:* = status.panel_player;
            var leagues:Array = ["Newcomers","Survivors","Researchers","Veterans","Masters","Legendary"];
            var ring:* = panel.txLevel.ring.getBounds(panel);
            for each(var level:int in [100,101,102,103,104,105,100])
            {
               status.player_level = level;
               var insignia:* = panel.getChildByName("levelInsignia");
               var badgeClass:Class = C("League028" + leagues[level - 100]);
               require(insignia && insignia.visible && insignia.bitmapData is badgeClass &&
                  !panel.txLevel.visible && !panel.top_rank_icon.visible,
                  "level " + level + " shows only the " + leagues[level - 100] + " badge");
               require(insignia.bitmapData.getPixel32(75,80) != 0 && Math.abs(insignia.height - 28) < 0.1 &&
                  Math.abs(insignia.width - 28 * 150 / 159) < 0.1 &&
                  Math.abs(insignia.x + insignia.width / 2 - ring.x - ring.width / 2) < 0.1 &&
                  Math.abs(insignia.y + insignia.height / 2 - ring.y - ring.height / 2) < 0.1,
                  "level " + level + " has a 28 px badge centred on the level ring");
               var bounds:* = insignia.getBounds(panel);
               require(bounds.right <= panel.textFieldName.getBounds(panel).left &&
                  bounds.bottom <= panel.progress_indicator.getBounds(panel).top,
                  "level " + level + " badge " + bounds + " must clear the nickname " +
                  panel.textFieldName.getBounds(panel) + " and progress bar " + panel.progress_indicator.getBounds(panel));
            }
            status.player_level = 99;
            require(!panel.top_rank_icon.visible && !insignia.visible && panel.txLevel.visible &&
               panel.txLevel.textField.text == "99","the numbered ring returns below 100");
            var tip:Class = C("survarium.player.ReasonsTip");
            for(var i:int = 0; i < status.panel_player.numChildren; i++)
            {
               var child:* = status.panel_player.getChildAt(i);
               if(child is tip)
               {
                  syncIcon = child;
                  break;
               }
            }
            require(syncIcon != null && !syncIcon.visible,"the top bar starts with its sync clock hidden");
            profile.showSync = status.showPending;
            profile.showMoney = function(silver:uint):void
            {
               money.push(silver);
            };
            addEventListener(Event.ENTER_FRAME,this.tick);
         }
         catch(err:Error)
         {
            finish("fail: " + at + ": " + err + " " + err.getStackTrace());
         }
      }

      private static function item(dictId:int, category:int, name:String, stack:Boolean) : Object
      {
         return {dictId:dictId,category:category,name:name,level:1,icon_row:1,icon_column:1,is_stack:stack,modifiers:[],item_properties:[],decal_available:0,camo_available:0};
      }

      // the drop card (the results screen's stash map): a voucher stack
      private function stashMap(category:int) : Object
      {
         var entry:Object = item(CARD,category,"Stash map",true);
         entry.voucher_type = domain.getDefinition("survarium.constants.VoucherType").DROP_CARD;
         return entry;
      }

      private static function owned(id:int, dictId:int, count:int = 10000) : Object
      {
         return {id:id,dictId:dictId,faction_id:0,condition_or_stack:count,modifiers:[],rarity_level:0,repair_time:0,reroll_time:0,is_attached_to:0,upgrades:[]};
      }

      // fill_player_profile_items' kit: [item id, slot] pairs
      private static function kit(pairs:Array) : Object
      {
         var items:Array = [];
         for each(var pair:Array in pairs)
         {
            items.push({itemId:pair[0],slotId:pair[1],condition_or_stack:pair.length > 2 ? pair[2] : 1});
         }
         return {profileId:KIT,items:items};
      }

      private function move(id:int, dictId:int, from:int, to:int, kitId:int = KIT) : Object
      {
         return Relocation.move(kitId,id,dictId,from,to,1);
      }

      private static function sig(k:Object, R:Object) : String
      {
         return R.signature(k);
      }

      // What the paper doll shows: item id @ slot, sorted.
      private function worn() : String
      {
         var shown:Array = [];
         var data:* = profile.profileItems.dataProvider;
         for(var i:int = 0; data != null && i < data.length; i++)
         {
            shown.push(int(data[i].itemId) + "@" + int(data[i].slotId));
         }
         shown.sort();
         return shown.join(",");
      }

      // The kit the exe's lobby character was told last, as `worn` writes one.
      private function told() : String
      {
         if(views.length == 0)
         {
            return "none";
         }
         var call:Array = views[views.length - 1] as Array;
         var shown:Array = [];
         for(var i:int = 2; i + 1 < call.length; i += 2)
         {
            shown.push(int(call[i + 1]) + "@" + int(call[i]));
         }
         shown.sort();
         return (uint(call[1]) == KIT && call.length % 2 == 0 ? "" : "?") + shown.join(",");
      }

      private function pairs(list:Array) : String
      {
         var shown:Array = list.map(function(p:Array, i:int, a:Array):String
         {
            return p[0] + "@" + p[1];
         });
         shown.sort();
         return shown.join(",");
      }

      private function relocate(moves:Array) : void
      {
         var send:Function = profile._relocateFunction;
         send(moves);
      }

      private function answer(name:String, place:int = MARK) : Boolean
      {
         return Profile.answerTake([{nickname:name,place:place,rating:0,change:0}]);
      }

      private function equipped(id:int) : Boolean
      {
         return Boolean(inventory.getInventoryItem(id).equipped);
      }

      private function tick(e:Event) : void
      {
         if(++frames < 10)
         {
            return;
         }
         removeEventListener(Event.ENTER_FRAME,this.tick);
         try
         {
            pure();
            panel();
            buySell();
            guessedIdsNeverSent();
            workPerPress();
            differences();
            nearItems();
            finish(failures.length == 0 ? "pass" : "fail: " + failures.join("; "));
         }
         catch(err:Error)
         {
            finish("fail: " + err + " " + err.getStackTrace());
         }
      }

      private function pure() : void
      {
         var R:Object = Relocation;
         var W1:int = Slot.WEAPON_1, W2:int = Slot.WEAPON_2, HEAD:int = Slot.HEAD;
         var INV:int = Place.INVENTORY, SHOP:int = Place.SHOP;
         var base:Object = kit([[RIFLE_ID,W1],[HELMET_ID,HEAD]]);
         var before:String = sig(base,R);
         var on:Object = R.placed(base,move(PISTOL_ID,PISTOL,INV,W2));
         require(sig(on,R) == sig(kit([[RIFLE_ID,W1],[HELMET_ID,HEAD],[PISTOL_ID,W2]]),R),"placed: put on (" + sig(on,R) + ")");
         var off:Object = R.placed(base,move(HELMET_ID,HELMET,HEAD,INV));
         require(sig(off,R) == sig(kit([[RIFLE_ID,W1]]),R),"placed: take off (" + sig(off,R) + ")");
         var over:Object = R.placed(base,move(OTHER_HELMET_ID,HELMET,INV,HEAD));
         require(sig(over,R) == sig(kit([[RIFLE_ID,W1],[OTHER_HELMET_ID,HEAD]]),R),"placed: onto a taken slot (" + sig(over,R) + ")");
         require(sig(base,R) == before,"placed: the kit given is not changed");
         var both:Object = kit([[RIFLE_ID,W1],[PISTOL_ID,W2]]);
         var swap:Array = [move(RIFLE_ID,RIFLE,W1,W2),move(PISTOL_ID,PISTOL,W2,W1)];
         var swapped:Object = R.placed(R.placed(both,swap[0]),swap[1]);
         require(sig(swapped,R) == sig(kit([[RIFLE_ID,W2],[PISTOL_ID,W1]]),R),"placed: the weapons change places (" + sig(swapped,R) + ")");
         require(sig(R.placed(R.placed(swapped,swap[0]),swap[1]),R) == sig(swapped,R),"placed: the swap again changes nothing");
         require(sig(R.placed(on,move(PISTOL_ID,PISTOL,INV,W2)),R) == sig(on,R),"placed: put on again changes nothing");
         require(sig(R.placed(off,move(HELMET_ID,HELMET,HEAD,INV)),R) == sig(off,R),"placed: take off again changes nothing");
         require(R.placed(base,move(PISTOL_ID,PISTOL,INV,W2,KIT + 1)) == null,"placed: another kit is no guess");
         require(R.placed(base,move(PISTOL_ID,PISTOL,SHOP,W2)) == null,"placed: from the shop is no guess");
         require(R.placed(base,move(HELMET_ID,HELMET,HEAD,SHOP)) == null,"placed: to the shop is no guess");
         trace("PREDICTION placed and signature checked");
      }

      private function panel() : void
      {
         var W1:int = Slot.WEAPON_1, W2:int = Slot.WEAPON_2, HEAD:int = Slot.HEAD, AMMO:int = Slot.WEAPON_1_AMMO_1;
         var INV:int = Place.INVENTORY;
         // the shop and the sellers first, as the exe's sign-in pushes give them
         inventory.fillSellers([{faction_id:1,name:"Seller"}]);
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
         inventory.setupBundleData([]);
         profile.fillInventory([owned(RIFLE_ID,RIFLE),owned(PISTOL_ID,PISTOL),owned(HELMET_ID,HELMET),owned(OTHER_HELMET_ID,HELMET,9000),owned(ROUNDS_ID,ROUNDS,90)]);
         var server:Array = [[RIFLE_ID,W1],[HELMET_ID,HEAD]];
         profile.fillProfileItems(kit(server));
         require(worn() == pairs(server),"the server's kit shown (" + worn() + ")");
         require(told() == pairs(server),"the exe's character is told the server's kit (" + told() + ")");
         require(equipped(HELMET_ID) && !equipped(PISTOL_ID),"the inventory marks what is worn");

         // A take-off: sent as given, shown at once.
         var takeOff:Array = [move(HELMET_ID,HELMET,HEAD,INV)];
         relocate(takeOff);
         require(syncIcon.visible && !syncIcon.getBounds(syncIcon.parent).isEmpty() && syncIcon.tipData.name == "Unconfirmed changes","the take-off shows the sync clock");
         require(sent.length == 1 && sent[0] == takeOff,"the take-off is sent to the exe as given");
         require(worn() == pairs([[RIFLE_ID,W1]]),"the take-off shown at once (" + worn() + ")");
         require(told() == pairs([[RIFLE_ID,W1]]),"the exe's character is told the guess at once (" + told() + ")");
         require(!equipped(HELMET_ID),"the helmet is no longer marked worn");
         require(unlocked.join() == String(Lobby.PAPERDOLL_ELEMNENT_ID),"the guessed move's panel unlocked (" + unlocked.join() + ")");
         require(lastCall() == "request_players_range," + MARK + ",1","the mark after the move (" + lastCall() + ")");
         // The server's kit with it, while the guess waits: kept, nothing drawn; at the answer
         // the server's kit is the base, shown the same.
         server = [[RIFLE_ID,W1]];
         var drawn:* = profile.profileItems.dataProvider;
         profile.fillProfileItems(kit(server));
         require(profile.profileItems.dataProvider == drawn,"the server's kit is not drawn while its guess waits");
         require(worn() == pairs(server),"the server's kit after the take-off (" + worn() + ")");
         require(answer("K1;1"),"the answer's row is taken");
         require(!syncIcon.visible,"the last answer hides the sync clock");
         require(worn() == pairs(server),"after the answer (" + worn() + ")");

         // A put-on the server refuses: shown until the answer, then the server's kit.
         relocate([move(PISTOL_ID,PISTOL,INV,W2)]);
         require(worn() == pairs([[RIFLE_ID,W1],[PISTOL_ID,W2]]),"the put-on shown at once (" + worn() + ")");
         require(equipped(PISTOL_ID),"the pistol marked worn at once");
         profile.fillProfileItems(kit(server));
         require(worn() == pairs([[RIFLE_ID,W1],[PISTOL_ID,W2]]),"the refused move still shown before its answer (" + worn() + ")");
         answer("K1;1");
         require(worn() == pairs(server),"the refusal's answer: the server's kit (" + worn() + ")");
         require(!equipped(PISTOL_ID),"the pistol no longer marked worn");

         // A burst: the helmet on, the pistol on; the first's kit and answer come first.
         relocate([move(HELMET_ID,HELMET,INV,HEAD)]);
         relocate([move(PISTOL_ID,PISTOL,INV,W2)]);
         var all:String = pairs([[RIFLE_ID,W1],[HELMET_ID,HEAD],[PISTOL_ID,W2]]);
         require(worn() == all,"two guesses shown (" + worn() + ")");
         server = [[RIFLE_ID,W1],[HELMET_ID,HEAD]];
         profile.fillProfileItems(kit(server));
         require(worn() == all,"the first's server kit: the second still shown (" + worn() + ")");
         answer("K1;1");
         require(worn() == all,"the first's answer: the second still shown (" + worn() + ")");
         server = [[RIFLE_ID,W1],[HELMET_ID,HEAD],[PISTOL_ID,W2]];
         profile.fillProfileItems(kit(server));
         answer("K1;1");
         require(worn() == all,"the second's kit and answer: the same (" + worn() + ")");

         // A stack's move: sent, not guessed, its panel left to the exe.
         var count:int = sent.length;
         unlocked.length = 0;
         relocate([Relocation.move(KIT,ROUNDS_ID,ROUNDS,INV,AMMO,30)]);
         require(sent.length == count + 1,"a stack's move is sent");
         require(worn() == all,"a stack's move is not guessed (" + worn() + ")");
         require(unlocked.length == 0,"a stack's move leaves the exe's lock");

         // A reset drops every guess.
         relocate([move(OTHER_HELMET_ID,HELMET,INV,HEAD)]);
         require(worn() == pairs([[RIFLE_ID,W1],[OTHER_HELMET_ID,HEAD],[PISTOL_ID,W2]]),"a guess before the reset (" + worn() + ")");
         require(answer("K1;0"),"the reset's row is taken");
         require(worn() == all,"the reset: the server's kit (" + worn() + ")");
         // An answer with nothing waiting changes nothing; another range's rows are not taken.
         answer("K1;1");
         require(worn() == all,"an answer with nothing waiting (" + worn() + ")");
         require(!answer("P2;L;0;0;1;0;-1",2090000000),"the presets' rows are not taken");
         trace("PREDICTION the panel checked");
      }

      // A buy and a sale shown at once (Guesses): the silver, the inventory, a bought item used at
      // once (its move or sale held until the buy's answer names it), a refused buy, a stack, the
      // server's state coming while a guess waits never showing a buy twice.
      // (Every item has a condition of its own: Ruffle throws where two equal items reach ItemData's
      // missing `broken` in InventoryList.sortOn; the game does not.)
      private function buySell() : void
      {
         var W1:int = Slot.WEAPON_1, W2:int = Slot.WEAPON_2, HEAD:int = Slot.HEAD;
         var INV:int = Place.INVENTORY, SHOP:int = Place.SHOP;
         var MARK_CALL:String = "request_players_range," + MARK + ",1";
         answer("K1;0");
         var inv:Array = [owned(RIFLE_ID,RIFLE),owned(PISTOL_ID,PISTOL),owned(HELMET_ID,HELMET),owned(ROUNDS_ID,ROUNDS,90)];
         profile.fillInventory(inv);
         profile.fillProfileItems(kit([[RIFLE_ID,W1],[HELMET_ID,HEAD]]));
         profile.fillMoney(1000);
         require(lastMoney() == 1000,"the server's silver shown (" + lastMoney() + ")");

         // A pistol bought into the inventory: shown at once, the shop's panel unlocked, its mark.
         calls.length = 0;
         unlocked.length = 0;
         buy(PISTOL,1,100,false,0,INV);
         require(dictCount(PISTOL) == 2,"the bought pistol shown at once (" + dictCount(PISTOL) + ")");
         require(lastMoney() == 900,"its cost taken at once (" + lastMoney() + ")");
         require(unlocked.join() == String(Lobby.SHOP_ELEMNENT_ID),"the shop unlocked (" + unlocked.join() + ")");
         require(calls.join("|") == "buy_ok_clicked," + PISTOL + ",1,1,false|" + MARK_CALL,"the buy, then its mark (" + calls.join("|") + ")");
         // The server's inventory with it while the guess waits: the pistol shown once.
         inv = inv.concat([owned(21,PISTOL,9001)]);
         profile.fillInventory(inv);
         profile.fillMoney(900);
         require(dictCount(PISTOL) == 2,"the server's inventory before the answer: the pistol once (" + dictCount(PISTOL) + ")");
         answer("K1;1");
         require(dictCount(PISTOL) == 2 && inventory.getInventoryItem(21) != null,"the answer: the server's pistol (" + ids(PISTOL) + ")");
         require(lastMoney() == 900,"the answer: the server's silver (" + lastMoney() + ")");

         // A helmet bought and put on at once: the move held, sent with the server's id.
         buy(HELMET,1,100,false,0,INV);
         var helmet:uint = guessedOf(HELMET);
         require(helmet >= Guesses.FIRST_GUESSED_ID,"the bought helmet has a guessed id (" + ids(HELMET) + ")");
         var count:int = sent.length;
         calls.length = 0;
         relocate([move(helmet,HELMET,INV,HEAD)]);
         require(sent.length == count,"a move of an item bought by guess is held");
         require(calls.length == 0,"a held move sends no mark");
         require(worn() == pairs([[RIFLE_ID,W1],[helmet,HEAD]]),"the held move shown at once (" + worn() + ")");
         require(told() == pairs([[RIFLE_ID,W1],[0,HEAD]]),"the exe's character is told an item bought by guess as 0, never its guessed id (" + told() + ")");
         inv = inv.concat([owned(22,HELMET,9002)]);
         profile.fillInventory(inv);
         profile.fillMoney(800);
         answer("K1;1");
         require(sent.length == count + 1 && uint(sent[sent.length - 1][0].id) == 22,"the held move sent at the buy's answer, with the server's id");
         require(lastCall() == MARK_CALL,"its mark after it (" + lastCall() + ")");
         require(worn() == pairs([[RIFLE_ID,W1],[22,HEAD]]),"the helmet shown by the server's id (" + worn() + ")");
         require(told() == pairs([[RIFLE_ID,W1],[22,HEAD]]),"and told to the exe's character by it (" + told() + ")");
         profile.fillProfileItems(kit([[RIFLE_ID,W1],[22,HEAD]]));
         answer("K1;1");
         require(worn() == pairs([[RIFLE_ID,W1],[22,HEAD]]),"the move's answer: the same (" + worn() + ")");

         // A rifle bought and sold again at once; the server refuses the buy: the sale is never sent.
         calls.length = 0;
         buy(RIFLE,1,100,false,0,INV);
         var rifle:uint = guessedOf(RIFLE);
         Profile.sell(rifle,1,25,false,0);
         require(dictCount(RIFLE) == 1 && lastMoney() == 725,"bought and sold at once (" + ids(RIFLE) + ", " + lastMoney() + ")");
         require(calls.join("|") == "buy_ok_clicked," + RIFLE + ",1,1,false|" + MARK_CALL,"the sale of an item bought by guess is held (" + calls.join("|") + ")");
         answer("K1;1");
         require(calls.join("|").indexOf("sell_ok_clicked") == -1,"a refused buy drops the sale held on it (" + calls.join("|") + ")");
         require(dictCount(RIFLE) == 1 && lastMoney() == 800,"a refused buy undone (" + ids(RIFLE) + ", " + lastMoney() + ")");

         // Rounds bought onto the stack owned: its count, no new item.
         buy(ROUNDS,2,10,true,30,INV);
         require(units(ROUNDS_ID) == 150 && dictCount(ROUNDS) == 1,"the rounds added to the stack (" + units(ROUNDS_ID) + ")");
         require(lastMoney() == 780,"two clips paid (" + lastMoney() + ")");
         inv = without(inv,ROUNDS_ID).concat([owned(ROUNDS_ID,ROUNDS,150)]);
         profile.fillInventory(inv);
         profile.fillMoney(780);
         answer("K1;1");
         require(units(ROUNDS_ID) == 150 && lastMoney() == 780,"the stack's answer (" + units(ROUNDS_ID) + ")");

         // A pistol bought into the second weapon's slot: on the kit at once, both panels unlocked.
         unlocked.length = 0;
         buy(PISTOL,1,100,false,0,W2);
         var pistol:uint = guessedOf(PISTOL);
         require(worn() == pairs([[RIFLE_ID,W1],[22,HEAD],[pistol,W2]]),"bought into a slot: worn at once (" + worn() + ")");
         require(unlocked.join() == [Lobby.SHOP_ELEMNENT_ID,Lobby.PAPERDOLL_ELEMNENT_ID].join(),"the shop and the paper doll unlocked (" + unlocked.join() + ")");
         inv = inv.concat([owned(23,PISTOL,9003)]);
         profile.fillInventory(inv);
         profile.fillProfileItems(kit([[RIFLE_ID,W1],[22,HEAD],[23,W2]]));
         profile.fillMoney(680);
         answer("K1;1");
         require(worn() == pairs([[RIFLE_ID,W1],[22,HEAD],[23,W2]]),"the slot buy's answer (" + worn() + ")");

         // The worn helmet sold: off the kit and out of the inventory at once, its pay.
         calls.length = 0;
         unlocked.length = 0;
         Profile.sell(22,1,25,false,0);
         require(calls.join("|") == "sell_ok_clicked,22,1|" + MARK_CALL,"the sale, then its mark (" + calls.join("|") + ")");
         require(unlocked.join() == String(Lobby.INVENTORY_ELEMNENT_ID),"the inventory unlocked (" + unlocked.join() + ")");
         require(worn() == pairs([[RIFLE_ID,W1],[23,W2]]) && inventory.getInventoryItem(22) == null,"the sold helmet gone at once (" + worn() + ")");
         require(lastMoney() == 705,"its pay at once (" + lastMoney() + ")");
         // A burst: a clip of rounds sold before the helmet's answer; the helmet's state and answer
         // come first and never show the rounds unsold.
         Profile.sell(ROUNDS_ID,1,2,true,30);
         require(units(ROUNDS_ID) == 120 && lastMoney() == 707,"a clip sold at once (" + units(ROUNDS_ID) + ", " + lastMoney() + ")");
         inv = without(inv,22);
         profile.fillInventory(inv);
         profile.fillProfileItems(kit([[RIFLE_ID,W1],[23,W2]]));
         profile.fillMoney(705);
         require(units(ROUNDS_ID) == 120 && lastMoney() == 707,"the helmet's state before its answer: the clip still sold (" + units(ROUNDS_ID) + ", " + lastMoney() + ")");
         answer("K1;1");
         require(units(ROUNDS_ID) == 120 && lastMoney() == 707 && inventory.getInventoryItem(22) == null,"the helmet's answer: the clip still sold (" + units(ROUNDS_ID) + ", " + lastMoney() + ")");
         inv = without(inv,ROUNDS_ID).concat([owned(ROUNDS_ID,ROUNDS,120)]);
         profile.fillInventory(inv);
         profile.fillMoney(707);
         answer("K1;1");
         require(units(ROUNDS_ID) == 120 && lastMoney() == 707,"the clip's answer (" + units(ROUNDS_ID) + ")");

         // A reset drops a waiting buy.
         buy(HELMET,1,100,false,0,INV);
         require(dictCount(HELMET) == 2 && lastMoney() == 607,"a buy before the reset");
         answer("K1;0");
         require(dictCount(HELMET) == 1 && lastMoney() == 707,"the reset: the server's (" + ids(HELMET) + ", " + lastMoney() + ")");
         trace("PREDICTION buys and sales checked");
      }

      // No id the movie guessed reaches the exe (lobby-prediction.md, "Guessed ids never sent"):
      // - the results screen's slot clicked with no card (its buy dialog's yes, cardBought): the
      //   card bought by guess comes at once (LobbyMenu.inventoryDrawn -> updateVoucherCount) and
      //   the screen uses it; the use is held, then sent at the buy's answer with the server's
      //   id (rev84 sent the guessed one, which the server refused);
      // - that held use dropped (a reset before the buy's answer, or the buy refused, its box the
      //   buy's): never sent, and the slot opens again;
      // - another exe call naming an item bought by guess: held, sent with the server's id; one
      //   naming it after that answer: sent at once with the server's id;
      // - one naming an item whose buy the server refused: never sent.
      private function guessedIdsNeverSent() : void
      {
         var INV:int = Place.INVENTORY;
         var MARK_CALL:String = "request_players_range," + MARK + ",1";
         answer("K1;0");
         var inv:Array = [owned(RIFLE_ID,RIFLE),owned(PISTOL_ID,PISTOL),owned(HELMET_ID,HELMET)];
         profile.fillInventory(inv);
         profile.fillProfileItems(kit([[RIFLE_ID,Slot.WEAPON_1]]));
         profile.fillMoney(1000);

         var results:* = new (C("SrvVictoryScreenReskin"))();
         addChild(results);
         profile.inventoryDrawn = function():void
         {
            try
            {
               results.updateVoucherCount();
            }
            catch(err:Error)
            {
               var Info:Object = domain.getDefinition("survarium.controls.PlayerInfo");
               var used:uint = Info.getVoucherId(domain.getDefinition("survarium.constants.VoucherType").DROP_CARD);
               require(false,"the screen called the exe past itemCall, for card " + used + (Guesses.guessedId(used) ? " (a guessed id)" : "") + ": " + err.message.substr(0,60));
            }
         };
         showReport(results,201);
         results.cardBought({});
         require(results.cardPending != null && results.cardPending.step == "buying","the screen waits for the card bought");
         calls.length = 0;
         buy(CARD,1,50,true,1,INV);
         var guessed:uint = guessedOf(CARD);
         require(guessed >= Guesses.FIRST_GUESSED_ID,"the bought card has a guessed id (" + ids(CARD) + ")");
         require(results.cardPending != null && results.cardPending.step == "held","the card bought by guess is used at once, its use held");
         require(callsOf("use_drop_card") == "","the card's use is held until its buy's answer (" + calls.join("|") + ")");
         inv = inv.concat([owned(31,CARD,1)]);
         profile.fillInventory(inv);
         profile.fillMoney(950);
         answer("K1;1");
         require(callsOf("use_drop_card") == "use_drop_card,201,31","the card's use sent at the buy's answer with the server's id (" + calls.join("|") + ")");
         require(lastCall() == "use_drop_card,201,31","a held exe call sends no mark of its own (" + lastCall() + ")");
         require(results.cardPending != null && results.cardPending.step == "asked","the screen still waits for the card's answer");
         // The card's answer (98, fill_victory_screen_drop_item) and the server's inventory after it.
         try
         {
            results.setDropItem(new (C("survarium.data.ItemData"))());
         }
         catch(err:Error)
         {
            // the item's drawing outside the game; the slot's state is set before
         }
         inv = without(inv,31);
         profile.fillInventory(inv);

         // A card bought from the slot, its use held, and a reconnect (`K1;0`) before the buy's
         // answer: the use is never sent, and the slot opens again (the card unused).
         showReport(results,202);
         results.cardBought({});
         buy(CARD,1,50,true,1,INV);
         require(results.cardPending != null && results.cardPending.step == "held","the use of a card bought by guess is held (" + (results.cardPending ? results.cardPending.step : "none") + ")");
         answer("K1;0");
         require(slotOpen(results),"a held use dropped by a reset opens the slot again");
         require(callsOf("use_drop_card") == "use_drop_card,201,31","a held use dropped by a reset is never sent (" + callsOf("use_drop_card") + ")");

         // A card bought from the slot that the server refuses: its box (84) is the buy's, not the
         // card's; at the buy's answer (no card made) the use is dropped and the slot opens again.
         showReport(results,203);
         results.cardBought({});
         buy(CARD,1,50,true,1,INV);
         results.messageOver("ok");
         require(results.cardPending != null && results.cardPending.step == "held","the buy's refusal box while the use is held leaves it held");
         profile.fillMoney(950);
         answer("K1;1");
         require(slotOpen(results),"a refused buy from the slot opens it again (" + (results.cardPending ? results.cardPending.step : "none") + ", alpha " + results.treasureItem.alpha + ")");
         require(callsOf("use_drop_card") == "use_drop_card,201,31","the use held on a refused buy is never sent (" + callsOf("use_drop_card") + ")");
         removeChild(results);
         profile.inventoryDrawn = null;

         // An upgrade window opened on a helmet bought by guess: held, sent with the server's id;
         // opened again after the answer, by the guessed id the window kept: the server's.
         calls.length = 0;
         buy(HELMET,1,100,false,0,INV);
         var helmet:uint = guessedOf(HELMET);
         Profile.itemCall("start_item_upgrade",helmet);
         require(callsOf("start_item_upgrade") == "","a call naming an item bought by guess is held (" + calls.join("|") + ")");
         inv = inv.concat([owned(32,HELMET,9004)]);
         profile.fillInventory(inv);
         profile.fillMoney(850);
         answer("K1;1");
         require(callsOf("start_item_upgrade") == "start_item_upgrade,32","the held call sent with the server's id (" + calls.join("|") + ")");
         Profile.itemCall("exit_item_upgrade",helmet);
         require(lastCall() == "exit_item_upgrade,32","a guessed id named already: the server's at once (" + lastCall() + ")");
         Profile.itemCall("craft_item",HELMET_ID,32,0);
         require(lastCall() == "craft_item," + HELMET_ID + ",32,0","a call of the server's ids goes at once, as given (" + lastCall() + ")");

         // A buy the server refuses: the call held on its item is never sent, nor one made later.
         calls.length = 0;
         buy(RIFLE,1,100,false,0,INV);
         var rifle:uint = guessedOf(RIFLE);
         Profile.itemCall("srp_switch_form",rifle);
         answer("K1;1");
         Profile.itemCall("srp_switch_form",rifle);
         require(callsOf("srp_switch_form") == "","a call on an item whose buy was refused is never sent (" + calls.join("|") + ")");
         require(calls.join("|") == "buy_ok_clicked," + RIFLE + ",1,1,false|" + MARK_CALL,"only the buy and its mark went out (" + calls.join("|") + ")");
         require(!syncIcon.visible,"nothing left waiting");
         trace("PREDICTION guessed ids never sent checked");
      }

      // A match's results as the lobby gives them (LobbyMenu.fill_victory_screen).
      private static function showReport(results:*, matchId:uint) : void
      {
         try
         {
            results.setData({match_id:matchId,score_components:[],statistics_rating:{},statistics_exp:{},statistics_money:{},statistics_reputation:{faction_id:1},team1_score:0,team2_score:0,allow_drop_card:false,dropped_item:null,players:[]});
         }
         catch(err:Error)
         {
            // the rest of the screen outside the game; the slot is set before
         }
      }

      // The results screen's card slot open: lit, its search icon shown, no card on its way.
      private static function slotOpen(results:*) : Boolean
      {
         return results.cardPending == null && results.searchIcon.visible && results.treasureItem.alpha == 1;
      }

      // One item, one item's work (lobby-prediction.md): the exe hands the movie the whole
      // inventory after a modification's offer (83 46 07), its choice (83 46 08) and an upgrade
      // (83 46 09), and the server after most actions (89), with one item changed or none. The
      // movie draws an inventory equal to the one it drew last not at all, and in one that differs
      // brings up to date only the items whose entry changed. An item brought up to date is seen by
      // the texts InventoryList.updateItem writes on its entry's modifiers (textValue); the list
      // made again by its new data provider. Rev84 rebuilt every item and the list each time.
      private function workPerPress() : void
      {
         new (C("survarium.data.PropertiesDescriptor"))("properties").setPropertiesDictionary([{prop_id:1,prop_name:"Damage",modifier_type:1,direction:1}]);
         answer("K1;0");
         var inv:Array = [];
         for(var i:int = 0; i < 40; i++)
         {
            var entry:Object = owned(300 + i,[RIFLE,PISTOL,HELMET][i % 3],8000 - i);
            entry.modifiers = [{id:2002 + i % 3,state:0,props:[{prop_id:1,prop_value:0.03}]}];
            entry.rarity_level = 1;
            inv.push(entry);
         }
         profile.fillInventory(deep(inv));
         profile.fillProfileItems(kit([[300,Slot.WEAPON_1]]));
         var listed:* = inventory.itemsTileList.dataProvider;

         // Change pressed: shown at once; the offer's whole inventory (nothing changed) while the
         // guess waits, then the answer.
         Profile.rerollSent(10,305,0,null);
         var offer:Array = deep(inv);
         profile.fillInventory(offer);
         answer("K1;1");
         require(rebuilt(offer) == 0,"a Change's offer: no item rebuilt (" + rebuilt(offer) + " of " + offer.length + ")");
         require(inventory.itemsTileList.dataProvider == listed,"a Change's offer: the list not made again");

         // The choice: the whole inventory again, one item's modifier changed.
         var choice:Function = function():Array
         {
            var copy:Array = deep(inv);
            copy[5].modifiers[0] = {id:2099,state:0,props:[{prop_id:1,prop_value:0.05}]};
            return copy;
         };
         var chosen:Array = choice();
         profile.fillInventory(chosen);
         require(rebuilt(chosen) == 1 && rebuilt([chosen[5]]) == 1,"a choice: the changed item alone rebuilt (" + rebuilt(chosen) + " of " + chosen.length + ")");
         require(inventory.getInventoryItem(305).modifiers[0].id == 2099,"a choice: the item shows its new modifier");

         // The same whole inventory once more (the server's push after it): nothing.
         var again:Array = choice();
         profile.fillInventory(again);
         require(rebuilt(again) == 0,"the same inventory again: no item rebuilt (" + rebuilt(again) + ")");

         // One item drawn alone (update_inventory_item), then the whole inventory as before it:
         // drawn, that item brought back to the whole inventory's entry.
         var single:Object = deep(chosen[6]);
         single.modifiers = [{id:2098,state:0,props:[{prop_id:1,prop_value:0.04}]}];
         profile.fillInventoryItem(single);
         inventory.updateInventoryItem(single);
         var back:Array = choice();
         profile.fillInventory(back);
         require(inventory.getInventoryItem(306).modifiers[0].id == chosen[6].modifiers[0].id,"after one item drawn alone, the whole inventory draws it again");

         // A modification chosen, as the game does it: the window's guess and its mark
         // (RerollPreview.sent with no price), the exe's one item (update_inventory_item,
         // LobbyMenu.update_inventory_item), then the mark's answer. The item rebuilt once, alone; the
         // list (and with it the search words and the duplicates) not made again.
         profile.fillInventory(back);
         listed = inventory.itemsTileList.dataProvider;
         Profile.rerollSent(0,308,0,null);
         var one:Object = deep(inv[8]);
         one.modifiers = [{id:2097,state:0,props:[{prop_id:1,prop_value:0.05}]}];
         var alone:Object = sendOne(one);
         require(alone != null && rebuilt([one]) == 1,"one item sent: drawn alone");
         require(inventory.itemsTileList.dataProvider == listed,"one item sent: the list not made again");
         one.modifiers[0] = {id:2097,state:0,props:[{prop_id:1,prop_value:0.05}]};
         answer("K1;1");
         require(rebuilt([one]) == 0,"the choice's answer: the item not rebuilt again");
         require(inventory.itemsTileList.dataProvider == listed,"the choice's answer: the list not made again");
         require(inventory.getInventoryItem(308).modifiers[0].id == 2097,"one item sent: shown");

         // One item over a guess on it: an upgrade of item 309 guessed (a modifier more), then the
         // exe's one item for 309 (another modifier chosen before it): the guess stays on top.
         Profile.rerollSent(10,309,312,{id:2051,icon:1,state:0,props:[{prop_id:1,prop_value:0.04}]});
         var under:Object = deep(inv[9]);
         under.modifiers = [{id:2096,state:0,props:[{prop_id:1,prop_value:0.05}]}];
         sendOne(under);
         var shownMods:Array = inventory.getInventoryItem(309).modifiers;
         require(shownMods[0].id == 2096 && shownMods.length >= 2 && shownMods[1].id == 2051,"one item over a guess: the server's item with the guess on top");
         require(inventory.getInventoryItem(312) == null,"one item over a guess: the guessed donor still gone");
         answer("K1;1");

         // One item the list lacks: drawn with the whole inventory.
         var stranger:Object = owned(390,RIFLE,7001);
         stranger.modifiers = [{id:2002,state:0,props:[{prop_id:1,prop_value:0.03}]}];
         require(!profile.fillInventoryItem(stranger),"an item the list lacks: not left to the root");
         require(inventory.getInventoryItem(390) != null,"an item the list lacks: drawn with the whole inventory");

         // A donor upgrade guessed (shown at once), and the server's inventory that confirms it (its
         // modifier as the exe's float): the answer draws nothing again.
         var crafted:Array = deep(inv);
         profile.fillInventory(crafted);
         var modifier:Object = {id:2050,icon:1,state:0,props:[{prop_id:1,prop_value:0.04}]};
         Profile.rerollSent(10,310,311,modifier);
         require(inventory.getInventoryItem(311) == null && inventory.getInventoryItem(310).modifiers.length >= 2,"a donor upgrade shown at once");
         var listedCraft:* = inventory.itemsTileList.dataProvider;
         var confirmed:Array = deep(inv).filter(function(entry:Object, i:int, a:Array):Boolean
         {
            return int(entry.id) != 311;
         });
         for each(var entry2:Object in confirmed)
         {
            if(int(entry2.id) == 310)
            {
               entry2.modifiers.push({id:2050,state:0,props:[{prop_id:1,prop_value:0.03999999910593033}]});
               entry2.rarity_level = 2;
            }
         }
         profile.fillInventory(confirmed);
         answer("K1;1");
         require(rebuilt(confirmed) == 0,"the upgrade's answer, as guessed: nothing drawn again (" + rebuilt(confirmed) + ")");
         require(inventory.itemsTileList.dataProvider == listedCraft,"the upgrade's answer, as guessed: the list not made again");

         // Sell duplicates (InventoryList.onSellDuplicatesYes): five sales sent at once, each with
         // its mark, the list made again once; each sale's server state and answer draw it no more.
         var sold:Array = [320,321,322,323,324];
         var draws:int = 0;
         profile.inventoryDrawn = function():void
         {
            draws++;
         };
         calls.length = 0;
         var listedSale:* = inventory.itemsTileList.dataProvider;
         Profile.sellAll(sold.map(function(id:int, i:int, a:Array):Object
         {
            return Profile.sale(id,1,25,false,0);
         }));
         require(calls.length == 2 * sold.length && calls[0] == "sell_ok_clicked,320,1" && calls[1] == "request_players_range," + MARK + ",1","five sales: each sent with its mark (" + calls.join("|") + ")");
         require(draws == 1 && inventory.itemsTileList.dataProvider != listedSale,"five sales: drawn once (" + draws + ")");
         require(sold.every(function(id:int, i:int, a:Array):Boolean
         {
            return inventory.getInventoryItem(id) == null;
         }),"five sales: gone at once");
         listedSale = inventory.itemsTileList.dataProvider;
         var left:Array = confirmed;
         for each(var soldId:int in sold)
         {
            left = without(left,soldId);
            profile.fillInventory(deep(left));
            answer("K1;1");
         }
         require(inventory.itemsTileList.dataProvider == listedSale,"five sales' answers: the list not made again");
         profile.inventoryDrawn = null;
         trace("PREDICTION work per press checked");
      }

      // A kit change draws what differs (docs/notes/lobby-prediction.md). The paper
      // doll is given a slot's item as the same object while it shows the same, and draws a cell
      // again only for another object: a cell that kept its item's object was not drawn again. The
      // inventory's list is told to draw itself whole by its data provider's change: none for a
      // kit change, the tiles of the items put on or taken off drawn alone. The server's kit as
      // the guess showed it gives the paper doll nothing; one that differs (a refusal) is drawn.
      // The loadout marks (the roman numerals of the loadouts that use an item) are shown from the
      // kit as it is shown: they change at the click, stay at its answer and at the presets' list
      // that says the same, and go back at a refusal.
      // (differences, below)

      // The pieces the exe's lobby character was told last (srp_near_items), "slot:id" each, sorted.
      private function near() : String
      {
         if(nears.length == 0)
         {
            return "none";
         }
         var call:Array = nears[nears.length - 1] as Array;
         var told:Array = [];
         for(var i:int = 1; i + 1 < call.length; i += 2)
         {
            told.push(int(call[i]) + ":" + int(call[i + 1]));
         }
         told.sort();
         return told.join(",");
      }

      // The armour pieces and the first weapons of the list shown are told to the exe's lobby
      // character, which makes their looks and players before a click (docs/notes/lobby-dress.md,
      // "Looks made ahead", "Weapons and kits made ahead"): a slot and an item's id each; no
      // stack; the same pieces are not told twice.
      private function nearItems() : void
      {
         answer("K1;0");
         profile.fillInventory([owned(500,RIFLE),owned(501,HELMET),owned(502,HELMET),owned(503,ROUNDS,90)]);
         profile.fillProfileItems(kit([[500,Slot.WEAPON_1]]));
         inventory.filterItems(null);
         require(near() == Slot.HEAD + ":501," + Slot.HEAD + ":502," + Slot.WEAPON_1 + ":500","the list's armour pieces and first weapons are told to the exe's character, each with its slot (" + near() + ")");
         var told:int = nears.length;
         inventory.filterItems(null);
         require(nears.length == told,"the same pieces are not told again (" + (nears.length - told) + ")");
         trace("PREDICTION the pieces near checked");
      }

      private function differences() : void
      {
         var W1:int = Slot.WEAPON_1, HEAD:int = Slot.HEAD, INV:int = Place.INVENTORY;
         answer("K1;0");
         var inv:Array = [owned(400,RIFLE),owned(401,PISTOL),owned(402,HELMET),owned(403,HELMET)];
         profile.fillInventory(deep(inv));
         profile.fillProfileItems(kit([[400,W1],[402,HEAD]]));
         var doll:* = profile.profileItems;
         doll.validateNow();
         var rifle:Object = doll.getSlotAt(W1).data;
         require(rifle != null && int(rifle.itemId) == 400 && int(doll.getSlotAt(HEAD).data.itemId) == 402,"the kit drawn: a rifle and a helmet");
         var wholeList:int = 0;
         var list:* = inventory.itemsTileList.dataProvider;
         var counted:Function = function(e:Event):void
         {
            wholeList++;
         };
         list.addEventListener(Event.CHANGE,counted);
         // The presets' list: loadout I (the active one) uses what the kit holds (the account's
         // first kit, bit 5), loadout II the other helmet.
         presets("U;400:33,402:33,403:2");
         require(marks() == "400 I,402 I,403 II","the loadout marks as the server's list says them (" + marks() + ")");

         // The other helmet put on: its cell alone, the two helmets' tiles alone; the loadout
         // marks with it, at the click.
         // In the click's own call, as the exe's character is told (no frame of the movie between):
         // the cell, the worn marks and the loadout marks.
         relocate([move(403,HELMET,INV,HEAD)]);
         require(int(doll.getSlotAt(HEAD).data.itemId) == 403,"a move: the cell drawn in the click's call, with the character");
         require(marks() == "400 I,402 ,403 I II","a move: the loadout marks follow at once (" + marks() + ")");
         require(doll.getSlotAt(W1).data === rifle,"a move: the cell of an item that stays is not drawn again");
         require(int(doll.getSlotAt(HEAD).data.itemId) == 403,"a move: the cell of the item put on is drawn");
         require(equipped(403) && !equipped(402) && equipped(400),"a move: the worn marks follow (" + equipped(403) + equipped(402) + equipped(400) + ")");
         require(wholeList == 0 && inventory.itemsTileList.dataProvider == list,"a move: the list is not drawn whole (" + wholeList + ")");

         // The server's pushes with the move (its items in another order, its own count for an
         // item that is no stack), then the answer: nothing given to the paper doll again.
         var given:Object = doll.dataProvider;
         var helmet:Object = doll.getSlotAt(HEAD).data;
         profile.fillInventory(deep(inv));
         profile.fillProfileItems(kit([[403,HEAD,100],[400,W1,100]]));
         answer("K1;1");
         doll.validateNow();
         require(doll.dataProvider === given,"the server's kit as guessed: the paper doll is not given its items again");
         require(doll.getSlotAt(HEAD).data === helmet && doll.getSlotAt(W1).data === rifle,"the server's kit as guessed: no cell drawn again");
         require(wholeList == 0,"the server's kit as guessed: the list is not drawn whole (" + wholeList + ")");
         require(marks() == "400 I,402 ,403 I II","the server's kit as guessed: the loadout marks stay (" + marks() + ")");
         // the presets' list after it says the same: nothing drawn for it
         presets("U;400:33,403:35");
         require(marks() == "400 I,402 ,403 I II" && wholeList == 0,"the presets' list as guessed: the loadout marks stay (" + marks() + ")");

         // A refusal: the guess shown, then the server's kit without it at the answer; the rifle's
         // cell never drawn again.
         relocate([move(402,HELMET,INV,HEAD)]);
         doll.validateNow();
         require(int(doll.getSlotAt(HEAD).data.itemId) == 402,"a move to be refused: shown at once");
         require(marks() == "400 I,402 I,403 II","a move to be refused: its loadout marks shown at once (" + marks() + ")");
         profile.fillInventory(deep(inv));
         profile.fillProfileItems(kit([[403,HEAD,100],[400,W1,100]]));
         require(int(doll.getSlotAt(HEAD).data.itemId) == 402,"a refused move: the guess stays until its answer");
         answer("K1;1");
         doll.validateNow();
         require(int(doll.getSlotAt(HEAD).data.itemId) == 403 && equipped(403) && !equipped(402),"a refused move: the server's kit drawn at the answer");
         require(doll.getSlotAt(W1).data === rifle,"a refused move: the cell of an item that stays is not drawn again");
         require(wholeList == 0,"a refused move: the list is not drawn whole (" + wholeList + ")");
         require(marks() == "400 I,402 ,403 I II","a refused move: the loadout marks put back (" + marks() + ")");
         // An item another kit of the account holds too (the second, bit 6) keeps the active
         // loadout's mark when the kit shown lets it go.
         presets("U;400:97,403:35");
         relocate([move(400,RIFLE,W1,INV)]);
         require(marks() == "400 I,402 ,403 I II","an item another kit holds keeps its loadout mark (" + marks() + ")");
         profile.fillInventory(deep(inv));
         profile.fillProfileItems(kit([[403,HEAD,100]]));
         answer("K1;1");
         relocate([move(400,RIFLE,INV,W1)]);
         profile.fillInventory(deep(inv));
         profile.fillProfileItems(kit([[403,HEAD,100],[400,W1,100]]));
         answer("K1;1");

         // An item's entry changed (a modifier): its copy in the kit made again, its cell drawn.
         var changed:Array = deep(inv);
         changed[0].modifiers = [{id:2099,state:0,props:[{prop_id:1,prop_value:0.05}]}];
         changed[0].rarity_level = 1;
         profile.fillInventory(changed);
         profile.fillProfileItems(kit([[403,HEAD,100],[400,W1,100]]));
         doll.validateNow();
         require(doll.getSlotAt(W1).data !== rifle && int(doll.getSlotAt(W1).data.rank) == 1,"an item's entry changed: its cell drawn again");
         require(doll.getSlotAt(HEAD).data === doll.dataProvider[indexOfSlot(doll.dataProvider,HEAD)],"each cell holds the item it was given");
         list.removeEventListener(Event.CHANGE,counted);
         trace("PREDICTION a kit change draws what differs checked");
      }

      // The presets' list as srp sends it: loadout 1 active, the account's one kit, then `uses`.
      private function presets(uses:String) : void
      {
         var rows:Array = [];
         for each(var name:String in ["P2;L;0;0;1;0;-1","K;" + KIT + ":0:0",uses])
         {
            rows.push({nickname:name,place:2090000000 + rows.length,rating:0,change:0});
         }
         Profile.presetsTake(rows);
      }

      // The loadout marks of the four items, as their tiles draw them.
      private function marks() : String
      {
         var shown:Array = [];
         for each(var id:int in [400,402,403])
         {
            shown.push(id + " " + Profile.loadoutMark(id));
         }
         return shown.join(",");
      }

      private static function indexOfSlot(items:*, slot:int) : int
      {
         for(var i:int = 0; i < items.length; i++)
         {
            if(int(items[i].slotId) == slot)
            {
               return i;
            }
         }
         return -1;
      }

      // The exe's one item as LobbyMenu.update_inventory_item takes it: the entry drawn alone, or null
      // when the character panel drew the whole inventory (rev84's and #3235's panel answered a
      // Boolean: the item itself drawn).
      private function sendOne(entry:Object) : Object
      {
         var drawn:* = profile.fillInventoryItem(entry);
         var alone:Object = drawn === true ? entry : (drawn is Boolean ? null : drawn);
         if(alone != null)
         {
            inventory.updateInventoryItem(alone);
         }
         return alone;
      }

      // The entries of `list` an item was brought up to date from.
      private static function rebuilt(list:Array) : int
      {
         return list.filter(function(entry:Object, i:int, a:Array):Boolean
         {
            return entry.modifiers is Array && entry.modifiers.length > 0 && Object(entry.modifiers[0]).hasOwnProperty("textValue");
         }).length;
      }

      private static function deep(value:*) : *
      {
         if(value is Array)
         {
            return (value as Array).map(function(v:*, i:int, a:Array):*
            {
               return deep(v);
            });
         }
         if(value != null && typeof value == "object")
         {
            var copy:Object = {};
            for(var key:String in value)
            {
               copy[key] = deep(value[key]);
            }
            return copy;
         }
         return value;
      }

      // The calls to the exe's `name`, in order.
      private function callsOf(name:String) : String
      {
         return calls.filter(function(call:Array, i:int, a:Array):Boolean
         {
            return call[0] == name;
         }).map(function(call:Array, i:int, a:Array):String
         {
            return call.join();
         }).join("|");
      }

      // MessageAsk's OK as it sends a buy: the exe's buy_ok_clicked for the inventory (into a slot
      // the exe's relocate_item from the shop), then LocalPlayerProfile.bought.
      private function buy(dictId:int, steps:int, price:int, stack:Boolean, clip:int, slot:int) : void
      {
         if(slot == Place.INVENTORY)
         {
            Profile.exe("buy_ok_clicked",dictId,steps,1,false);
         }
         else
         {
            relocate([Relocation.move(KIT,0,dictId,Place.SHOP,slot,steps)]);
         }
         var data:Object = {uid:dictId,count:steps,price:price,seller:1,is_stack:stack,targetSlot:slot,sourceSlot:Place.SHOP};
         if(clip > 0)
         {
            data.clip_size = clip;
         }
         Profile.bought(data);
      }

      private function lastCall() : String
      {
         return calls.length == 0 ? "" : (calls[calls.length - 1] as Array).join();
      }

      private function lastMoney() : int
      {
         return money.length == 0 ? -1 : int(money[money.length - 1]);
      }

      // The inventory shown: the list's items (setupInventoryData puts its ItemData in place of
      // the entries it is given).
      private function entries() : Array
      {
         var all:Array = [];
         inventory.forEachItem(function(entry:Object):Boolean
         {
            all.push(entry);
            return false;
         });
         return all;
      }

      private function dictCount(dictId:int) : int
      {
         return entries().filter(function(entry:Object, i:int, a:Array):Boolean
         {
            return int(entry.dictId) == dictId;
         }).length;
      }

      private function ids(dictId:int) : String
      {
         return entries().filter(function(entry:Object, i:int, a:Array):Boolean
         {
            return int(entry.dictId) == dictId;
         }).map(function(entry:Object, i:int, a:Array):String
         {
            return String(uint(entry.itemId));
         }).join(",");
      }

      private function units(id:int) : int
      {
         for each(var entry:Object in entries())
         {
            if(int(entry.itemId) == id)
            {
               return int(entry.value);
            }
         }
         return -1;
      }

      private function guessedOf(dictId:int) : uint
      {
         var found:uint = 0;
         for each(var entry:Object in entries())
         {
            if(int(entry.dictId) == dictId && uint(entry.itemId) >= Guesses.FIRST_GUESSED_ID)
            {
               found = uint(entry.itemId);
            }
         }
         return found;
      }

      private static function without(list:Array, id:int) : Array
      {
         return list.filter(function(entry:Object, i:int, a:Array):Boolean
         {
            return int(entry.id) != id;
         });
      }

      private function require(ok:Boolean, why:String) : void
      {
         if(!ok)
         {
            failures.push(why);
            trace("PREDICTION FAIL " + why);
         }
      }

      private function finish(result:String) : void
      {
         trace("PREDICTION RESULT " + result);
      }
   }
}

package
{
   import flash.display.BitmapData;
   import flash.display.DisplayObject;
   import flash.display.Loader;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.events.UncaughtErrorEvent;
   import flash.geom.Point;
   import flash.geom.Rectangle;
   import flash.net.URLRequest;
   import flash.system.ApplicationDomain;
   import flash.system.LoaderContext;

   // Equipment's and loadouts' names (docs/notes/item-names.md), with the lobby movie's own inventory
   // list, Character panel, rename window and information window, fed as the exe feeds them, srp's
   // rows given as PlayerRanking.fillPlayers gives them:
   // - the profiles' rename icon at the right end of an owned weapon's or armour's name bar, none on
   //   a stack;
   // - a click on it opens the profiles' rename window (no drag, no item click); Accept shows the
   //   name at once on the tile, the card (the own name alone) and the kit slot, and sends
   //   srp_rename_item(id, name);
   // - srp's answer keeps it; a refusal's answer takes it back, and the lobby's message box says
   //   why (every dictionary has the text); a sign-in's names (a relog) show it again; an empty
   //   name is the stock name again;
   // - the search: by the stock name or the own one, every word in either, any order, part of a
   //   word, any script; one name on several weapons lists them together;
   // - another player's information window: the names of the weapons in its kits, by kit and slot;
   // - armour renamed from its icon as a weapon is (the tile, the card, the kit slot);
   // - the loadout list: a rename icon on each row; its click opens the rename window (no choice),
   //   Accept shows the name at once in the row and the title and sends srp_rename_loadout; srp's
   //   answer keeps it; the sale's question names it; an empty name is "Loadout N" again.
   // Prints "ITEMNAMES ..." lines and ends with "ITEMNAMES RESULT pass" or "... fail: ...";
   // "ITEMNAMES shot <name>" when a picture is to be taken (check.sh takes it).
   public class ItemNamesHarness extends Sprite
   {
      private var loader:Loader = new Loader();

      private var domain:ApplicationDomain;

      private var lobby:MovieClip;

      private var inventory:*;

      private var profile:*;

      private var box:*;

      private var card:*;

      private var viewedWindow:*;

      private var Names:Object;

      private var Profile:Object;

      // the exe's calls, as LocalPlayerProfile.exe makes them
      private var calls:Array = [];

      // Message's stage: the windows shown
      private var windows:Sprite;

      private var failures:Array = [];

      private var frames:int = 0;

      private var step:int = 0;

      private var wait:int = 0;

      private static const PKP:int = 9201;

      private static const AK:int = 9202;

      private static const MOSIN:int = 9203;

      private static const VEST:int = 9204;

      private static const PKP_ID:int = 11;

      private static const AK_ID:int = 12;

      private static const MOSIN_ID:int = 13;

      private static const VEST_ID:int = 14;

      private static const AMMO:int = 9205;

      private static const AMMO_ID:int = 15;

      private static const LOADOUTS:int = 2094000002;

      private static const PRESETS_FIRST:int = 2090000000;

      private static const OWN:int = 2094000000;

      private static const VIEWED:int = 2094000001;

      public function ItemNamesHarness()
      {
         loader.contentLoaderInfo.addEventListener(Event.INIT,this.loaded);
         loader.contentLoaderInfo.addEventListener("ioError",function(e:Event):void
         {
            finish("fail: " + e);
         });
         loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void
         {
            e.preventDefault();
            if(frames > 0)
            {
               trace("ITEMNAMES error " + e.error + (e.error is Error ? " " + Error(e.error).getStackTrace() : ""));
            }
         });
         loader.load(new URLRequest("lobby_menu.swf"),new LoaderContext(false,new ApplicationDomain()));
      }

      private function C(name:String) : Class
      {
         return domain.getDefinition(name) as Class;
      }

      private static function item(dictId:int, category:int, name:String, stack:Boolean = false) : Object
      {
         return {dictId:dictId,category:category,name:name,level:10,sellers:[{faction_id:1}],icon_row:1,icon_column:1,is_stack:stack,modifiers:[],item_properties:[],decal_available:0,camo_available:0};
      }

      private static function owned(id:int, dictId:int) : Object
      {
         return {id:id,dictId:dictId,faction_id:1,condition_or_stack:10000,modifiers:[],rarity_level:0,repair_time:0,reroll_time:0,is_attached_to:0,upgrades:[]};
      }

      private function loaded(e:Event) : void
      {
         var at:String = "the classes";
         try
         {
            domain = loader.contentLoaderInfo.applicationDomain;
            var Category:Object = domain.getDefinition("survarium.constants.ItemCategory");
            Names = domain.getDefinition("survarium.item.ItemNames");
            Profile = domain.getDefinition("survarium.player.LocalPlayerProfile");
            var Scene:Object = domain.getDefinition("MainScene");
            Scene.stage = this;
            Scene.scaleFactor = 1;
            domain.getDefinition("survarium.data.LocalizationData").setData({change:"Rename",ok:"OK",cancel:"Cancel",player_info_label:"Player info",close:"Close"});
            at = "the icons";
            var Container:Class = C("survarium.data.IconContainer");
            for each(var icons:String in ["weapons","equipment","consumables","factionItemIcons","bundles","decals","camo","camo_big","vouchers","modifiers"])
            {
               new Container(icons,8,8,new BitmapData(8,8,true,0xff808080),false,1,0,0,false);
            }
            at = "the items";
            var descriptor:* = new (C("survarium.data.ItemDescriptor"))("item-names-check");
            descriptor.setItemsDictionary([item(PKP,Category.MACHINE_GUNS,"PKP Pecheneg"),item(AK,Category.ASSAULT_RIFLES,"AK-74M"),item(MOSIN,Category.SNIPER_RIFLES,"Винтовка Мосина"),item(VEST,Category.BODY_ARMOR,"Vest"),item(AMMO,Category.ASSAULT_RIFLE_AMMO,"5.45x39",true)]);
            at = "the lobby";
            lobby = new MovieClip();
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
            shop.setupShopItems([]);
            profile.paperDoll.ammoControl = new (C("survarium.ammo.AmmoShareControll"))();
            profile.paperDoll.ammoControl.registerShop(shop);
            profile.paperDoll.ammoControl.registerInventory(inventory);
            inventory.item_control = card;
            Profile.exe = function(... call):*
            {
               calls.push(call);
               return true;
            };
            windows = new Sprite();
            addChild(windows);
            var Message:* = C("survarium.controls.Message");
            Message.initStage(windows);
            Message.registerMessage("rename",C("SrvMessageEnterName"));
            Message.registerMessage("player_info",C("SrvMessagePlayerProfile"));
            Message.registerMessage("debug",C("survarium.messages.MessageBox"));
            addEventListener(Event.ENTER_FRAME,this.tick);
         }
         catch(err:Error)
         {
            finish("fail: " + at + ": " + err + " " + err.getStackTrace());
         }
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
            switch(step++)
            {
               case 0:
                  inventory.fillSellers([{faction_id:1,name:"Seller"}]);
                  inventory.sellersTabPage.selectedIndex = 0;
                  inventory.toggleShopMode(false);
                  inventory.filterItems(null);
                  inventory.optionControl.checkbox_all_traders.selected = true;
                  inventory.setupShopItems([]);
                  inventory.setupBundleData([]);
                  profile.fillInventory([owned(PKP_ID,PKP),owned(AK_ID,AK),owned(MOSIN_ID,MOSIN),owned(VEST_ID,VEST),owned(AMMO_ID,AMMO)]);
                  profile.fillProfileItems({profileId:1,items:[{itemId:PKP_ID,slotId:7,condition_or_stack:1},{itemId:VEST_ID,slotId:2,condition_or_stack:1}]});
                  // the sign-in's names: none yet
                  require(own(0,[]),"the sign-in's page is taken");
                  break;
               case 1:
                  icons();
                  trace("ITEMNAMES shot tiles");
                  wait = 150;
                  break;
               case 2:
                  // a click on the PKP's icon: the rename window, no item click, no drag
                  var clicks:Array = [];
                  var tile:* = tileOf(PKP_ID);
                  tile.addEventListener("buttonClick",function(e:Event):void
                  {
                     clicks.push(e);
                  });
                  inventory.itemsTileList.addEventListener("itemRename",function(e:Event):void
                  {
                     trace("ITEMNAMES the tile asks for its rename");
                  });
                  clickIcon(tile);
                  require(clicks.length == 0,"a click on the icon is no click on the item (" + clicks.length + ")");
                  wait = 15;
                  break;
               case 3:
                  // the window, set up (its configUI on the stage)
                  box = shown();
                  require(box != null,"the icon's click opens the rename window");
                  if(box == null)
                  {
                     break;
                  }
                  require(box.textInput.text == "","the window starts empty for a weapon with its stock name (\"" + box.textInput.text + "\")");
                  require(box.textInput.defaultText == "PKP Pecheneg","the window's hint is the stock name (\"" + box.textInput.defaultText + "\")");
                  require(!box.btnAccept.enabled,"Accept greyed until a name is typed");
                  type("  feather ");
                  trace("ITEMNAMES shot window");
                  wait = 150;
                  break;
               case 4:
                  require(box.btnAccept.enabled,"Accept lit for a name of the profiles' length");
                  calls.length = 0;
                  box.btnAccept.dispatchEvent(new (C("scaleform.clik.events.ButtonEvent"))("buttonClick"));
                  require(callsOf("srp_rename_item") == "[" + PKP_ID + ",feather]","Accept sends srp_rename_item(id, the trimmed name): " + callsOf("srp_rename_item"));
                  // shown at once, before srp answers: the tile, the card, the kit slot
                  names("at the click",{"11":"feather","12":"AK-74M","13":"Винтовка Мосина","14":"Vest"});
                  require(cardTitle(PKP_ID) == "feather","the card: the own name alone (\"" + cardTitle(PKP_ID) + "\")");
                  // srp's answer keeps it
                  require(own(1,[[PKP_ID,"feather"]]),"the answer's page is taken");
                  names("after the answer",{"11":"feather"});
                  // a tag: the same name on the Mosin, a Cyrillic one on the AK
                  Names.rename(MOSIN_ID,"feather");
                  Names.rename(AK_ID,"Перо");
                  own(1,[[PKP_ID,"feather"],[MOSIN_ID,"feather"]]);
                  names("one answer of two",{"11":"feather","12":"Перо","13":"feather"});
                  own(1,[[PKP_ID,"feather"],[MOSIN_ID,"feather"],[AK_ID,"Перо"]]);
                  names("both answered",{"11":"feather","12":"Перо","13":"feather"});
                  // a refusal: srp's answer without it takes it back
                  Names.rename(VEST_ID,"armour");
                  own(1,[[PKP_ID,"feather"],[MOSIN_ID,"feather"],[AK_ID,"Перо"]]);
                  names("a refusal's answer",{"14":"Vest"});
                  search();
                  trace("ITEMNAMES shot tag");
                  wait = 150;
                  break;
               case 5:
                  // a relog: the movie's names forgotten, the sign-in's page shows them again
                  // the kit slot drew its new copy (refillItem) by the next frames
                  require(slotName(7) == "feather","the kit slot shows the name (\"" + slotName(7) + "\")");
                  type2("");
                  Names.reset();
                  profile.fillInventory([owned(PKP_ID,PKP),owned(AK_ID,AK),owned(MOSIN_ID,MOSIN),owned(VEST_ID,VEST),owned(AMMO_ID,AMMO)]);
                  own(0,[[PKP_ID,"feather"],[MOSIN_ID,"feather"],[AK_ID,"Перо"]]);
                  names("after a relog",{"11":"feather","12":"Перо","13":"feather"});
                  // an empty name: the stock name again (the window's Accept lit for it once named)
                  clickIcon(tileOf(AK_ID));
                  wait = 15;
                  break;
               case 6:
                  box = shown();
                  require(box != null && box.textInput.text == "Перо","the window starts with the own name");
                  type("");
                  require(box.btnAccept.enabled,"Accept lit for an empty name of a renamed weapon");
                  box.btnAccept.dispatchEvent(new (C("scaleform.clik.events.ButtonEvent"))("buttonClick"));
                  names("emptied",{"12":"AK-74M"});
                  own(1,[[PKP_ID,"feather"],[MOSIN_ID,"feather"]]);
                  names("emptied, answered",{"12":"AK-74M"});
                  // a page of names in two (a list longer than a 91)
                  require(Names.take([{nickname:"N1;2;0;2",place:OWN},{nickname:"feather",place:PKP_ID}]),"a first page is taken");
                  names("one page of two",{"13":"feather"});
                  Names.take([{nickname:"N1;2;1;2",place:OWN},{nickname:"quill",place:MOSIN_ID}]);
                  names("both pages",{"11":"feather","13":"quill"});
                  viewed();
                  wait = 40;
                  break;
               case 7:
                  var window:* = shown();
                  var doll:Array = window == null ? [] : dollNames(window.playerProfile);
                  trace("ITEMNAMES another player's kit: " + doll.join(", "));
                  require(doll.indexOf("feather") != -1 && doll.indexOf("Vest") != -1,"another player's window shows the weapon's name and the armour's stock one (" + doll.join(", ") + ")");
                  require(doll.indexOf("PKP Pecheneg") == -1,"no stock name for the renamed weapon there");
                  // the picture: the window alone
                  lobby.visible = false;
                  if(window != null)
                  {
                     trace("ITEMNAMES the window at " + window.getBounds(this));
                  }
                  trace("ITEMNAMES shot viewed");
                  viewedWindow = window;
                  wait = 150;
                  break;
               case 8:
                  // the card of a renamed weapon: its own name alone
                  if(viewedWindow != null)
                  {
                     viewedWindow.visible = false;
                  }
                  lobby.visible = true;
                  card = new (C("InventoryItemHint"))();
                  card.data = inventory.getInventoryItem(PKP_ID);
                  card.x = 860;
                  card.y = 40;
                  addChild(card);
                  require(card.itemName.textField.text == "feather","the card shows the own name alone (\"" + card.itemName.textField.text + "\")");
                  trace("ITEMNAMES shot card");
                  wait = 150;
                  break;
               case 9:
                  // a rename srp refuses: shown at the click, its answer takes it back, then the
                  // lobby's message box (84 49, as the exe shows it: show_system_message's "debug")
                  // says why in the player's language
                  removeChild(card);
                  Names.rename(AK_ID,"spare");
                  names("a rename to be refused",{"12":"spare"});
                  own(1,[[PKP_ID,"feather"],[MOSIN_ID,"quill"]]);
                  names("the refusal's answer",{"12":"AK-74M"});
                  for each(var language:String in HarnessText.LANGUAGES)
                  {
                     var why:* = HarnessText.DATA[language]["st_srp_item_rename_refused"];
                     require(why != null && String(why).length > 0,language + ": the refusal's text");
                  }
                  var text:String = String(HarnessText.DATA["english"]["st_srp_item_rename_refused"]);
                  var refusal:* = C("survarium.controls.Message").showMessage("debug",text,true);
                  require(refusal != null && refusal.text == text,"the refusal's message box shows its text");
                  trace("ITEMNAMES shot refused");
                  wait = 150;
                  break;
               case 10:
                  // armour, from its icon as a weapon: the window, Accept, the name at once
                  // the refusal's box and the windows before it closed (a window shown while another
                  // is up waits for it)
                  for(var w:int = 0; w < 64; w++)
                  {
                     try
                     {
                        C("survarium.controls.Message").close(w,true);
                     }
                     catch(none:Error)
                     {
                     }
                  }
                  type2("");
                  clickIcon(tileOf(VEST_ID));
                  wait = 15;
                  break;
               case 11:
                  box = shown();
                  require(box != null && box.textInput.defaultText == "Vest","the armour's window, its hint the stock name (\"" + (box == null ? "none" : box.textInput.defaultText) + "\")");
                  if(box == null)
                  {
                     break;
                  }
                  type("Lucky vest");
                  trace("ITEMNAMES shot armour-window");
                  wait = 150;
                  break;
               case 12:
                  calls.length = 0;
                  box.btnAccept.dispatchEvent(new (C("scaleform.clik.events.ButtonEvent"))("buttonClick"));
                  require(callsOf("srp_rename_item") == "[" + VEST_ID + ",Lucky vest]","Accept sends srp_rename_item for the armour: " + callsOf("srp_rename_item"));
                  names("armour at the click",{"14":"Lucky vest","15":"5.45x39"});
                  require(cardTitle(VEST_ID) == "Lucky vest","the armour's card: the own name alone (\"" + cardTitle(VEST_ID) + "\")");
                  own(1,[[PKP_ID,"feather"],[MOSIN_ID,"quill"],[VEST_ID,"Lucky vest"]]);
                  names("armour answered",{"14":"Lucky vest"});
                  expectSearch("vest",[VEST_ID]);
                  expectSearch("lucky",[VEST_ID]);
                  type2("");
                  wait = 60;
                  break;
               case 13:
                  // the picture: the tile and the card of the armour named
                  card = new (C("InventoryItemHint"))();
                  card.data = inventory.getInventoryItem(VEST_ID);
                  card.x = 860;
                  card.y = 40;
                  addChild(card);
                  trace("ITEMNAMES shot armour");
                  wait = 150;
                  break;
               case 14:
                  removeChild(card);
                  require(slotName(2) == "Lucky vest","the armour's kit slot shows the name (\"" + slotName(2) + "\")");
                  loadouts();
                  wait = 15;
                  break;
               case 15:
                  box = shown();
                  require(box != null && box.textInput.defaultText == "Loadout 3" && box.textInput.text == "","the loadout's window: empty, its hint \"Loadout 3\" (\"" + (box == null ? "none" : box.textInput.defaultText) + "\")");
                  require(calls.length == 0 && profile.presetRenameIcon(0) == null,"a click on the icon chooses nothing and closes the list (" + calls.join(" ") + ")");
                  if(box == null)
                  {
                     break;
                  }
                  type("Snipers");
                  trace("ITEMNAMES shot loadout-window");
                  wait = 150;
                  break;
               case 16:
                  box.btnAccept.dispatchEvent(new (C("scaleform.clik.events.ButtonEvent"))("buttonClick"));
                  require(callsOf("srp_rename_loadout") == "[3,Snipers]","Accept sends srp_rename_loadout(3, the name): " + callsOf("srp_rename_loadout"));
                  require(Profile.loadoutName(3) == "Snipers","the loadout named at the click (\"" + Profile.loadoutName(3) + "\")");
                  require(Names.take([{nickname:"N3;1;0;1",place:LOADOUTS},{nickname:"Snipers",place:3}]),"the loadouts' answer is taken");
                  require(Profile.loadoutName(3) == "Snipers" && Profile.loadoutName(2) == "Loadout 2","the answer keeps it; the others are \"Loadout N\"");
                  var ask:String = Profile.sellWarning(PKP_ID);
                  trace("ITEMNAMES the sale asks: " + ask);
                  require(ask == "Used in Loadout 2 and Snipers. Sell anyway?","the sale's question names the loadout (\"" + ask + "\")");
                  // a name too long for the column: cut with "…" before the icon
                  Names.renameLoadout(5,"WWWWWWWWWWWWWWWW");
                  var list:Sprite = openLoadouts();
                  var long:String = list == null ? "" : Object(list.getChildByName("4")).getChildAt(0).text;
                  require(long.charAt(long.length - 1) == "…" && long.length < 17,"a long name cut with \"…\" (\"" + long + "\")");
                  for(var each:int = 0; list != null && each < 5; each++)
                  {
                     rowIcons(each,list);
                  }
                  var row:* = list == null ? null : list.getChildByName("2");
                  if(row != null)
                  {
                     row.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OVER,false));
                     var nameShown:String = row.getChildAt(0).text;
                     require(nameShown == "Snipers","the list's row shows the name (\"" + nameShown + "\")");
                  }
                  require(String(profile.labelText.text).indexOf("Loadout 2") == 0,"the title names the active loadout (\"" + profile.labelText.text + "\")");
                  trace("ITEMNAMES shot loadouts");
                  wait = 150;
                  break;
               case 17:
                  // an empty name: "Loadout 3" again; a sign-in's names (a relog) show srp's
                  C("survarium.controls.Transient").closeAll();
                  Names.renameLoadout(3,"");
                  require(Profile.loadoutName(3) == "Loadout 3","an empty name is the stock one at once");
                  Names.take([{nickname:"N3;1;0;1",place:LOADOUTS}]);
                  Names.renameLoadout(2,"Bots");
                  require(String(profile.labelText.text).indexOf("Bots") == 0,"the title shows the active loadout's new name at once (\"" + profile.labelText.text + "\")");
                  Names.take([{nickname:"N3;1;0;1",place:LOADOUTS},{nickname:"Snipers",place:3},{nickname:"WWWWWWWWWWWWWWWW",place:5}]);
                  Names.take([{nickname:"N3;0;0;1",place:LOADOUTS},{nickname:"Snipers",place:3}]);
                  require(Profile.loadoutName(2) == "Loadout 2" && Profile.loadoutName(3) == "Snipers","a sign-in's names drop the renames not answered");
                  break;
               default:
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

      // The loadout list: srp's presets list (loadout 2 active, the PKP in loadouts 2 and 3), the
      // list opened from the title, a rename icon on each row after its name; a click on row 3's.
      private function loadouts() : void
      {
         // the Character panel alone, beside where the inventory was
         inventory.visible = false;
         addChild(profile);
         profile.x = 600;
         profile.y = 30;
         // the lobby's transient layer, over the windows (LobbyMenu's): the list is carried onto it
         var layer:Sprite = new Sprite();
         addChild(layer);
         domain.getDefinition("survarium.controls.Transient").layer = layer;
         var words:Object = {};
         for(var k:String in HarnessText.DATA["english"])
         {
            words[k] = HarnessText.DATA["english"][k];
         }
         words["clan_players_level_label"] = "Lvl.";
         words["change"] = "Rename";
         words["ok"] = "OK";
         words["cancel"] = "Cancel";
         domain.getDefinition("survarium.data.LocalizationData").setData(words);
         var rows:Array = [{place:PRESETS_FIRST,nickname:"P2;L;0;0;2;0;-1"}];
         for each(var preset:String in ["1;1;12;1","2;1;15;2","3;1;9;1","4;0;-1;1","5;0;-1;1"])
         {
            rows.push({place:PRESETS_FIRST + rows.length,nickname:preset});
         }
         rows.push({place:PRESETS_FIRST + 6,nickname:"U;" + PKP_ID + ":6"});
         require(Profile.presetsTake(rows),"the presets taken");
         var list:Sprite = openLoadouts();
         require(list != null,"the title opens the loadout list");
         if(list == null)
         {
            return;
         }
         for(var i:int = 0; i < 5; i++)
         {
            var row:* = list.getChildByName(String(i));
            var icon:* = profile.presetRenameIcon(i);
            var name:* = row.getChildAt(0);
            var detail:* = row.getChildAt(1);
            var r:Rectangle = icon == null ? null : icon.getBounds(row);
            trace("ITEMNAMES loadout " + (i + 1) + " " + name.text + " | " + detail.text + " | icon " + r);
            require(r != null && r.width >= 8 && r.height >= 8,"row " + (i + 1) + ": its rename icon");
            if(r != null)
            {
               rowIcons(i,list);
            }
         }
         calls.length = 0;
         var at:Rectangle = profile.presetRenamePencil(2);
         list.getChildByName("2").dispatchEvent(new MouseEvent(MouseEvent.CLICK,true,false,at.x + at.width / 2,at.y + at.height / 2));
      }

      // A row's rename pencil: in the one column (row 1's x), after the name's text and before
      // the level, centred on the name's text.
      private function rowIcons(i:int, list:Sprite) : void
      {
         var row:* = list.getChildByName(String(i));
         var name:* = row.getChildAt(0);
         var detail:* = row.getChildAt(1);
         var r:Rectangle = profile.presetRenamePencil(i);
         var column:Number = profile.presetRenamePencil(0).left;
         var text:Number = name.y + 2 + name.textHeight / 2;
         trace("ITEMNAMES loadout " + (i + 1) + " \"" + name.text + "\" icon " + r + ", text middle " + text);
         require(Math.abs(r.left - column) < 0.5,"row " + (i + 1) + ": the icon in the column (" + r.left + ", row 1's " + column + ")");
         require(r.left >= name.x + 2 + name.textWidth + 4 && r.right < detail.x,"row " + (i + 1) + ": the icon between the name and the level (" + r + ")");
         require(r.height >= 12 && Math.abs((r.top + r.bottom) / 2 - text) <= 1,"row " + (i + 1) + ": the pencil seen, centred on the name's text (" + r + ", " + text + ")");
      }

      // The title pressed: the loadout list open (Transient's top).
      private function openLoadouts() : Sprite
      {
         var Transient:Object = domain.getDefinition("survarium.controls.Transient");
         Transient.closeAll();
         profile.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN,true,false,40,15));
         trace("ITEMNAMES the list at " + (Transient.top() == null ? "none" : Transient.top().getBounds(this)));
         return Transient.top() as Sprite;
      }

      // srp's own names page, as PlayerRanking.fillPlayers gives it to ItemNames.take.
      private function own(kind:int, list:Array) : Boolean
      {
         var rows:Array = [{nickname:"N1;" + kind + ";0;1",place:OWN}];
         for each(var pair:Array in list)
         {
            rows.push({nickname:pair[1],place:pair[0]});
         }
         return Names.take(rows);
      }

      // The icon on the weapons' and armour's tiles, at the right end of the name bar; none on a
      // stack's.
      private function icons() : void
      {
         for each(var id:int in [PKP_ID,AK_ID,MOSIN_ID,VEST_ID,AMMO_ID])
         {
            var tile:* = tileOf(id);
            var icon:* = tile == null ? null : tile.itemRenderer.renameIcon;
            var shownIcon:Boolean = icon != null && icon.visible;
            require(shownIcon == (id != AMMO_ID),"tile " + id + ": the rename icon " + (shownIcon ? "shown" : "not shown"));
            if(!shownIcon)
            {
               continue;
            }
            var r:Rectangle = icon.getBounds(tile.itemRenderer);
            var bar:Rectangle = tile.itemRenderer.textName.getBounds(tile.itemRenderer);
            trace("ITEMNAMES tile " + id + " icon " + r + " in the name bar " + bar + "; the button's own size " + icon.getChildAt(0).width.toFixed(1) + " x " + icon.getChildAt(0).height.toFixed(1));
            require(r.right <= bar.right && r.right >= bar.right - 6,"the icon's right end (" + r.right + ") at the bar's (" + bar.right + ")");
            require(r.top >= bar.top - 1 && r.bottom <= bar.bottom + 1,"the icon (" + r.top + " to " + r.bottom + ") inside the bar (" + bar.top + " to " + bar.bottom + ")");
            require(r.width >= 8 && r.height >= 8,"the icon can be seen (" + r.width + " x " + r.height + ")");
         }
      }

      // A press and a click on the tile at its icon's middle (the tile takes them: its children
      // get no mouse).
      private function clickIcon(tile:*) : void
      {
         var icon:* = tile.itemRenderer.renameIcon;
         var r:Rectangle = icon.getBounds(tile);
         var x:Number = r.x + r.width / 2;
         var y:Number = r.y + r.height / 2;
         var down:MouseEvent = new MouseEvent(MouseEvent.MOUSE_DOWN,true,false,x,y);
         var at:Point = tile.localToGlobal(new Point(x,y));
         trace("ITEMNAMES click at " + at + " (the event's stage point " + down.stageX + "," + down.stageY + "): on the icon " + tile.itemRenderer.renameHit(at.x,at.y));
         tile.dispatchEvent(down);
         tile.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_UP,true,false,x,y));
         tile.dispatchEvent(new MouseEvent(MouseEvent.CLICK,true,false,x,y));
      }

      // The inventory tile drawing an item.
      private function tileOf(id:int) : *
      {
         var tiles:Array = [];
         find(inventory.itemsTileList,C("survarium.item.InventoryItem"),tiles);
         for each(var tile:* in tiles)
         {
            if(tile.visible && tile.data != null && int(tile.data.itemId) == id)
            {
               return tile;
            }
         }
         return null;
      }

      // Each item's name as its tile shows it (the list's tiles drawn now).
      private function names(when:String, want:Object) : void
      {
         inventory.itemsTileList.validateNow();
         for(var id:String in want)
         {
            var tile:* = tileOf(int(id));
            if(tile != null)
            {
               tile.validateNow();
               tile.itemRenderer.validateNow();
            }
            var drawn:String = tile == null ? "(no tile)" : tile.itemRenderer.textName.textField.text;
            var data:String = inventory.getInventoryItem(int(id)).name;
            require(drawn == want[id] && data == want[id],when + ": item " + id + " shows \"" + drawn + "\" (its data \"" + data + "\"), not \"" + want[id] + "\"");
         }
      }

      // The paper doll's item in a slot, its name as its renderer draws it.
      private function slotName(slot:int) : String
      {
         var data:* = profile.profileItems.dataProvider;
         for(var i:int = 0; data != null && i < data.length; i++)
         {
            if(int(data[i].slotId) == slot)
            {
               var renderers:Array = [];
               find(profile.profileItems,C("survarium.controls.ItemRendererFull"),renderers);
               for each(var r:* in renderers)
               {
                  if(r.data != null && int(r.data.itemId) == int(data[i].itemId))
                  {
                     r.validateNow();
                     return r.textName.text;
                  }
               }
               return "(no renderer of " + renderers.length + ") " + data[i].name;
            }
         }
         return "(empty)";
      }

      // The card's title for an item (ItemInfoRenderer, as the hint shows it).
      private function cardTitle(id:int) : String
      {
         var info:* = new (C("InventoryItemHint"))();
         info.data = inventory.getInventoryItem(id);
         return info.itemName.textField.text;
      }

      // The search: the stock name or the own one, every word, any order, part of a word, any script.
      private function search() : void
      {
         box = find(inventory,C("TextInputFriendName"));
         require(box != null,"the list has a search box");
         if(box == null)
         {
            return;
         }
         expectSearch("feather",[PKP_ID,MOSIN_ID]);
         expectSearch("pkp",[PKP_ID]);
         expectSearch("pkp feather",[PKP_ID]);
         expectSearch("feather pkp",[PKP_ID]);
         expectSearch("feat pk",[PKP_ID]);
         expectSearch("FEATHER мосин",[MOSIN_ID]);
         expectSearch("мосина",[MOSIN_ID]);
         expectSearch("перо",[AK_ID]);
         expectSearch("ПЕР ak",[AK_ID]);
         expectSearch("ak",[AK_ID]);
         expectSearch("feather ak",[]);
         expectSearch("vest",[VEST_ID]);
         // whole words first: "feather" before "featherweight" (the search's own ranking)
         own(2,[[PKP_ID,"feather"],[MOSIN_ID,"feather"],[AK_ID,"featherweight"]]);
         type2("feather");
         var dp:* = inventory.itemsTileList.dataProvider;
         var order:Array = [];
         for(var i:int = 0; dp != null && i < dp.length; i++)
         {
            order.push(dp[i].name);
         }
         trace("ITEMNAMES search \"feather\" with a featherweight: " + order.join(", "));
         require(order.join("|") == "feather|feather|featherweight","whole words first (" + order.join(", ") + ")");
         own(2,[[PKP_ID,"feather"],[MOSIN_ID,"feather"],[AK_ID,"Перо"]]);
         // left typed for the picture: the tag lists its weapons together
         type2("feather");
      }

      private function expectSearch(text:String, want:Array) : void
      {
         type2(text);
         var dp:* = inventory.itemsTileList.dataProvider;
         var got:Array = [];
         var shownNames:Array = [];
         for(var i:int = 0; dp != null && i < dp.length; i++)
         {
            got.push(int(dp[i].itemId));
            shownNames.push(dp[i].name + " (" + dp[i].stockName + ")");
         }
         trace("ITEMNAMES search \"" + text + "\": " + shownNames.join(", "));
         require(got.sort().join("|") == want.slice().sort().join("|"),"\"" + text + "\" lists items " + got.join(", ") + ", not " + want.join(", "));
      }

      // Another player's information window: srp's names (N2) before its 93, the kits stamped as
      // LobbyMenu.fill_victory_screen_player stamps them, the window shown.
      private function viewed() : void
      {
         require(Names.take([{nickname:"N2;0;1",place:VIEWED},{nickname:"feather",place:0 << 8 | 7}]),"the viewed page is taken");
         var kits:Array = [{name:"Kit 1",level:10,state:0,items:[{dictId:PKP,slotId:7,condition_or_stack:10000,parameters:[],modifiers:[],rarity_level:0},{dictId:VEST,slotId:2,condition_or_stack:10000,parameters:[],modifiers:[],rarity_level:0}]}];
         Names.stampViewed(kits);
         require(kits[0].items[0].srpName == "feather" && kits[0].items[1].srpName == undefined,"the 93's weapon given its name by kit and slot");
         C("survarium.controls.Message").showMessage("player_info",{nickname:"Alice",profiles:kits,inventoryList:inventory},true);
      }

      // The names a profile's paper doll shows.
      private function dollNames(profile:*) : Array
      {
         var out:Array = [];
         var data:* = profile == null ? null : profile.profileItems.dataProvider;
         for(var i:int = 0; data != null && i < data.length; i++)
         {
            if(data[i] != null)
            {
               out.push(data[i].name);
            }
         }
         return out;
      }

      // The window shown on Message's stage last.
      private function shown() : *
      {
         for(var i:int = windows.numChildren - 1; i >= 0; i--)
         {
            var w:* = windows.getChildAt(i);
            if(w.visible && w.hasOwnProperty("btnAccept"))
            {
               return w;
            }
         }
         return null;
      }

      // typed into the rename window
      private function type(text:String) : void
      {
         box.textInput.text = text;
         box.textInput.dispatchEvent(new Event(Event.CHANGE));
      }

      // typed into the search box
      private function type2(text:String) : void
      {
         var search:* = find(inventory,C("TextInputFriendName"));
         search.text = text;
         search.dispatchEvent(new Event(Event.CHANGE));
      }

      private function callsOf(name:String) : String
      {
         var out:Array = [];
         for each(var call:Array in calls)
         {
            if(call[0] == name)
            {
               out.push("[" + call.slice(1).join(",") + "]");
            }
         }
         return out.join(" ");
      }

      private static function find(c:*, type:Class, all:Array = null) : *
      {
         for(var i:int = 0; i < c.numChildren; i++)
         {
            var child:* = c.getChildAt(i);
            if(child is type)
            {
               if(all == null)
               {
                  return child;
               }
               all.push(child);
            }
            if(child is flash.display.DisplayObjectContainer)
            {
               var found:* = find(child,type,all);
               if(found != null)
               {
                  return found;
               }
            }
         }
         return null;
      }

      private function require(ok:Boolean, why:String) : void
      {
         if(!ok)
         {
            failures.push(why);
            trace("ITEMNAMES FAIL " + why);
         }
      }

      private function finish(result:String) : void
      {
         trace("ITEMNAMES RESULT " + result);
      }
   }
}

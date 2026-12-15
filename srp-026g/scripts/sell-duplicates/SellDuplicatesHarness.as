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
   import flash.geom.Rectangle;
   import flash.net.URLRequest;
   import flash.system.ApplicationDomain;
   import flash.system.LoaderContext;
   import flash.text.TextField;

   // The inventory's Sell duplicates button and its tip (docs/notes/sell-duplicates.md) with the lobby
   // movie's own inventory list, the pointer moved by check.sh (xdotool), as a player's:
   // - the stash: a rifle with a gold name, a plain copy (sold), a copy wearing a scope (kept), a
   //   helmet with no gold copy (kept): the button lit, one duplicate;
   // - the pointer on the lit button: the tip, its lines the dictionary's, on the screen;
   // - the gold rifle sold: the button greyed; the pointer on it: the tip still;
   // - every language: the tip's lines, each whole on one line, on the screen, the words the
   //   dictionary marks <gold> in a gold item's name colour (Colors.RANK_3), the rest not.
   // Asks check.sh "SELLTIP DO <n> move <x> <y>" (stage pixels), "SELLTIP DO <n> shot <name>" and
   // "SELLTIP DO <n> calibrate", each once, in order; ends with "SELLTIP RESULT pass" or
   // "SELLTIP RESULT fail: ...".
   public class SellDuplicatesHarness extends Sprite
   {
      private static const RIFLE:int = 9001;

      private static const HELMET:int = 9003;

      private static const SCOPE:int = 2102;

      private static const GOLD_ITEM:int = 11;

      private static const PLAIN_ITEM:int = 12;

      private static const FITTED_ITEM:int = 13;

      private static const HELMET_ITEM:int = 14;

      private static const SCOPE_ITEM:int = 16;

      private static const TIP_KEYS:Array = ["st_srp_inventory_sell_duplicates_tip_kept","st_srp_inventory_sell_duplicates_tip_sells","st_srp_inventory_sell_duplicates_tip_loadout","st_srp_inventory_sell_duplicates_tip_fitted"];

      // frames a condition is waited for at most
      private static const PATIENCE:int = 600;

      private var loader:Loader = new Loader();

      private var domain:ApplicationDomain;

      private var lobby:MovieClip;

      private var inventory:*;

      private var shop:*;

      private var tipLayer:Sprite;

      private var failures:Array = [];

      private var frames:int = 0;

      private var step:int = 0;

      private var asked:int = 0;

      private var language:int = 0;

      private var wait:int = 0;

      // what the next step waits for (null: nothing), and how much longer
      private var until:Function = null;

      private var patience:int = 0;

      private var mouseSeen:Boolean = false;

      public function SellDuplicatesHarness()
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
               trace("SELLTIP error " + e.error);
            }
         });
         loader.load(new URLRequest("lobby_menu.swf"),new LoaderContext(false,new ApplicationDomain()));
      }

      private function C(name:String) : Class
      {
         return domain.getDefinition(name) as Class;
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
            at = "the icons";
            var Container:Class = C("survarium.data.IconContainer");
            for each(var icons:String in ["weapons","equipment","consumables","factionItemIcons","bundles","camo","decals","vouchers"])
            {
               new Container(icons,1,1,new BitmapData(1,1,true,0),false,1,0,0,false);
            }
            at = "the items";
            var descriptor:* = new (C("survarium.data.ItemDescriptor"))("sell-duplicates-check");
            descriptor.setItemsDictionary([item(RIFLE,Category("ASSAULT_RIFLES"),"Rifle",5),item(HELMET,Category("HELMETS"),"Helmet",4),item(SCOPE,Category("SCOPES"),"Scope",3)]);
            at = "the shop";
            shop = new (C("survarium.controls.GangShop"))();
            shop.registerItemDescriptor(descriptor);
            shop.setupShopItems([offer(RIFLE),offer(HELMET),offer(SCOPE)]);
            at = "the lobby";
            lobby = new MovieClip();
            lobby.scaleX = lobby.scaleY = 0.78;
            addChild(lobby);
            domain.getDefinition("survarium.controls.SrvContextMenu").registerStage(stage,lobby);
            var profile:* = new (C("SrvLocalPlayerProfile"))();
            // the kit and the pieces told to the exe's lobby character (patch 300): Ruffle has no ExternalInterface
            domain.getDefinition("survarium.player.LocalPlayerProfile").exe = function(... call):* { return true; };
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
            profile.paperDoll.ammoControl = new (C("survarium.ammo.AmmoShareControll"))();
            profile.paperDoll.ammoControl.registerShop(shop);
            profile.paperDoll.ammoControl.registerInventory(inventory);
            inventory.item_control = card;
            // the game's tips over everything (the lobby's tipContainer)
            tipLayer = new Sprite();
            addChild(tipLayer);
            domain.getDefinition("scaleform.clik.controls.ToolTip").tipContainer = tipLayer;
            stage.addEventListener(MouseEvent.MOUSE_MOVE,this.onMouse);
            // the texts come once the list is built (step 0), as the game sends them: its
            // LocalizationData.addCallback (onLocal) waits for them then, and takes each language
            addEventListener(Event.ENTER_FRAME,this.tick);
         }
         catch(err:Error)
         {
            finish("fail: " + at + ": " + err);
         }
      }

      private function onMouse(e:MouseEvent) : void
      {
         if(!mouseSeen)
         {
            mouseSeen = true;
            trace("SELLTIP mouse at " + Math.round(stage.mouseX) + "," + Math.round(stage.mouseY));
         }
      }

      // The lobby's texts in `language` as the exe gives them (set_localization_data).
      private function texts(language:String) : void
      {
         var data:Object = {sell:"Sell",shop:"Shop",inventory_label:"Inventory",non_faction_items:"Any"};
         var key:String;
         for(key in HarnessText.DATA[language])
         {
            data[key] = HarnessText.DATA[language][key];
         }
         for(key in HarnessText.STOCK[language])
         {
            data[key] = HarnessText.STOCK[language][key];
         }
         domain.getDefinition("survarium.data.LocalizationData").setData(data);
      }

      private static function item(dictId:int, category:int, name:String, level:int) : Object
      {
         return {dictId:dictId,category:category,name:name,level:level,icon_row:1,icon_column:1,is_stack:false,modifiers:[],item_properties:[]};
      }

      private static function offer(dictId:int) : Object
      {
         return {dictId:dictId,faction_id:0,level:0,cost:100,condition_or_stack:10000};
      }

      private static function owned(id:int, dictId:int, rarity:int, attachedTo:int = 0, upgrades:Array = null) : Object
      {
         return {id:id,dictId:dictId,faction_id:0,condition_or_stack:10000,modifiers:[],rarity_level:rarity,repair_time:0,reroll_time:0,is_attached_to:attachedTo,upgrades:(upgrades != null ? upgrades : [])};
      }

      private static function stash(gold:Boolean) : Array
      {
         var items:Array = [owned(PLAIN_ITEM,RIFLE,1),owned(FITTED_ITEM,RIFLE,2,0,[{id:SCOPE_ITEM,dict_id:SCOPE,value:0,param:3}]),owned(SCOPE_ITEM,SCOPE,0,FITTED_ITEM),owned(HELMET_ITEM,HELMET,1)];
         return gold ? [owned(GOLD_ITEM,RIFLE,3)].concat(items) : items;
      }

      private function tick(e:Event) : void
      {
         if(++frames < 10 || --wait > 0)
         {
            return;
         }
         if(until != null)
         {
            if(!until() && --patience > 0)
            {
               return;
            }
            until = null;
         }
         wait = 3;
         try
         {
            switch(step++)
            {
               case 0:
                  texts("english");
                  inventory.fillSellers([]);
                  inventory.sellersTabPage.selectedIndex = 0;
                  inventory.filterItems(null);
                  inventory.optionControl.checkbox_all_traders.selected = true;
                  var offers:Array = [];
                  shop.forEachItem(function(entry:*):Boolean
                  {
                     offers.push(entry);
                     return false;
                  });
                  inventory.setupShopItems(offers);
                  inventory.setupInventoryData(stash(true));
                  inventory.toggleShopMode(false);
                  inventory.inventoryTabPage.selectedIndex = 0;
                  break;
               case 1:
                  var sold:Array = inventory.duplicates().map(function(d:*, i:int, a:Array):int { return int(d.itemId); });
                  require(sold.join(",") == String(PLAIN_ITEM),"the duplicates: the plain rifle only (" + sold.join(",") + ")");
                  require(button().visible && tip().visible && button().enabled,"the button shown, lit");
                  ask("calibrate");
                  waitFor(function():Boolean { return mouseSeen; });
                  break;
               case 2:
                  pointAt(button());
                  waitFor(tipShown);
                  break;
               case 3:
                  checkTip("english, the lit button");
                  ask("shot english");
                  wait = 90;
                  break;
               case 4:
                  away();
                  break;
               case 5:
                  // the gold rifle sold: nothing left to sell
                  inventory.setupInventoryData(stash(false));
                  require(inventory.duplicates().length == 0,"the gold rifle sold: nothing to sell (" + inventory.duplicates().length + ")");
                  require(!button().enabled,"the gold rifle sold: the button greyed");
                  pointAt(button());
                  waitFor(tipShown);
                  break;
               case 6:
                  checkTip("english, the greyed button");
                  ask("shot english-greyed");
                  wait = 90;
                  break;
               case 7:
                  away();
                  break;
               case 8:
                  // The game gives the texts once, and the list's onLocal takes them then only
                  // (ShopOwnedHarness): a later language's label and lines given here as it does.
                  var t:Object = HarnessText.DATA[HarnessText.LANGUAGES[language]];
                  texts(HarnessText.LANGUAGES[language]);
                  button().label = t.st_srp_inventory_sell_duplicates;
                  tip().tipData = C("survarium.controls.InventoryList").sellDuplicatesTip(TIP_KEYS.map(function(key:String, i:int, a:Array):String { return t[key]; }).join("\n"));
                  pointAt(button());
                  waitFor(tipShown);
                  break;
               case 9:
                  var name:String = HarnessText.LANGUAGES[language];
                  checkTip(name);
                  if(name != "english")
                  {
                     ask("shot " + name);
                     wait = 90;
                  }
                  if(++language < HarnessText.LANGUAGES.length)
                  {
                     step = 7;
                  }
                  break;
               default:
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

      private function ask(what:String) : void
      {
         trace("SELLTIP DO " + ++asked + " " + what);
      }

      private function waitFor(condition:Function) : void
      {
         until = condition;
         patience = PATIENCE;
      }

      // The pointer on `target`'s middle, through check.sh.
      private function pointAt(target:DisplayObject) : void
      {
         var at:Rectangle = target.getBounds(stage);
         ask("move " + Math.round(at.x + at.width / 2) + " " + Math.round(at.y + at.height / 2));
      }

      // The pointer off the window, the tip gone with it.
      private function away() : void
      {
         ask("move 4 4");
         waitFor(function():Boolean { return !tipShown(); });
      }

      private function tipShown() : Boolean
      {
         return tipLayer.numChildren == 1 && tipLayer.getChildAt(0).visible;
      }

      // The tip's lines the dictionary's, each whole on one line, the tip on the screen.
      private function checkTip(what:String) : void
      {
         require(tipShown(),what + ": the tip shows (" + tipLayer.numChildren + ")");
         if(!tipShown())
         {
            return;
         }
         var renderer:* = tipLayer.getChildAt(0);
         var field:TextField = renderer.textField as TextField;
         var t:Object = HarnessText.DATA[HarnessText.LANGUAGES[language]];
         var marked:String = TIP_KEYS.map(function(key:String, i:int, a:Array):String { return t[key]; }).join("\n");
         var want:Array = marked.split(/<\/?gold>/).join("").split("\n");
         var got:Array = field.text.split("\r").join("\n").split("\n");
         require(got.join("|") == want.join("|"),what + ": the tip's lines (" + got.join(" | ") + ")");
         // the marked words in a gold item's name colour, each mark's every letter; the rest not
         var gold:uint = uint(domain.getDefinition("survarium.constants.Colors").RANK_3);
         var plain:String = want.join("\n");
         var parts:Array = marked.split(/<\/?gold>/);
         var at:int = 0;
         var golden:Array = [];
         for(var p:int = 0; p < parts.length; p++)
         {
            for(var c:int = 0; c < String(parts[p]).length; c++)
            {
               if(String(parts[p]).charAt(c) != "\n" && String(parts[p]).charAt(c) != " ")
               {
                  var isGold:Boolean = uint(field.getTextFormat(at,at + 1).color) == gold;
                  if(isGold != (p % 2 == 1))
                  {
                     golden.push(plain.charAt(at) + "@" + at);
                  }
               }
               at++;
            }
         }
         require(parts.length == 5 && golden.length == 0,what + ": the word gold in gold (two of them), nothing else (" + (parts.length - 1) / 2 + " marks; wrong: " + golden.join(" ") + ")");
         require(field.numLines == want.length,what + ": one line each (" + field.numLines + ")");
         var shape:Rectangle = renderer.getBounds(tipLayer);
         trace("SELLTIP " + what + " tip " + Math.round(shape.width) + "x" + Math.round(shape.height) + " at " + Math.round(shape.x) + "," + Math.round(shape.y));
         require(shape.left >= 0 && shape.top >= 0 && shape.right <= stage.stageWidth && shape.bottom <= stage.stageHeight,what + ": the tip on the screen (" + shape + ")");
         var inside:Rectangle = field.getBounds(tipLayer);
         require(field.textWidth <= field.width / field.scaleX - 4 + 0.5 && inside.right <= shape.right,what + ": the text whole in the tip (" + field.textWidth + " in " + field.width + ")");
      }

      private function button() : *
      {
         return tip().getChildAt(0);
      }

      // The button's tip: the list's ReasonsTip holding a button.
      private function tip() : *
      {
         var Tip:Class = C("survarium.player.ReasonsTip");
         for(var i:int = 0; i < inventory.numChildren; i++)
         {
            var c:* = inventory.getChildAt(i);
            if(c is Tip && c.numChildren == 1)
            {
               return c;
            }
         }
         throw new Error("no sell duplicates tip");
      }

      private function require(ok:Boolean, why:String) : void
      {
         trace("SELLTIP " + (ok ? "ok " : "FAIL ") + why);
         if(!ok)
         {
            failures.push(why);
         }
      }

      private function finish(result:String) : void
      {
         trace("SELLTIP RESULT " + result);
      }
   }
}

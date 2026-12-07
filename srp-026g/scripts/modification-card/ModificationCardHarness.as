package
{
   import flash.display.BitmapData;
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.Loader;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.events.UncaughtErrorEvent;
   import flash.geom.Rectangle;
   import flash.geom.Point;
   import flash.net.URLRequest;
   import flash.system.ApplicationDomain;
   import flash.system.LoaderContext;

   // The modification window's item card (docs/notes/reroll-keep-old.md, "The item's stats on
   // hover") at 2560 x 1440, with the lobby movie's own root, inventory and cards. The window opened
   // as the item card's Modification opens it (Message "upgrade_item", ItemCard.upgradeItem);
   // its item's picture hovered: the card is the inventory's (LobbyMenu.itemHintRenderer, in the
   // cards' layer) at the inventory row's card's size, left of the window (right of it with no room
   // on the left), on the screen; no tooltip. The window low on the screen, and the card past the
   // stage's bottom as Shift or Alt resize it: it stays on the screen. The picture left, and the
   // window closed under the pointer: no card. An item tip
   // (SrvItemHintRednerer, another player's gear) is drawn at the lobby's scale too, not twice.
   // Then a reroll that offers two (the owner, 2026-12-04): two rows, in the window, apart, and
   // Choose sends the one picked ("MODCARD shot two": check.sh takes two.png).
   // Then Possible modifiers of the owner's body armour (2026-12-07, "sort them by type"): its rows
   // a group at a time (BonusGroup), the cards' order within one, a gap between groups and none
   // within one ("MODCARD shot groups": check.sh takes groups.png).
   // The root's own setup (LobbyMenu.init) stops outside the game at the stage it is not on yet,
   // after its messages' layer and the cards' listeners; its resize (onStageResize, the stage's
   // listener it never adds) is given here as it scales the layers.
   // Prints "MODCARD ..." lines and ends with "MODCARD RESULT pass" or "MODCARD RESULT fail: ...".
   public class ModificationCardHarness extends Sprite
   {
      private static const RIFLE:int = 9301;

      private static const OWNED_RIFLE:int = 7;

      // The owner's body armour (2026-12-07): [prop, name, modifier type (0 add, 1 percent),
      // direction (1 higher is better), postfix, values], in the cards' order (BonusOrder).
      private static const GROUPED:Array = [
         [20,"Ammo bags",0,1,"","1"],
         [106,"Weight limit",0,1,"kg","1 2 3"],
         [105,"Movement speed",1,1,"","0.01 0.02 0.03"],
         [116,"Energy costs",1,0,"","-0.06 -0.08 -0.1"],
         [104,"Stamina regeneration",1,1,"","0.06 0.08 0.1"],
         [103,"Regeneration",1,1,"","0.2 0.25 0.3"],
         [179,"Slow from bullets",1,0,"","-0.1 -0.12 -0.15"],
         [183,"Explosion damage",1,0,"","-0.1 -0.12 -0.15"],
         [186,"Back armor",0,1,"","1 2 3"],
         [127,"Experience received",1,1,"","0.2"],
         [130,"\"The Renaissance Army\" reputation",1,1,"","0.5"],
         [15,"Weight",1,0,"","-0.1 -0.12 -0.15"],
         [6,"Armor",0,1,"","3 4 5"],
         [8,"Isolation",0,1,"","15 20 25"]];

      // The window's modifiers: three, as his (movement speed, slow from bullets, armor).
      private static const HELD:Array = [
         held(3001,"Movement speed +3%",105,0.03),held(3002,"Slow from bullets -15%",179,-0.15),held(3003,"Armor +5",6,5)];

      // Its rows by type (BonusGroup): ammo bags; armor; speed; regen; weight; boosters.
      private static const BY_TYPE:Array = [20, 183,186,6,8, 105,179, 116,104,103, 106,15, 127,130];

      // The first row of each group but the first.
      private static const GROUP_STARTS:Array = [183,105,116,106,127];

      // 2560 x 1440 against the 1920 x 1080 design
      private static const SCALE:Number = 1440 / 1080;

      private var loader:Loader = new Loader();

      private var domain:ApplicationDomain;

      private var lobby:Object;

      private var inventory:*;

      private var cards:DisplayObjectContainer;

      private var window:*;

      private var rowCardWidth:Number;

      private var panelOrigin:Point;

      private var failures:Array = [];

      private var frames:int = 0;

      private var step:int = 0;

      private var wait:int = 0;

      public function ModificationCardHarness()
      {
         loader.contentLoaderInfo.addEventListener(Event.INIT,this.loaded);
         loader.contentLoaderInfo.addEventListener("ioError",function(e:Event):void
         {
            finish("fail: " + e);
         });
         loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void
         {
            e.preventDefault();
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
            lobby = loader.content;
            addChild(loader);
            domain.getDefinition("survarium.data.LocalizationData").setData({wear:"Wear",drop:"Drop",sell:"Sell",buy:"Buy",non_faction_items:"Any",reroll:"Change",item_modification:"Change modification"});
            var Container:Class = C("survarium.data.IconContainer");
            for each(var icons:String in ["equipment","weapons","camo","consumables","bundles","factionItemIcons","modifiers"])
            {
               new Container(icons,1,1,new BitmapData(1,1,true,0),false,1,0,0,false);
            }
            at = "the items";
            var Category:Object = domain.getDefinition("survarium.constants.ItemCategory");
            var descriptor:* = new (C("survarium.data.ItemDescriptor"))("modification-card-check");
            descriptor.setItemsDictionary([{dictId:RIFLE,category:Category.SNIPER_RIFLES,name:"Mosin carbine",level:4,icon_row:1,icon_column:1,is_stack:false,modifiers:[],item_properties:[]}]);
            lobby._itemDescriptor = descriptor;
            at = "the lobby's parts";
            inventory = lobby.inventory_list;
            var shop:* = lobby.shop_list;
            var card:* = lobby.item_control;
            shop.registerItemDescriptor(descriptor);
            shop.setupShopItems([]);
            inventory.registerItemDescriptor(descriptor);
            card.setInventory(inventory);
            inventory.item_control = card;
            lobby.player_profile.registerInventory(inventory);
            for(var i:int = 0; i < lobby.numChildren; i++)
            {
               lobby.getChildAt(i).visible = lobby.getChildAt(i).name == "stageLayer";
            }
            inventory.x = 960;
            inventory.y = 30;
            inventory.visible = true;
            lobby.addChild(inventory);
            domain.getDefinition("survarium.controls.SrvContextMenu").registerStage(stage,lobby);
            domain.getDefinition("scaleform.clik.managers.DragManager").init(stage,lobby);
            at = "the scale";
            // LobbyMenu.onStageResize at 2560 x 1440: the root at the scale, its stage layer at the
            // stage's, the tooltips' container at overlayScale, the cards as the root (placeOverlay)
            var Main:Object = domain.getDefinition("MainScene");
            Main.scaleFactor = SCALE;
            Main.overlayScale = Math.max(1,SCALE);
            domain.getDefinition("survarium.controls.Message").setScaleFactor(SCALE);
            lobby.scaleX = lobby.scaleY = SCALE;
            var layer:DisplayObjectContainer = DisplayObjectContainer(lobby).getChildByName("stageLayer") as DisplayObjectContainer;
            layer.scaleX = layer.scaleY = 1 / SCALE;
            // the overlay (the stage layer's last): the corner buttons, the cards, then the
            // tooltips' container, which the root's constructor adds after its setup
            var overlay:DisplayObjectContainer = DisplayObjectContainer(layer.getChildAt(layer.numChildren - 1));
            cards = DisplayObjectContainer(overlay.getChildAt(1));
            lobby.tipContainer = new Sprite();
            overlay.addChild(lobby.tipContainer);
            domain.getDefinition("scaleform.clik.controls.ToolTip").tipContainer = lobby.tipContainer;
            lobby.tipContainer.scaleX = lobby.tipContainer.scaleY = Main.overlayScale;
            at = "the messages";
            // the messages' layer (the root's _top_container, the victory screen's top_container),
            // in the layers as the root's setup puts it after where it stops, the window registered
            var top:DisplayObjectContainer = lobby.victory_screen.top_container;
            DisplayObjectContainer(layer.getChildAt(0)).addChild(top);
            var Message:Object = domain.getDefinition("survarium.controls.Message");
            Message.registerMessage("upgrade_item",C("SrvMessageRerollItemSkinned"));
            Message.initStage(top);
            cards.scaleX = cards.scaleY = SCALE;
            addEventListener(Event.ENTER_FRAME,this.tick);
         }
         catch(err:Error)
         {
            finish("fail: " + at + ": " + err + " " + err.getStackTrace());
         }
      }

      private function expect(what:String, ok:Boolean, got:String) : void
      {
         trace("MODCARD " + what + ": " + got + (ok ? "" : " (wrong)"));
         if(!ok)
         {
            failures.push(what + ": " + got);
         }
      }

      // The card the lobby shows, in the stage's pixels; null when none is up.
      private function shown() : Rectangle
      {
         var hint:* = lobby.itemHintRenderer;
         return hint.parent == cards && hint.data != null ? DisplayObject(hint).getBounds(stage) : null;
      }

      private function possibleOrigin() : Point
      {
         return possiblePanel().localToGlobal(new Point());
      }

      private function possiblePanel() : DisplayObjectContainer
      {
         var panelType:Class = C("survarium.item.PossibleModifiers");
         for(var i:int = 0; i < cards.numChildren; i++)
         {
            var panel:DisplayObject = cards.getChildAt(i);
            if(panel is panelType && panel.visible && panel.alpha > 0) return DisplayObjectContainer(panel);
         }
         throw new Error("Possible modifiers panel is missing");
      }

      private function onScreen(r:Rectangle) : Boolean
      {
         return r != null && r.left >= -1 && r.top >= -1 && r.right <= stage.stageWidth + 1 && r.bottom <= stage.stageHeight + 1;
      }

      private static function size(r:Rectangle) : String
      {
         return r == null ? "none" : Math.round(r.x) + "," + Math.round(r.y) + " " + Math.round(r.width) + "x" + Math.round(r.height);
      }

      private function row() : *
      {
         var list:* = inventory.itemsTileList;
         for(var i:int = 0; i < list.dataProvider.length; i++)
         {
            var r:* = list.getRendererAt(i,0);
            if(r != null && r.data != null && r.data.itemId == OWNED_RIFLE)
            {
               return r;
            }
         }
         throw new Error("no row of the rifle");
      }

      private function picture(type:String) : void
      {
         window.itemRenderer.dispatchEvent(new MouseEvent(type));
      }

      private function tick(e:Event) : void
      {
         if(++frames < 10 || --wait > 0)
         {
            return;
         }
         wait = 20;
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
                  inventory.setupInventoryData([{id:OWNED_RIFLE,dictId:RIFLE,faction_id:0,condition_or_stack:10000,modifiers:[],rarity_level:0,repair_time:0,reroll_time:0,is_attached_to:0}]);
                  break;
               case 1:
                  // the inventory row's card (built once the pointer rests: LobbyMenu.CARD_REST): the size to match
                  var List:Class = C("scaleform.clik.events.ListEvent");
                  var r:* = row();
                  inventory.itemsTileList.dispatchEvent(new List(List.ITEM_ROLL_OVER,false,true,r.index,-1,-1,r,r.data));
                  wait = 40;
                  break;
               case 2:
                  r = row();
                  List = C("scaleform.clik.events.ListEvent");
                  var rowCard:Rectangle = shown();
                  expect("the inventory row's card",rowCard != null,size(rowCard));
                  rowCardWidth = rowCard != null ? rowCard.width : 0;
                  inventory.itemsTileList.dispatchEvent(new List(List.ITEM_ROLL_OUT,false,true,r.index,-1,-1,r,r.data));
                  // the item card's Modification (ItemCard.upgradeItem): the window, a copy of the item
                  var item:* = row().data.clone();
                  item.itemId = row().data.itemId;
                  window = domain.getDefinition("survarium.controls.Message").showMessage("upgrade_item",item,true);
                  window.x = 1000;
                  window.y = 300;
                  break;
               case 3:
                  picture(MouseEvent.ROLL_OVER);
                  break;
               case 4:
                  var card:Rectangle = shown();
                  expect("the window's card is the inventory's",card != null,size(card));
                  expect("at the inventory row's card's width",card != null && Math.abs(card.width - rowCardWidth) < 1,(card != null ? Math.round(card.width) : 0) + " (the row's " + Math.round(rowCardWidth) + ")");
                  var frame:Rectangle = DisplayObject(window.background).getBounds(stage);
                  expect("left of the window",card != null && card.right <= frame.left + 1,size(card) + " | window " + size(frame));
                  expect("on the screen",onScreen(card),size(card));
                  expect("no tooltip",lobby.tipContainer.numChildren == 0,lobby.tipContainer.numChildren + " in the tooltips' container");
                  picture(MouseEvent.ROLL_OUT);
                  expect("the picture left: no card",shown() == null,size(shown()));
                  // no room on the left
                  window.x = 20;
                  picture(MouseEvent.ROLL_OVER);
                  break;
               case 5:
                  var right:Rectangle = shown();
                  var frameLeft:Rectangle = DisplayObject(window.background).getBounds(stage);
                  expect("no room on the left: right of the window",right != null && right.left >= frameLeft.right - 1 && onScreen(right),size(right) + " | window " + size(frameLeft));
                  picture(MouseEvent.ROLL_OUT);
                  // low on the screen
                  window.x = 1000;
                  window.y = 1100;
                  picture(MouseEvent.ROLL_OVER);
                  break;
               case 6:
                  expect("the window low: the card on the screen",onScreen(shown()),size(shown()));
                  // the card past the stage's bottom and its RESIZE, as Shift or Alt change its rows
                  // (ItemInfoRenderer.detailsFrame)
                  lobby.itemHintRenderer.y = 900;
                  lobby.itemHintRenderer.dispatchEvent(new Event(Event.RESIZE));
                  break;
               case 7:
                  expect("grown: the card on the screen",onScreen(shown()),size(shown()));
                  // closed under the pointer (Enter, Esc)
                  window.parent.removeChild(window);
                  break;
               case 8:
                  expect("the window closed: no card",shown() == null,size(shown()));
                  // an item tip (another player's gear: ToolTip with SrvItemHintRednerer)
                  var tip:* = new (C("SrvItemHintRednerer"))();
                  lobby.tipContainer.addChild(tip);
                  tip.data = row().data;
                  var drawn:Number = DisplayObject(tip.itemInfo).transform.concatenatedMatrix.a;
                  var lobbyScale:Number = cards.transform.concatenatedMatrix.a;
                  expect("an item tip at the lobby's scale",Math.abs(drawn - lobbyScale) < 0.01 && Math.abs(drawn - SCALE) < 0.01,drawn.toFixed(3) + " (the cards' " + lobbyScale.toFixed(3) + ")");
                  lobby.tipContainer.removeChild(tip);
                  break;
               case 9:
                  // A reroll that offers two (the owner, 2026-12-04: an item that holds all three
                  // of its types has two left with three grades a type; the exe gives the window
                  // the ids that are not -1, 0x29F680): the window opened again, the item's three
                  // filled in (fill_item_reroll_data), the first changed, two offered.
                  var again:* = row().data.clone();
                  again.itemId = row().data.itemId;
                  window = domain.getDefinition("survarium.controls.Message").showMessage("upgrade_item",again,true);
                  window.x = 1000;
                  window.y = 300;
                  break;
               case 10:
                  domain.getDefinition("survarium.controls.PlayerInfo").genericMoney = 1000;
                  new (C("survarium.data.PropertiesDescriptor"))("properties").setPropertiesDictionary(
                     [{prop_id:1,prop_name:"Damage",modifier_type:1,direction:1}]);
                  domain.getDefinition("survarium.data.ItemRolls").kinds[String(RIFLE)] = "1";
                  var kinds:Object = domain.getDefinition("survarium.data.RollKinds");
                  kinds.prop["1"] = "1";
                  kinds.icon["1"] = "0";
                  kinds.values["1"] = "0.03 0.04 0.05";
                  var callType:Class = C("scaleform.clik.events.ButtonEvent");
                  var recorded:Object = domain.getDefinition("HarnessExternal").lastArguments;
                  var displayOnly:Object = modifier(0,"Reload speed +3%");
                  delete displayOnly.id;
                  window.updateModifiers({regular_cost:200,modifiers:[modifier(2002,"Damage +3%"),displayOnly]});
                  window.modifiersList.selectedIndex = 1;
                  window.btnAccept.dispatchEvent(new callType(callType.CLICK));
                  expect("a display-only row sends its native index",recorded.reroll_item_modifier[1] === uint(1),String(recorded.reroll_item_modifier[1]));
                  window.updateModifiers({regular_cost:200,premium_cost:0,reroll_time:0,modifiers:[
                     modifier(2002,"Damage +3%"),modifier(2042,"Reload speed +3%"),modifier(2072,"Accuracy +3%")]});
                  window.modifiersList.selectedIndex = 0;
                  var preview:Object = domain.getDefinition("survarium.item.RerollPreview");
                  var weights:Array = domain.getDefinition("survarium.data.RollRows").rows;
                  checkUpgradeReroll(preview,weights);
                  for(var bonus:int = 2002; bonus <= 2004; bonus++)
                     weights.push({id:bonus,kind:1,weight:1,prop:1,icon:0,value:String((bonus-1999)/100)});
                  preview.take([{place:preview.START,nickname:"S20000000700000000000000c80"}]);
                  panelOrigin = possibleOrigin();
                  var click:Class = C("scaleform.clik.events.ButtonEvent");
                  window.btnAccept.dispatchEvent(new click(click.CLICK));
                  expect("reroll sends the selected modifier ID",recorded.reroll_item_modifier[1] === uint(0x80000000 | 2002),String(recorded.reroll_item_modifier[1]));
                  wait = 40;
                  break;
               case 11:
                  expect("Change keeps Possible modifiers in place",possibleOrigin().equals(panelOrigin),possibleOrigin() + " from " + panelOrigin);
                  var offers:* = window.modifiersList2;
                  var rows:DisplayObjectContainer = offers.container;
                  expect("two offered: the list shows two",offers.visible && offers.dataProvider.length == 2 && rows.numChildren == 2,offers.dataProvider.length + " offered, " + rows.numChildren + " rows");
                  var inside:Rectangle = DisplayObject(window.background).getBounds(stage);
                  var rowSizes:Array = [];
                  for(var k:int = 0; k < rows.numChildren; k++)
                  {
                     var offerRow:DisplayObject = rows.getChildAt(k);
                     var rowBounds:Rectangle = offerRow.getBounds(stage);
                     rowSizes.push(size(rowBounds));
                     expect("offer " + k + " drawn in the window",offerRow.visible && Object(offerRow).data != null && inside.containsRect(rowBounds),size(rowBounds) + " | window " + size(inside));
                  }
                  expect("the two apart",rows.numChildren == 2 && rows.getChildAt(0).getBounds(stage).bottom <= rows.getChildAt(1).getBounds(stage).top + 0.5,rowSizes.join(" / "));
                  expect("nothing chosen yet: Choose off",!window.btnAccept.enabled,String(window.btnAccept.enabled));
                  trace("MODCARD shot two");
                  wait = 600;
                  break;
               case 12:
                  window.modifiersList2.selectedIndex = 1;
                  expect("the second picked: Choose on",window.btnAccept.enabled,String(window.btnAccept.enabled));
                  var External:Object = domain.getDefinition("HarnessExternal");
                  var called:int = External.calls.length;
                  var ButtonEventClass:Class = C("scaleform.clik.events.ButtonEvent");
                  window.btnAccept.dispatchEvent(new ButtonEventClass(ButtonEventClass.CLICK));
                  expect("choice sends the same modifier ID and selected offer",External.lastArguments.modifier_choosed[1] === uint(0x80000000 | 2002) && External.lastArguments.modifier_choosed[2] == 1,String(External.lastArguments.modifier_choosed));
                  expect("choice sends immediately",External.calls.slice(called).indexOf("modifier_choosed") >= 0,External.calls.slice(called).join(","));
                  expect("Choose keeps Possible modifiers in place",possibleOrigin().equals(panelOrigin),possibleOrigin() + " from " + panelOrigin);
                  expect("choice returns to reroll without gears",window.rerollContainer.visible && !window.wheels.visible && window.modifiersList.dataProvider[0].id == 2004,String(window.modifiersList.dataProvider[0].id));
                  window.updateReroll([modifier(2003,"Damage +4%"),modifier(2004,"Damage +5%")]);
                  expect("older paid reply leaves newer choice visible",window.rerollContainer.visible,String(window.rerollContainer.visible));
                  window.modifiersList.selectedIndex = 0;
                  window.btnAccept.dispatchEvent(new ButtonEventClass(ButtonEventClass.CLICK));
                  expect("second roll works before any acknowledgement",window.modifiersList2.visible && !window.wheels.visible,String(window.modifiersList2.visible));
                  window.btnCancel.dispatchEvent(new ButtonEventClass(ButtonEventClass.CLICK));
                  expect("Cancel keeps Possible modifiers in place",window.rerollContainer.visible && possibleOrigin().equals(panelOrigin),possibleOrigin() + " from " + panelOrigin);
                  window.parent.removeChild(window);
                  break;
               case 13:
                  // Possible modifiers a group at a time (the owner 2026-12-07, "sort them by type"):
                  // the body armour of his screenshot, its kinds given in the cards' order
                  // (BonusOrder), opened in the window.
                  new (C("survarium.data.PropertiesDescriptor"))("properties").setPropertiesDictionary(GROUPED.map(
                     function(p:Array, i:int, a:Array):Object
                     {
                        return {prop_id:p[0],prop_name:p[1],modifier_type:p[2],direction:p[3],postfix:p[4]};
                     }).concat([{prop_id:1,prop_name:"Damage",modifier_type:1,direction:1}]));
                  var groupKinds:Object = domain.getDefinition("survarium.data.RollKinds");
                  var cell:Array = [];
                  for(var g:int = 0; g < GROUPED.length; g++)
                  {
                     groupKinds.prop[String(100 + g)] = String(GROUPED[g][0]);
                     groupKinds.icon[String(100 + g)] = "0";
                     groupKinds.values[String(100 + g)] = GROUPED[g][5];
                     cell.push(100 + g);
                  }
                  domain.getDefinition("survarium.data.ItemRolls").kinds[String(RIFLE)] = cell.join(" ");
                  var armour:* = row().data.clone();
                  armour.itemId = row().data.itemId;
                  window = domain.getDefinition("survarium.controls.Message").showMessage("upgrade_item",armour,true);
                  window.x = 600;
                  window.y = 200;
                  break;
               case 14:
                  window.updateModifiers({regular_cost:200,premium_cost:0,reroll_time:0,modifiers:HELD});
                  wait = 40;
                  break;
               case 15:
                  var panel:DisplayObjectContainer = possiblePanel();
                  var Renderer:Class = C("SrvModifierLabeledRendererSlectable");
                  var shownRows:Array = [];
                  for(var c:int = 0; c < panel.numChildren; c++)
                  {
                     if(panel.getChildAt(c) is Renderer) shownRows.push(panel.getChildAt(c));
                  }
                  shownRows.sortOn("y",Array.NUMERIC);
                  var props:Array = [];
                  var gaps:Array = [];
                  for(c = 0; c < shownRows.length; c++)
                  {
                     props.push(shownRows[c].data.propId);
                     if(c > 0) gaps.push(Math.round(shownRows[c].y - shownRows[c - 1].y - shownRows[c - 1].getRect(shownRows[c - 1]).height));
                  }
                  expect("Possible modifiers a group at a time, the cards' order within one",props.join(" ") == BY_TYPE.join(" "),props.join(" "));
                  var bounds:Array = [];
                  for(c = 1; c < BY_TYPE.length; c++)
                  {
                     if(GROUP_STARTS.indexOf(BY_TYPE[c]) >= 0) bounds.push(c - 1);
                  }
                  var apart:Boolean = gaps.length == BY_TYPE.length - 1;
                  for(c = 0; c < gaps.length; c++)
                  {
                     apart = apart && (bounds.indexOf(c) >= 0 ? gaps[c] >= 4 : gaps[c] <= 1);
                  }
                  expect("a gap between groups, none within one",apart,gaps.join(" "));
                  trace("MODCARD panel " + size(DisplayObject(panel).getBounds(stage)));
                  trace("MODCARD shot groups");
                  wait = 600;
                  break;
               case 16:
                  window.parent.removeChild(window);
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

      // Item 91 from the reported session, immediately after its donor upgrade.
      // These are the nine rows of its three eligible kinds in the game's RollRows.
      private function checkUpgradeReroll(preview:Object, weights:Array) : void
      {
         var count:int = weights.length;
         var masks:Object = domain.getDefinition("survarium.data.ItemRolls").kinds;
         masks["1821"] = "13 14 18";
         var ids:Array = [1001,1003,1004,1022,1023,1024,1062,1063,1064];
         var values:Array = [3,4,5,15,20,25,-0.1,-0.12,-0.15];
         for(var i:int = 0; i < ids.length; i++)
         {
            var group:int = int(i / 3);
            weights.push({id:ids[i],kind:[13,14,18][group],prop:[6,8,15][group],icon:[0,2,6][group],
               weight:[10000,8000,6400][i % 3],value:String(values[i])});
         }
         preview.take([{place:preview.START,nickname:"S20000005b82f2c5b2000000000"}]);
         var item:Object = {itemId:91,dictId:1821,modifiers:[{id:1001,state:0}]};
         expect("missing native ID cannot draw an upgrade on a reroll",
            preview.reroll(item,0) == null && preview.state(91).seed == 0x82f2c5b2,"cursor");
         var offers:Array = preview.reroll(item,1001);
         expect("upgraded item rerolls into the three server choices and values",offers && offers.length == 3 &&
            offers[0].id == 1024 && offers[0].props[0].prop_value == 25 &&
            offers[1].id == 1062 && offers[1].props[0].prop_value == -0.1 &&
            offers[2].id == 1003 && offers[2].props[0].prop_value == 4,String(offers));
         weights.splice(count);
      }

      // One the item holds, of property `prop` at `value`.
      private static function held(id:int, text:String, prop:int, value:Number) : Object
      {
         var held:Object = modifier(id,text);
         held.props = [{prop_id:prop,prop_value:value}];
         return held;
      }

      // A modification as the exe gives the window one (0x229FD0): its id, icon and line.
      private static function modifier(id:int, text:String) : Object
      {
         return {id:id,icon:0,textValue:text,props:[],state:0};
      }

      private function finish(result:String) : void
      {
         trace("MODCARD RESULT " + result);
      }
   }
}

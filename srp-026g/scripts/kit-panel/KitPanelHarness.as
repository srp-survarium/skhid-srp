package
{
   import flash.display.Bitmap;
   import flash.display.DisplayObject;
   import flash.display.Loader;
   import flash.display.MovieClip;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.UncaughtErrorEvent;
   import flash.net.URLLoader;
   import flash.net.URLRequest;
   import flash.system.ApplicationDomain;
   import flash.system.LoaderContext;
   import flash.system.fscommand;
   import flash.text.TextField;
   import flash.text.TextFormat;

   // The kit screen's panel (docs/notes/kit-panel.md) with the hud movie's own classes, the hud's root's
   // part of it in a stand-in (the root does not run outside the game): the tabs (HUDProfileSelector) and
   // the panel (KitPanel) over them, placed as HUD.as does, the exe's answer given as patch 530 gives it.
   // check.sh gives texts.json: every language's texts by key, and the item names to lay out.
   // - mode "check": each kit has a picture in every filled slot, the courier's artefact alone is marked,
   //   an answer for another kit changes nothing, and in every language every text, any item's name as a
   //   weapon's among them, is inside its box. "KIT PANEL RESULT pass" or "... fail: ...".
   // - mode "picture": the kit `kit` under the mouse in `language`, at the screen's own scale; "old" draws
   //   it with the stock panel (HUDPlayerProfile), of a movie that still shows it. "KIT PANEL shown".
   public class KitPanelHarness extends Sprite
   {
      // {id, name: its dictionary key, category, icon: [row, column] of the lobby's sheet, stack, covers}
      private static const ITEMS:Array = [
         {id:2223,name:"st_kriss_vector_name",category:15,icon:[21,4]},
         {id:3,name:"st_ak74m_name",category:8,icon:[10,2]},
         {id:90,name:"st_winchester1894_name",category:13,icon:[1,1]},
         {id:323,name:"st_ammo_45acp_name",category:20,icon:[9,1],stack:true},
         {id:7,name:"st_ammo_545x39_7n6m_name",category:9,icon:[6,2],stack:true},
         {id:217,name:"st_ammo_545x39_7n10_name",category:9,icon:[17,2],stack:true},
         {id:1808,name:"st_freedom_026_helmet_name",category:1,icon:[5,6],covers:[1]},
         {id:1807,name:"st_freedom_026_suit_name",category:3,icon:[4,6],covers:[3,4]},
         {id:1809,name:"st_freedom_026_gloves_name",category:6,icon:[8,6]},
         {id:1811,name:"st_freedom_026_boots_name",category:7,icon:[9,6]},
         {id:114,name:"st_ren_helmet_2_name",category:1,icon:[18,2]},
         {id:139,name:"st_ren_mask_5_name",category:2,icon:[7,4]},
         {id:48,name:"st_scav_torso_3_name",category:3,icon:[1,1]},
         {id:115,name:"st_ren_back_1_name",category:4,icon:[16,2]},
         {id:59,name:"st_ren_legs_1_name",category:5,icon:[12,2]},
         {id:61,name:"st_ren_gloves_1_name",category:6,icon:[15,2]},
         {id:39,name:"st_scav_boots_3_name",category:7,icon:[5,1]},
         {id:340,name:"st_speed_booster_name",category:10,icon:[13,3],stack:true},
         {id:65,name:"st_base_painkiller_name",category:10,icon:[10,1],stack:true},
         {id:66,name:"st_base_bandages_name",category:10,icon:[2,2],stack:true},
         {id:5,name:"st_rgd5_name",category:24,icon:[13,1],stack:true},
         {id:760,name:"st_artefact_coil_name",category:12,icon:[18,1],stack:true},
         {id:759,name:"st_artefact_rattle_name",category:12,icon:[21,1],stack:true}
      ];

      // Each kit as the game gives it ([slot, item, count], its counts the stock ones: the skills'
      // alone), what patch 530 answers (pockets, containers, own, artefacts), and the pictures and the
      // courier's marks its panel has: a piece that covers other slots is in each of them.
      private static const KITS:Array = [
         {name:"exoskeleton",items:[[7,2223],[8,323,180],[0,1808],[2,1807],[5,1809],[6,1811],[13,340,1],[14,65,3]],
          item_slots:2,artifact_slots:0,answer:[2,1,0],pictures:11,courier:0},
         {name:"two guns",items:[[7,3],[8,7,120],[9,217,60],[10,90],[11,323,40],[0,114],[1,139],[2,48],[3,115],[4,59],[5,61],[6,39],
          [13,66,2],[14,5,2]],item_slots:1,artifact_slots:0,answer:[3,3,1,760,759],pictures:16,courier:1},
         {name:"bare",items:[],item_slots:1,artifact_slots:0,answer:[1,0,0],pictures:0,courier:0}
      ];

      private static const TAB:Number = 187;

      private var loader:Loader = new Loader();

      private var texts:Object;

      private var panel:Object;

      private var descriptor:Object;

      private var kits:Array;

      private var failures:Array = [];

      private function get params() : Object
      {
         return loaderInfo.parameters;
      }

      public function KitPanelHarness()
      {
         super();
         var file:URLLoader = new URLLoader();
         file.addEventListener(Event.COMPLETE,function(e:Event):void
         {
            texts = JSON.parse(file.data);
            loader.contentLoaderInfo.addEventListener(Event.INIT,start);
            loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(error:UncaughtErrorEvent):void
            {
               error.preventDefault();
            });
            loader.load(new URLRequest("hud.swf"),new LoaderContext(false,new ApplicationDomain()));
         });
         file.load(new URLRequest("texts.json"));
      }

      private function type(name:String) : Class
      {
         return loader.contentLoaderInfo.applicationDomain.getDefinition(name) as Class;
      }

      private function start(e:Event) : void
      {
         try
         {
            this.setUp();
         }
         catch(error:Error)
         {
            trace("KIT PANEL RESULT fail: " + error + " " + error.getStackTrace());
            fscommand("quit");
         }
      }

      private function setUp() : void
      {
         var items:Object = new (type("survarium.item.ItemFactory"))();
         this.descriptor = new (type("survarium.data.ItemDescriptor"))("InventoryItems");
         items.registerItemDescriptor(this.descriptor);
         if(this.params.mode == "picture")
         {
            this.speak(this.params.language);
            this.picture(items);
            return;
         }
         this.panel = new (type("survarium.player.KitPanel"))(items);
         this.panel.call = this.answer;
         addChild(DisplayObject(this.panel));
         for(var language:String in this.texts)
         {
            this.speak(language);
            this.checkKits(language);
            this.checkNames(language);
         }
         trace("KIT PANEL RESULT " + (this.failures.length ? "fail: " + this.failures.slice(0,20).join("; ") : "pass"));
         fscommand("quit");
      }

      private function text(language:String, key:String) : String
      {
         return this.texts[language].texts[key];
      }

      private function speak(language:String) : void
      {
         Object(type("survarium.data.LocalizationData")).setData(this.texts[language].texts);
         this.kits = KITS.map(function(kit:Object, i:int, all:Array):Object
         {
            return {name:kit.name,level:15,state:0,enabled:true,item_slots:kit.item_slots,artifact_slots:kit.artifact_slots,
               items:kit.items.map(function(item:Array, j:int, of:Array):Object
               {
                  return {slotId:item[0],dictId:item[1],condition_or_stack:item.length > 2 ? item[2] : 100,enabled:true};
               })};
         });
         this.describe(language);
      }

      private function describe(language:String, weapon:String = null) : void
      {
         this.descriptor.setItemsDictionary(ITEMS.map(function(item:Object, i:int, all:Array):Object
         {
            return {dictId:item.id,name:weapon && item.id == 2223 ? weapon : text(language,item.name),category:item.category,
               icon_row:item.icon[0],icon_column:item.icon[1],is_stack:Boolean(item.stack),additional_slots:item.covers};
         }));
      }

      // srp_kit_preview(kit), answered as root.srp_kit_preview is.
      private function answer(method:String, kit:String) : void
      {
         var given:Array = KITS[int(kit)].answer.concat();
         while(given.length < 9)
         {
            given.push(0);
         }
         this.panel.preview(int(kit),given[0],given[1],given[2],given.slice(3));
      }

      private function picture(items:Object) : void
      {
         var old:Boolean = this.params.old == "1";
         var root:Sprite = new Sprite();
         root.scaleX = root.scaleY = stage.stageWidth / 1920;
         addChild(root);
         var tabs:MovieClip = new (type("HUDProfileSelector"))();
         tabs.x = int(1920 - 594) / 2;
         tabs.y = int(stage.stageHeight / root.scaleX - 120);
         root.addChild(tabs);
         tabs.profileSelector.local = false;
         // Ruffle: the selector's own setting of it, in its constructor, finds no class (blackout-kits)
         tabs.profileSelector.tabPage.itemRendererName = "SrvPlayerProfileTabHUD";
         tabs.profileSelector.setupProfiles(this.kits);
         var kit:int = int(this.params.kit);
         if(old)
         {
            var stock:MovieClip = new (type("HUDPlayerProfile"))();
            stock.registerInventory(items);
            stock.x = tabs.profileSelector.x + kit * TAB;
            stock.y = -258;
            tabs.addChild(stock);
            stock.fillProfileItems(this.kits[kit]);
         }
         else
         {
            this.panel = new (type("survarium.player.KitPanel"))(items);
            this.panel.call = this.answer;
            this.panel.x = tabs.profileSelector.x + (this.kits.length * TAB - type("survarium.player.KitPanel").WIDTH) / 2;
            this.panel.y = 4 - type("survarium.player.KitPanel").HEIGHT;
            tabs.addChild(DisplayObject(this.panel));
            this.panel.show(kit,this.kits[kit]);
         }
         var frames:int = 0;
         addEventListener(Event.ENTER_FRAME,function(e:Event):void
         {
            if(++frames == 20)
            {
               trace("KIT PANEL shown");
            }
         });
      }

      // The panel's boxes hold what the kit does.
      private function checkKits(language:String) : void
      {
         for(var i:int = 0; i < this.kits.length; i++)
         {
            this.panel.show(i,this.kits[i]);
            this.panel.preview((i + 1) % 3,6,6,6,[760,760,760,760,760,760]);
            var pictures:int = 0;
            var frames:int = 0;
            var courier:int = 0;
            var kit:Object = KITS[i];
            var where:String = language + ", kit " + kit.name;
            for(var at:int = 0; at < this.panel.numChildren; at++)
            {
               var child:DisplayObject = this.panel.getChildAt(at);
               if(child is Bitmap)
               {
                  pictures++;
               }
               else if(child is Shape)
               {
                  frames++;
                  if(child.x <= 0 || child.y <= 0 || Math.abs(child.getRect(child).x) > 1 || Math.abs(child.getRect(child).y) > 1)
                  {
                     this.failures.push(where + ": slot border drawn away from its own origin");
                  }
               }
               else if(child is TextField)
               {
                  var field:TextField = TextField(child);
                  var format:TextFormat = field.getTextFormat();
                  if(!field.embedFonts || format.font != "Open Sans Condensed" || !format.bold || format.italic)
                  {
                     this.failures.push(where + ": expected embedded Open Sans Condensed Bold for " + field.text);
                  }
                  if(field.text == text(language,"st_srp_hud_courier"))
                  {
                     courier++;
                  }
               }
            }
            // Two weapons, eight ammunition slots, seven clothes, then the actual pockets and containers.
            if(frames != 2 + 8 + 7 + kit.answer[0] + kit.answer[1])
            {
               this.failures.push(where + ": " + frames + " separate slot borders");
            }
            if(pictures != kit.pictures || courier != kit.courier)
            {
               this.failures.push(where + ": " + pictures + " icons, " + courier + " by courier");
            }
            this.checkTexts(where);
         }
      }

      private function checkNames(language:String) : void
      {
         for each(var name:String in this.texts[language].names)
         {
            this.describe(language,name);
            this.panel.show(0,this.kits[0]);
            this.checkTexts(language + ", " + name);
         }
         this.describe(language);
      }

      private function checkTexts(where:String) : void
      {
         for(var at:int = 0; at < this.panel.numChildren; at++)
         {
            var field:TextField = this.panel.getChildAt(at) as TextField;
            if(field && (field.textWidth > field.width - 2 || field.y < 0 || field.y + field.textHeight > this.panel.height
               || field.textHeight > 76 || field.text.indexOf("#") == 0 || field.text == "null"))
            {
               this.failures.push(where + ": \"" + field.text + "\" " + int(field.textWidth) + "x" + int(field.textHeight));
            }
            // a line that ends inside a word: the text did not shrink to its box
            for(var line:int = 1; field && line < field.numLines; line++)
            {
               if(" -".indexOf(field.text.charAt(field.getLineOffset(line) - 1)) < 0)
               {
                  this.failures.push(where + ": \"" + field.text + "\" broken inside a word");
               }
            }
         }
      }
   }
}

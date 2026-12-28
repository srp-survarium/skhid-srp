package
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.Loader;
   import flash.display.Sprite;
   import flash.display.Stage;
   import flash.display.StageAlign;
   import flash.display.StageScaleMode;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.events.UncaughtErrorEvent;
   import flash.geom.Point;
   import flash.geom.Rectangle;
   import flash.net.URLRequest;
   import flash.system.ApplicationDomain;
   import flash.system.LoaderContext;
   import flash.text.TextField;
   import flash.utils.getQualifiedClassName;

   // The results screen of a mission's match, with a report as the game gives it (docs/notes/mission_report.md).
   // `shot=<case>` (with `language=<dictionary>`) leaves that case on the stage for a picture instead of
   // running the checks.
   public class MissionResultsHarness extends Sprite
   {
      private static const SCALE:Number = 1.35;

      // The words that the game gives in the player's language: the mission's as its server would send them, and an
      // item's name as the game's item data has it. In the languages the pictures are drawn in.
      private static const MISSION_WORDS:Object = {
         english:{silver:"Silver",courier:"The Courier",city:"Dead City",scout:"Find the baker",camp:"Get into Bram's barn",
            walk:"Walk Otto to the bakery",hold:"Hold the bakery",died:"Otto slid on the way.",
            tunnels:"Go through the tunnels",square:"Take the square",wounded:"Free the trapped baker",
            late:"The miller got no bread at the bakery"},
         ukrainian:{silver:"Срібло",courier:"Кур'єр",city:"Мертве місто",scout:"Знайти підмайстра",camp:"Проникнути до комори Брама",
            walk:"Провести Максима до садиби",hold:"Утримати садибу",died:"Максим відстав дорогою.",
            tunnels:"Пройти тунелями",square:"Захопити площу",wounded:"Звільнити замкненого підмайстра",
            late:"Коваль не дочекався сніданку біля садиби"},
         russian:{silver:"Серебро",courier:"Курьер",city:"Мёртвый город",scout:"Найти огородника",camp:"Проникнуть в погреб Брама",
            walk:"Провести Максима до пасеки",hold:"Удержать усадьбу",died:"Максим уснул по дороге.",
            tunnels:"Пройти по туннелям",square:"Захватить площадь",wounded:"Освободить пленного огородника",
            late:"Кузнец не дождался молока у старой пасеки"},
         german:{silver:"Silber",courier:"Der Kurier",city:"Tote Stadt",scout:"Den Bäcker finden",camp:"In Brams Küche eindringen",
            walk:"Otto zur Kammer bringen",hold:"Die Kammer halten",died:"Otto ruhte unterwegs.",
            tunnels:"Durch die Tunnel gehen",square:"Den Platz einnehmen",wounded:"Den gefesselten Bäcker befreien",
            late:"Der Müller bekam an der Kammer keine Suppe"}
      };
      // A first mission's length in the three languages most played: five tasks of its own, five optional, and
      // the reason of the one that lost it. The other languages lay the English names.
      private static const FULL_WORDS:Object = {
         english:{own:["Find the guide","Talk to the guide","Get into the old depot","Walk the guide to the tower",
            "Hold the tower"],extra:["Cut the camp's wire","Pass the lookout unnoticed","Keep the mast whole",
            "Free the prisoner","Find the surveyor's maps"],died:"The guide is dead"},
         ukrainian:{own:["Знайти провідника","Поговорити з провідником","Проникнути до старого депо",
            "Провести провідника до вежі","Утримати вежу"],extra:["Перерізати дріт табору",
            "Пройти повз дозорця непомітно","Зберегти щоглу цілою","Звільнити полоненого",
            "Знайти карти землеміра"],died:"Провідник загинув"},
         russian:{own:["Найти проводника","Поговорить с проводником","Проникнуть в старое депо",
            "Провести проводника к вышке","Удержать вышку"],extra:["Перерезать провод лагеря",
            "Пройти мимо дозорного незаметно","Сохранить мачту целой","Освободить пленного",
            "Найти карты землемера"],died:"Проводник погиб"}
      };
      // Names of two lines and more in the column, for the lists too long for it: the mission's own and optional.
      private static const LONG_WORDS:Object = {
         english:{own:"Carry the medicine over the old river bridge",extra:"Take the watchman on the water tower unnoticed",
            why:"The camp heard you"},
         ukrainian:{own:"Перенести ліки через старий міст над річкою",extra:"Непомітно зняти вартового на водонапірній вежі",
            why:"Табір вас почув"},
         russian:{own:"Перенести лекарства через старый мост над рекой",extra:"Незаметно снять часового на водонапорной башне",
            why:"Лагерь вас услышал"}
      };
      // The maps' rows the content build makes of the game data (movie.json derived): a check's build has none.
      // Level 1 by day and level 4 by day, their loading pictures (tables/survarium/rooms/LoadingPictures.tsv).
      private static const MAPS:Array = [{level:1,weather:1,name:"st_level_01_name",loading:0},
         {level:4,weather:1,name:"st_level_04_name",loading:5}];

      private var loader:Loader = new Loader();
      private var domain:ApplicationDomain;
      private var screen:*;
      private var hold:Sprite;
      private var frames:int = 0;
      private var report:Object;
      private var asked:Array = [];
      private var failed:int = 0;
      private var words:Object = MISSION_WORDS.english;
      private var language:String = "english";
      private var full:Object = FULL_WORDS.english;
      private var game:Object;
      // The map the drawn cases play on, by its folder.
      private var map:String = "level_01";

      public function MissionResultsHarness()
      {
         stage.align = StageAlign.TOP_LEFT;
         stage.scaleMode = StageScaleMode.NO_SCALE;
         loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent) : void
         {
            trace("MISSIONRESULTS uncaught " + e.error);
            e.preventDefault();
         });
         loader.contentLoaderInfo.addEventListener(Event.INIT,function(e:Event) : void
         {
            domain = loader.contentLoaderInfo.applicationDomain;
         });
         loader.load(new URLRequest("lobby_menu.swf"),new LoaderContext(false,new ApplicationDomain()));
         addEventListener(Event.ENTER_FRAME,this.tick);
      }

      private function tick(e:Event) : void
      {
         if(domain == null)
         {
            return;
         }
         frames++;
         try
         {
            if(frames == 1)
            {
               this.make();
            }
            else if(frames == 20)
            {
               var shot:String = loaderInfo.parameters.shot;
               if(shot != null)
               {
                  if(loaderInfo.parameters.map != null)
                  {
                     map = loaderInfo.parameters.map;
                  }
                  this.draw(shot);
                  if(this.scroll() != null)
                  {
                     this.sliceTrack();
                  }
                  trace("MISSIONRESULTS SHOT " + shot);
               }
               else
               {
                  this.check();
                  trace("MISSIONRESULTS RESULT " + (failed == 0 ? "pass" : "fail " + failed));
               }
            }
         }
         catch(error:Error)
         {
            trace("MISSIONRESULTS RESULT fail " + error + error.getStackTrace());
         }
      }

      private function create(name:String) : *
      {
         return new (domain.getDefinition(name) as Class)();
      }

      // The screen takes a language's words: the movie's own and the game's from its dictionaries, the mission's
      // from the table.
      private function speak(language:String) : void
      {
         this.language = language;
         words = MISSION_WORDS[language] != null ? MISSION_WORDS[language] : MISSION_WORDS.english;
         full = FULL_WORDS[language] != null ? FULL_WORDS[language] : FULL_WORDS.english;
         game = GameText.DATA[language];
         var data:Object = {};
         var texts:Object = HarnessText.DATA[language];
         for(var key:String in texts)
         {
            data[key] = texts[key];
         }
         for(key in game)
         {
            data[key] = game[key];
         }
         Object(domain.getDefinition("survarium.data.LocalizationData")).setData(data);
      }

      private function make() : void
      {
         var rows:Array = domain.getDefinition("survarium.rooms.Maps").maps;
         for each(var row:Object in MAPS)
         {
            rows.push(row);
         }
         var external:Object = domain.getDefinition("HarnessExternal");
         external.answer = this.answer;
         var icons:Class = domain.getDefinition("survarium.data.IconContainer") as Class;
         new icons("weapons",171,83,this.create("LobbyMenu_WeaponIcons"),true,0,0,8,false);
         new icons("vouchers",171,83,this.create("LobbyMenu_VoucherIcons"),true,0,0,8,false);
         Object(domain.getDefinition("MainScene")).layout = this.create("scaleform.clik.layout.Layout");
         Object(domain.getDefinition("survarium.controls.PlayerInfo")).nickname = "Olen";
         this.speak(loaderInfo.parameters.language != null ? loaderInfo.parameters.language : "english");
         screen = this.create("SrvVictoryScreenReskin");
         // as the lobby does (LobbyMenu): prepare() hides it
         screen.registerHintRenderer(this.create("InventoryItemHint"));
         hold = new Sprite();
         hold.x = (1920 - 1199 * SCALE) / 2;
         hold.y = 40;
         addChild(hold);
         hold.addChild(screen);
         screen.scaleX = screen.scaleY = SCALE;
      }

      private function answer(name:String, args:Array) : *
      {
         if(name != "srp_mission_report")
         {
            return null;
         }
         asked.push(args[0]);
         if(report != null)
         {
            screen.mission.head(report.head);
            for each(var task:Array in report.tasks)
            {
               screen.mission.task(task);
            }
            for each(var item:Array in report.items)
            {
               this.expect("the screen takes a stash's item",screen.mission.stash(this.item(item)));
            }
         }
         return null;
      }

      // An item as the lobby makes it: {name, icons, cell, stack, value}.
      private function item(given:Array) : *
      {
         var made:* = this.create("survarium.data.ItemData");
         var icons:Object = domain.getDefinition("survarium.data.IconContainer");
         made.name = given[0];
         made.icon = icons.getInstance(given[1]).getIcon(given[2]);
         made.dragIcon = made.icon.clone();
         made.messIcon = made.icon.clone();
         made.isStack = given[3];
         made.value = given[4];
         return made;
      }

      // The box's slot covers, the closed found stashes, from the left.
      // Three found stashes of unlike shapes: a long gun, a pistol, a stack that is no gun.
      private function mixedFound() : Object
      {
         var page:Object = this.allFound();
         page.items = [["AKS-74","weapons",1,false,1000000],["PM","weapons",16,false,1000000],
            [words.silver,"vouchers",5,true,8000]];
         return page;
      }

      private function covers() : Array
      {
         var out:Array = [];
         for(var i:int = 0; i < screen.mission.numChildren; i++)
         {
            var box:DisplayObjectContainer = screen.mission.getChildAt(i) as DisplayObjectContainer;
            for(var j:int = 0; box != null && getQualifiedClassName(box).indexOf("StashBox") >= 0 && j < box.numChildren; j++)
            {
               var child:Sprite = box.getChildAt(j) as Sprite;
               if(child != null && child.buttonMode && getQualifiedClassName(child) == "flash.display::Sprite") out.push(child);
            }
         }
         return out;
      }

      private static function press(control:Sprite) : void
      {
         control.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN,true));
      }

      private function results(won:Boolean, mode:int = 200) : void
      {
         var list:Array = [];
         var lines:Array = [[game.st_statistics_score_kills,14,2520,1890,4],[game.st_statistics_score_help,5,450,340,1],
            [game.st_statistics_score_game_events,1,1200,900,2]];
         for each(var line:Array in lines)
         {
            list.push({name:line[0],profile_name:"Olen",profile_play_time:"900",amount:line[1],money:line[2],experience:line[3],reputation:line[4]});
         }
         var rows:Array = [{id:100,name:"Marta",score:240,kills:17,deaths:2,rank:21,team:1},
            {id:101,name:"Olen",score:210,kills:14,deaths:1,rank:34,team:1,color:0xF1E545},
            {id:102,name:"Rook",score:90,kills:6,deaths:3,rank:12,team:1}];
         // as the game shows its results: cleared first (LobbyMenu.openResults)
         screen.prepare();
         screen.setData({map_name:"Rudnya",match_id:4242,match_result:won ? 5 : 0,game_mode:mode,team1_score:0,team2_score:0,team1_param:0,
            team2_param:0,team_1_players_count:0,team_2_players_count:0,score_components:list,statistics_rating:{},
            statistics_exp:{match_exp:33},statistics_money:won ? {match_money:6070,quest_money:40000} : {match_money:4170},
            statistics_reputation:{faction_id:1,quest_rep:0},allow_drop_card:false,players:rows});
      }

      private static function task(state:int, flags:int, title:String, why:int = 0, said:String = "") : Array
      {
         return [String(state),String(flags),"0","0",title,String(why),said];
      }

      // The approved won page.
      private function won() : Object
      {
         return {head:[words.courier,map,"1","0","","872","1","2","2","3"],
            tasks:[task(1,0,words.scout),task(1,0,words.camp),task(1,0,words.walk),task(1,0,words.hold)],
            items:[["AKS-74U","weapons",28,false,1000000],[words.silver,"vouchers",5,true,8000]]};
      }

      // A won mission whose three stashes were all found, each giving a whole item as a drop card's roll does.
      private function allFound() : Object
      {
         var page:Object = this.won();
         page.head[8] = "3";
         page.items = [["AKS-74U","weapons",28,false,1000000],["AKS-74","weapons",1,false,1000000],
            ["MP-133","weapons",12,false,1000000]];
         return page;
      }

      // The approved lost page.
      private function lost() : Object
      {
         return {head:[words.courier,map,"1","4",words.died,"1060","2","2","1","3"],
            tasks:[task(1,0,words.scout),task(1,0,words.camp),task(0,2,words.walk),task(0,0,words.hold)]};
      }

      // A player who left before the verdict: the tasks as they stood, no reason.
      private function left() : Object
      {
         return {head:[words.courier,map,"1","0","","412","0","2","0","3"],
            tasks:[task(1,0,words.scout),task(0,0,words.camp),task(0,0,words.walk),task(0,0,words.hold)]};
      }

      // Sixteen tasks, more than the column holds: fourteen of the mission's own done, two optional.
      private function many() : Object
      {
         var tasks:Array = [task(0,1,words.wounded)];
         for each(var title:String in ["Find the camp","Cross the bridge","Cut the wire","Silence the radio","Free the dog",
            "Find the well","Open the gate","Errand 1","Errand 2","Errand 3","Errand 4","Errand 5",words.tunnels,words.square])
         {
            tasks.push(task(1,0,title));
         }
         tasks[0] = ["0","1","3","5",words.wounded,"0",""];
         tasks.push(task(1,1,words.hold));
         return {head:[words.city,map,"1","0","","872","1","2","3","5"],tasks:tasks};
      }

      // A first mission's eleven rows, the optional tasks sent among the others: `states` the optional ones'.
      private function mission(states:Array, lost:Boolean) : Object
      {
         var tasks:Array = [];
         for(var i:int = 0; i < 5; i++)
         {
            var dies:Boolean = lost && i == 3;
            tasks.push(task(!lost || i < 3 ? 1 : 0,dies ? 2 : 0,full.own[i],dies ? 4 : 0,dies ? full.died : ""));
            tasks.push(task(states[i],1,full.extra[i],states[i] == 2 ? 4 : 0,states[i] == 2 ? "Too late" : ""));
         }
         return {head:[words.courier,map,"1",lost ? "4" : "0","","872","1","2","3","3"],tasks:tasks,
            items:[["AKS-74U","weapons",28,false,1000000],["AKS-74","weapons",1,false,1000000],
               ["MP-133","weapons",12,false,1000000]]};
      }

      // Won with every optional task done.
      private function fullWon() : Object
      {
         return this.mission([1,1,1,1,1],false);
      }

      // Won with two optional tasks lost and two never reached.
      private function fullMixed() : Object
      {
         return this.mission([2,0,1,2,0],false);
      }

      // Lost by a character's death.
      private function fullLost() : Object
      {
         return this.mission([1,1,0,0,0],true);
      }

      // Too long whatever is folded: the lost task stands last but one of the mission's own.
      private function long() : Object
      {
         var tasks:Array = [task(1,0,words.scout),task(1,0,words.camp)];
         for(var i:int = 1; i <= 10; i++)
         {
            tasks.push(task(2,1,words.wounded + " " + i,4,"He left before you came"));
         }
         tasks.push(task(1,0,words.tunnels));
         tasks.push(task(1,0,words.square));
         tasks.push(task(2,2,words.walk,3,"Otto"));
         tasks.push(task(0,0,words.hold));
         return {head:[words.courier,map,"2","0","","3725","0","0","0","0"],tasks:tasks};
      }

      // Lost with no task that lost it (a stage with no goal): the reason under the list, two rows of it.
      private function under() : Object
      {
         return {head:[words.courier,map,"1","4",words.late,"1060","2","2","1","3"],
            tasks:[task(1,0,words.scout),task(1,0,words.camp),task(0,0,words.walk),task(0,0,words.hold)]};
      }

      // The same with more tasks than fit: "and N more" and the reason.
      private function underMany() : Object
      {
         var tasks:Array = [task(1,0,words.scout)];
         for(var i:int = 1; i <= 7; i++)
         {
            tasks.push(task(0,i % 2,i % 2 == 0 ? words.walk : words.wounded));
         }
         return {head:[words.courier,map,"1","4",words.late,"1060","2","2","1","3"],tasks:tasks};
      }

      // An optional task that counts, with a word too wide for the room beside its label (in Russian).
      private function label() : Object
      {
         return {head:[words.courier,map,"1","0","","1060","0","2","0","0"],
            tasks:[["0","1","3","5","Включить радиостанцию","0",""]]};
      }

      // A stage's goal ticked before the mission was lost on it, among many done tasks.
      private function doneLost() : Object
      {
         var tasks:Array = [];
         for(var i:int = 1; i <= 8; i++)
         {
            tasks.push(task(1,0,"Errand " + i));
         }
         tasks.splice(1,0,task(1,2,words.walk,4,words.died));
         return {head:[words.courier,map,"1","0","","1060","2","2","0","0"],tasks:tasks};
      }

      // Each opened slot has its picture, wholly inside its round (74 across) and in its middle: the rounds'
      // middles stand 126 apart from (259, 605) (StashBox).
      private function expectPictures(what:String) : void
      {
         var found:Array = [];
         this.pictures(screen.mission,found);
         var wrong:Array = [];
         for(var i:int = 0; i < found.length; i++)
         {
            // where the picture's own pixels are drawn, read back from the sheet (Ruffle gives them)
            var bitmap:Bitmap = Sprite(found[i]).getChildAt(0) as Bitmap;
            var seen:Rectangle = seenPixels(bitmap.bitmapData);
            var drawn:Rectangle = new Rectangle(bitmap.x + seen.x * bitmap.scaleX,bitmap.y + seen.y * bitmap.scaleY,
               seen.width * bitmap.scaleX,seen.height * bitmap.scaleY);
            if(Math.abs(drawn.x + drawn.width / 2 - 259 - i * 126) > 1 || Math.abs(drawn.y + drawn.height / 2 - 605) > 1
               || Math.sqrt(drawn.width * drawn.width + drawn.height * drawn.height) > 74)
            {
               wrong.push(drawn.toString());
            }
         }
         this.expect(what + ": three pictures, each in the middle of its round and inside it" +
            (wrong.length > 0 ? ": " + wrong.join("; ") : ""),found.length == 3 && wrong.length == 0);
      }

      // The box of the pixels of a cell that are more than a shadow's edge.
      private static function seenPixels(cell:BitmapData) : Rectangle
      {
         var box:Rectangle = null;
         for(var x:int = 0; x < cell.width; x++)
         {
            for(var y:int = 0; y < cell.height; y++)
            {
               if(cell.getPixel32(x,y) >>> 24 > 40)
               {
                  var pixel:Rectangle = new Rectangle(x,y,1,1);
                  box = box == null ? pixel : box.union(pixel);
               }
            }
         }
         return box;
      }

      private function pictures(box:DisplayObjectContainer, out:Array) : void
      {
         for(var i:int = 0; i < box.numChildren; i++)
         {
            var child:DisplayObject = box.getChildAt(i);
            if(child.name == "stashPicture")
            {
               out.push(child);
            }
            else if(child is DisplayObjectContainer)
            {
               this.pictures(DisplayObjectContainer(child),out);
            }
         }
      }

      // `count` tasks with long names, the most a report has being 32, and the stashes: the mission's own first,
      // the last but one of them lost the mission, then the optional ones, every second one lost with a reason.
      private function tall(count:int) : Object
      {
         var long:Object = LONG_WORDS[language] != null ? LONG_WORDS[language] : LONG_WORDS.english;
         var tasks:Array = [];
         var own:int = count - int(count / 3);
         for(var i:int = 1; i <= own; i++)
         {
            var dies:Boolean = i == own - 1;
            tasks.push(task(i < own - 1 ? 1 : 0,dies ? 2 : 0,i + ". " + long.own,dies ? 4 : 0,dies ? full.died : ""));
         }
         for(i = own + 1; i <= count; i++)
         {
            tasks.push(task(i % 2 == 0 ? 2 : 1,1,i + ". " + long.extra,i % 2 == 0 ? 4 : 0,i % 2 == 0 ? long.why : ""));
         }
         return {head:[words.courier,map,"1","4",full.died,"1060","2","2","1","3"],tasks:tasks};
      }

      // The list that scrolls, null where the column holds it whole.
      private function scroll() : Sprite
      {
         for(var i:int = 0; i < screen.mission.numChildren; i++)
         {
            var child:Sprite = screen.mission.getChildAt(i) as Sprite;
            if(child != null && getQualifiedClassName(child) == "survarium.controls::MissionScroll") return child;
         }
         return null;
      }

      private function bar() : *
      {
         var list:Sprite = this.scroll();
         return list.getChildAt(list.numChildren - 1);
      }

      // For a picture: the track as the game's engine draws it. Its art has a scaling grid (2 px ends, the middle
      // stretched), which Ruffle does not apply to a bitmap fill: it stretches the ends with the rest.
      private function sliceTrack() : void
      {
         var bar:* = this.bar();
         var track:* = bar.track;
         var Art:Class = track.constructor as Class;
         var art:BitmapData = new BitmapData(8,6,true,0);
         art.draw(new Art());
         var from:Array = [[0,2,6,8],[0,2,4,6]];
         var to:Array = [[0,2,6,8],[0,2,bar.height - 2,bar.height]];
         var whole:Sprite = new Sprite();
         for(var i:int = 0; i < 3; i++)
         {
            for(var j:int = 0; j < 3; j++)
            {
               var part:BitmapData = new BitmapData(from[0][i + 1] - from[0][i],from[1][j + 1] - from[1][j],true,0);
               part.copyPixels(art,new Rectangle(from[0][i],from[1][j],part.width,part.height),new Point());
               var cell:Bitmap = new Bitmap(part);
               cell.x = to[0][i];
               cell.y = to[1][j];
               cell.height = to[1][j + 1] - to[1][j];
               whole.addChild(cell);
            }
         }
         whole.x = track.x;
         whole.y = track.y;
         track.getChildAt(0).visible = false;
         bar.addChildAt(whole,bar.getChildIndex(track) + 1);
      }

      private function wheel(delta:int) : void
      {
         this.scroll().dispatchEvent(new MouseEvent(MouseEvent.MOUSE_WHEEL,true,false,0,0,null,false,false,false,false,delta));
      }

      // The bar's last place: the wheel turned down until it moves no more.
      private function end() : int
      {
         var bar:* = this.bar();
         for(var i:int = 0; i < 40; i++)
         {
            this.wheel(-1);
         }
         return bar.position;
      }

      private function draw(name:String) : void
      {
         var cases:Object = {fullwon:this.fullWon,fullmixed:this.fullMixed,fulllost:this.fullLost,won:this.won,lost:this.lost,more:this.many,long:this.long,under:this.under,
             undermany:this.underMany,donelost:this.doneLost,label:this.label,all:this.allFound,left:this.left,
             mixed:this.mixedFound,sixteen:function() : Object { return tall(16); },
             sixteenend:function() : Object { return tall(16); }};
          // the won page, or the one with all found, with its found stashes opened
          var opened:Boolean = name == "opened" || name == "allopened" || name == "mixed";
          name = name == "opened" ? "won" : name == "allopened" ? "all" : name;
          report = cases[name] != null ? cases[name]() : null;
          // `team`: a match of teams that no side won, the game's own screen
          this.results(name == "won" || name == "more" || name == "all" || name == "mixed" || name == "fullwon"
             || name == "fullmixed",name == "team" ? 4 : 200);
         if(name == "sixteenend")
         {
            this.bar().position = this.end();
         }
         if(opened)
         {
            for each(var cover:Sprite in this.covers())
            {
               press(cover);
            }
         }
      }

      private function fields(box:DisplayObjectContainer, out:Array) : Array
      {
         for(var i:int = 0; i < box.numChildren; i++)
         {
            var child:DisplayObject = box.getChildAt(i);
            if(!child.visible && !(child is TextField) || getQualifiedClassName(child) == "SrvScrollBarSkinned")
            {
               continue;
            }
            if(child is TextField)
            {
               out.push(child);
            }
            // a stash's slot and its magnifier are the game's own parts, their texts not the page's
            else if(child is DisplayObjectContainer && getQualifiedClassName(child) != "vs_fla::drop_11"
               && getQualifiedClassName(child) != "SearchIconButton")
            {
               this.fields(DisplayObjectContainer(child),out);
            }
         }
         return out;
      }

      private function texts() : Array
      {
         return this.fields(screen.mission,[]).map(function(f:TextField, i:int, all:Array) : String
         {
            return f.text;
         });
      }

      // Whether the line about the inventory shows.
      private function shownAll() : Boolean
      {
         return this.fields(screen.mission,[]).some(function(f:TextField, i:int, all:Array) : Boolean
         {
            return f.visible && f.text == "Everything is in your inventory";
         });
      }

      private function expect(what:String, ok:Boolean) : void
      {
         failed += ok ? 0 : 1;
         trace("MISSIONRESULTS " + (ok ? "ok   " : "FAIL ") + what);
      }

      // The column's words hold `wanted`, in this order.
      private function expectWords(what:String, wanted:Array) : void
      {
         var have:Array = this.texts();
         var at:int = 0;
         for each(var word:String in have)
         {
            if(at < wanted.length && word == wanted[at])
            {
               at++;
            }
         }
         this.expect(what + (at == wanted.length ? "" : ": no \"" + wanted[at] + "\" in " + have.join(" | ")),at == wanted.length);
      }

      // A first mission's page in the three languages: every task named, the optional ones after the mission's
      // own with their word, and nothing left out or told together; the time under the players' list.
      private function expectFull() : void
      {
         for each(var language:String in ["english","ukrainian","russian"])
         {
            this.speak(language);
            var optional:String = HarnessText.DATA[language].st_srp_results_optional;
            var stashes:String = HarnessText.DATA[language].st_srp_results_stashes;
            for each(var name:String in ["fullwon","fullmixed","fulllost"])
            {
               this.draw(name);
               var wanted:Array = full.own.concat();
               if(name == "fulllost")
               {
                  wanted.splice(4,0,full.died);
               }
               for each(var title:String in full.extra)
               {
                  wanted.push(optional,title);
               }
               wanted.push("3 / 3",stashes);
               this.expectWords(language + " " + name + ": all eleven rows in their order",wanted);
               this.expect(language + " " + name + " fits without scrolling",this.scroll() == null);
               this.expect(language + " " + name + " is whole: " + this.faults().join("; "),this.faults().length == 0);
            }
         }
         this.speak("english");
         this.draw("fullwon");
         // a CLIK list makes its rows on the next frame: made now
         screen.players_list.team1list.validateNow();
         var last:DisplayObject = screen.players_list.team1list.getRendererAt(2);
         var time:TextField = null;
         for each(var field:TextField in this.fields(screen.mission,[]))
         {
            if(field.text == "Time")
            {
               time = field;
            }
         }
         this.expect("the time stands under the third player, the most a mission has",last != null && time != null
            && time.getBounds(screen).y > last.getBounds(screen).bottom && time.getBounds(screen).right < 300);
      }

      // Where a field's letters stand.
      private static function ink(f:TextField) : Rectangle
      {
         var align:String = f.defaultTextFormat.align;
         var left:Number = align == "right" ? f.x + f.width - f.textWidth :
            align == "center" ? f.x + (f.width - f.textWidth) / 2 : f.x;
         var top:Number = f.y + 2;
         for(var box:DisplayObject = f.parent; box != null && !(box is Stage); box = box.parent)
         {
            // a row's box, in the list that MissionScroll holds
            if(box.parent.parent != null && getQualifiedClassName(box.parent.parent) == "survarium.controls::MissionScroll") top += box.y;
         }
         return new Rectangle(left,top,f.textWidth,f.textHeight);
      }

      // No word cut in two, nothing past its box, no two texts over each other; says nothing when all is well.
      private function faults() : Array
      {
         var out:Array = [];
         var all:Array = this.fields(screen.mission,[]);
         for(var i:int = 0; i < all.length; i++)
         {
            var f:TextField = all[i];
            if(f.text == "")
            {
               continue;
            }
            if(f.wordWrap)
            {
               var probe:TextField = new TextField();
               probe.embedFonts = true;
               probe.defaultTextFormat = f.defaultTextFormat;
               for each(var word:String in f.text.split(" "))
               {
                  probe.text = word;
                  if(probe.textWidth > f.width - 4)
                  {
                     out.push("\"" + word + "\" cut in \"" + f.text + "\"");
                  }
               }
            }
            else if(f.textWidth > f.width - 2)
            {
               out.push("\"" + f.text + "\" past its box");
            }
            var here:Rectangle = ink(f);
            // the columns end above the box the screen keeps under them (the stashes'), the title left of the plate
            if(here.y >= 570 ? here.left < 29 || here.right > 580 || here.bottom > 668 :
               here.y >= 230 && here.left < 300 ? here.left < 27 || here.right > 278 || here.bottom > 560 || here.top < 437 :
               here.y >= 230 ? here.left < 321 || here.right > 577 || here.bottom > 556 : here.right > 480)
            {
               out.push("\"" + f.text + "\" out of its place " + here);
            }
            for(var j:int = i + 1; j < all.length; j++)
            {
               var other:TextField = all[j];
               var meet:Rectangle = here.intersection(ink(other));
               if(other.text != "" && meet.width > 2 && meet.height > 3)
               {
                  out.push("\"" + f.text + "\" over \"" + other.text + "\"");
               }
            }
         }
         return out;
      }

      // The screen of a match that is no mission's holds nothing of the movie's own drawing: its plate says
      // the match's end in the player's language. Opened and closed, with nothing of a mission ever drawn.
      private function others() : void
      {
         report = null;
         for each(var language:String in ["ukrainian","russian","english"])
         {
            this.speak(language);
            var wrong:Array = [];
            // every mode of GameMode but the mission's
            for each(var mode:int in [2,3,4,5,6,8,12,13,19,20,21])
            {
               for each(var won:Boolean in [false,true])
               {
                  try
                  {
                     this.results(won,mode);
                     if(screen.victoryPlate.textField.text != game[won ? "victory" : "defeat"] || !screen.totalScore.visible
                        || screen.mission.parent != null)
                     {
                        wrong.push("mode " + mode + (won ? " won" : " not won") + ": " + screen.victoryPlate.textField.text);
                     }
                     screen.closeWindow();
                     hold.addChild(screen);
                  }
                  catch(error:Error)
                  {
                     wrong.push("mode " + mode + (won ? " won: " : " not won: ") + error);
                  }
               }
            }
            this.expect(language + ": every other match's screen is its own" + (wrong.length > 0 ? ": " + wrong.join("; ") : ""),
               wrong.length == 0);
         }
         this.speak("english");
      }

      // Lists too long for the column: every task stays, whole rows scroll by the wheel and the bar, the lost
      // opens at the first task, and nothing is drawn over the rest of the screen.
      private function expectTall() : void
      {
         for each(var language:String in ["english","ukrainian","russian"])
         {
            this.speak(language);
            for each(var count:int in [12,16,32])
            {
               var what:String = language + " " + count + " tasks";
               report = this.tall(count);
               this.results(false);
               this.expect(what + ": scrolled",this.scroll() != null);
               var bar:* = this.bar();
               this.expect(what + ": opens at the first task",bar.position == 0
                  && this.texts().indexOf(report.tasks[0][4]) >= 0);
               this.expect(what + ": the track is the list's height",bar.track.y == 0 && bar.track.height == bar.height);
               var seen:Object = {};
               var found:Array = [];
               bar.position = 0;
               var last:int = this.end();
               for(var at:int = 0; at <= last; at++)
               {
                  bar.position = at;
                  for each(var word:String in this.texts())
                  {
                     seen[word] = true;
                  }
                  found = found.concat(this.faults());
                  var room:Rectangle = bar.getBounds(screen);
                  if(room.left < 578 || room.right > 596 || room.top < 270 || room.bottom > 556)
                  {
                     found.push("the bar out of its place " + room);
                  }
               }
               var missing:Array = report.tasks.filter(function(one:Array, i:int, all:Array) : Boolean
               {
                  return !seen[one[4]];
               });
               this.expect(what + ": the wheel reaches every task and the stashes",missing.length == 0
                  && seen[HarnessText.DATA[language].st_srp_results_stashes]);
               this.expect(what + ": whole at every place: " + found.join("; "),found.length == 0);
               this.expect(what + ": the reasons stay",seen[LONG_WORDS[language].why]);
               this.wheel(1);
               this.expect(what + ": the wheel turns back",bar.position == last - 1);
               bar.position = bar.position - 40;
               this.expect(what + ": the bar reaches the first row and the last",bar.position == 0
                  && (bar.position = 40) == 40 && bar.position == last);
            }
         }
         this.speak("english");
         // a press that the game gives to what holds the bar is the thumb's
         report = this.tall(16);
         this.results(false);
         var thumb:Rectangle = this.bar().thumb.getBounds(this.scroll());
         this.scroll().dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN,true,false,thumb.x + thumb.width / 2,
            thumb.y + thumb.height / 2));
         this.expect("a press on the thumb given to the list drags it",this.bar().isDragging);
         stage.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_UP));
         this.expect("and the release ends it",!this.bar().isDragging);
      }

      // The match's notice and log row are made of the screen's data: a mission's match is called there by the
      // mission's name, in the player's language; without a report, and in another mode, by its map's.
      private function names() : void
      {
         for each(var language:String in ["english","russian","ukrainian"])
         {
            this.speak(language);
            report = this.won();
            this.results(true);
            this.expect(language + ": the notice is called by the mission",screen.getData().map_name == words.courier);
         }
         this.speak("english");
         report = null;
         this.results(true);
         this.expect("no report: the notice keeps the map's name",screen.getData().map_name == "Rudnya");
         report = this.won();
         this.results(true,0);
         this.expect("another mode: the notice keeps the map's name",screen.getData().map_name == "Rudnya");
         asked = [];
      }

      private function check() : void
      {
         this.others();
         this.names();
         this.draw("more");
         this.expect("the screen asks for its match's report",asked.length == 1 && asked[0] == 4242);
         this.expectWords("many tasks: every one named, the optional ones after",["MISSION","Dead City","Objectives",
            "Find the camp","Errand 5","Go through the tunnels"]);
         this.expect("many tasks scroll, from the top",this.scroll() != null && this.bar().position == 0);
         this.bar().position = this.end();
         this.expectWords("many tasks: at the end the optional ones and the stashes",["Take the square","optional  3 / 5",
            "Free the trapped baker","Hold the bakery","Find the stashes","Time","14:32","Restarts used","1 / 2"]);
         this.expect("the stock parts a mission has no use for are away",!screen.iconsTeam2.visible && !screen.txAlly.visible
            && !screen.treasureItem.visible && screen.totalScore.visible);
         this.draw("won");
         this.expectWords("a won mission: a closed slot a found stash, a dim one for the other",["Stashes","2 of 3",
            "Click to open","Click to open","not found"]);
         var covers:Array = this.covers();
         this.expect("two closed slots take a press",covers.length == 2);
         press(covers[0]);
         press(covers[0]);
         this.expectWords("a press shows the item under its slot, once",["AKS-74U","Click to open","not found"]);
         this.expect("not all open: nothing said of the inventory",!this.shownAll());
         press(covers[1]);
         this.expectWords("a stack with how many, then all are open",["AKS-74U","Silver  8 000","not found"]);
         this.expect("all open: the items are said to be in the inventory",this.shownAll());
         this.expect("an item after the report is a card's",!screen.mission.stash(this.item(["Late","weapons",28,false,1])));
         this.draw("allopened");
         this.expectWords("three found stashes: an item in each slot",["AKS-74U","AKS-74","MP-133"]);
         this.expect("three of three, all open",this.texts().indexOf("3 of 3") >= 0 && this.shownAll()
            && this.faults().length == 0);
         this.expectPictures("long guns");
         this.draw("mixed");
         this.expectPictures("a long gun, a short one and an item that is no gun");
         // names longer than a slot is wide, a weapon's and a stack's
         report = this.won();
         report.items = [["Модернизированная снайперская винтовка Драгунова СВДМ-2","weapons",28,false,1],
            ["Patronen für das Maschinengewehr mit panzerbrechendem Kern","vouchers",5,true,12000]];
         this.results(true);
         for each(var cover:Sprite in this.covers())
         {
            press(cover);
         }
         this.expect("long names are cut to their slot, a stack keeps its count",this.faults().length == 0
            && this.texts().some(function(word:String, i:int, all:Array) : Boolean
            {
               return word.indexOf("\u2026  12 000") > 0;
            }));
         // a player who left a won mission early, or whose reason the game does not know: lost, and no reason
         report = this.won();
         this.results(false);
         this.expect("a lost match keeps the box empty, whatever the report's reason",this.texts().indexOf("Stashes") < 0
            && this.covers().length == 0);
         report = this.won();
         report.items = [report.items[0]];
         this.results(true);
         this.expect("a found stash without its item: the box stays empty",this.texts().indexOf("Stashes") < 0);
         this.draw("lost");
         this.expect("a lost mission keeps the box empty",this.texts().indexOf("Stashes") < 0 && this.covers().length == 0);
         this.expectWords("a lost mission: its reason under the task that lost it, without the full stop",["The Courier",
            "Find the baker","Get into Bram's barn","Walk Otto to the bakery","Otto slid on the way","Hold the bakery",
            "1 / 3","Find the stashes","17:40","2 / 2"]);
         this.expectFull();
         this.expectTall();
         this.draw("long");
         this.expectWords("too long: the lost task with its reason",
            ["Walk Otto to the bakery","Otto is dead"]);
         this.expect("too long: nothing is told in one row or left out",this.texts().every(
            function(word:String, i:int, all:Array) : Boolean
            {
               return word.indexOf(" more") < 0;
            }));
         this.expect("no restarts row where the mission has none",this.texts().indexOf("Restarts used") < 0);
         this.draw("under");
         this.expectWords("no task lost it: the reason under the list, then the time",["Hold the bakery",
            "Find the stashes","The miller got no bread at the bakery","Time"]);
         this.draw("donelost");
         this.expectWords("a done task that lost the mission is named with its reason",["Walk Otto to the bakery",
            "Otto slid on the way"]);
         report = null;
         this.results(true);
         this.expect("no report: the screen as stock",screen.mission.parent == null && screen.txAlly.visible
            && screen.iconsTeam2.visible);
         this.draw("more");
         this.results(true,4);
         this.expect("another match's screen after a mission's: as stock",screen.mission.parent == null
            && screen.iconsTeam2.visible && screen.mission.numChildren == 0);
         this.speak("english");
         this.draw("lost");
         this.expect("the map is named from its folder",this.texts().indexOf("Rudnya  \u00B7  Normal") >= 0);
         this.speak("russian");
         this.draw("label");
         var title:TextField = null;
         var side:TextField = null;
         for each(var f:TextField in this.fields(screen.mission,[]))
         {
            if(f.text == "Включить радиостанцию")
            {
               title = f;
            }
            else if(f.text.indexOf("3 / 5") >= 0)
            {
               side = f;
            }
         }
         this.expect("a word the label would cut: the label under the title",title != null && side != null
            && side.y >= title.y + title.textHeight && title.width > 200);
         this.expect("that page is whole: " + this.faults().join("; "),this.faults().length == 0);
         for each(var language:String in HarnessText.LANGUAGES)
         {
            this.speak(language);
            var found:Array = [];
            for each(var name:String in ["fullwon","fullmixed","fulllost","won","lost","left","more","long","under","undermany","donelost"])
            {
               this.draw(name);
               for each(var fault:String in this.faults())
               {
                  found.push(name + ": " + fault);
               }
            }
            this.expect(language + ": every page whole" + (found.length > 0 ? ": " + found.join("; ") : ""),found.length == 0);
         }
      }
   }
}

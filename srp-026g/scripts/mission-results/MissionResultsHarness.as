package
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.Loader;
   import flash.display.Sprite;
   import flash.display.StageAlign;
   import flash.display.StageScaleMode;
   import flash.events.Event;
   import flash.events.UncaughtErrorEvent;
   import flash.net.URLRequest;
   import flash.system.ApplicationDomain;
   import flash.system.LoaderContext;
   import flash.text.TextField;

   // The results screen of a mission's match, with a report as the game gives it (docs/notes/mission_report.md).
   // `shot=<case>` leaves that case on the stage for a picture instead of running the checks.
   public class MissionResultsHarness extends Sprite
   {
      private static const SCALE:Number = 1.35;

      private var loader:Loader = new Loader();
      private var domain:ApplicationDomain;
      private var screen:*;
      private var frames:int = 0;
      private var report:Object;
      private var asked:Array = [];
      private var failed:int = 0;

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
                  this.draw(shot);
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

      private function make() : void
      {
         var data:Object = {};
         var texts:Object = HarnessText.DATA[loaderInfo.parameters.language != null ? loaderInfo.parameters.language : "english"];
         for(var key:String in texts)
         {
            data[key] = texts[key];
         }
         var external:Object = domain.getDefinition("HarnessExternal");
         external.answer = this.answer;
         Object(domain.getDefinition("MainScene")).layout = this.create("scaleform.clik.layout.Layout");
         Object(domain.getDefinition("survarium.controls.PlayerInfo")).nickname = "Olen";
         Object(domain.getDefinition("survarium.data.LocalizationData")).setData(data);
         screen = this.create("SrvVictoryScreenReskin");
         var hold:Sprite = new Sprite();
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
         }
         return null;
      }

      private function results(won:Boolean, mode:int = 200) : void
      {
         var list:Array = [];
         for each(var line:Array in [["Enemies killed",14,2520,1890,4],["Help ally",5,450,340,1],["Match Activity Rewards",1,1200,900,2]])
         {
            list.push({name:line[0],profile_name:"Olen",profile_play_time:"900",amount:line[1],money:line[2],experience:line[3],reputation:line[4]});
         }
         var rows:Array = [{id:100,name:"Marta",score:240,kills:17,deaths:2,rank:21,team:1},
            {id:101,name:"Olen",score:210,kills:14,deaths:1,rank:34,team:1,color:0xF1E545},
            {id:102,name:"Rook",score:90,kills:6,deaths:3,rank:12,team:1}];
         screen.setData({match_id:4242,match_result:won ? 5 : 0,game_mode:mode,team1_score:0,team2_score:0,team1_param:0,
            team2_param:0,team_1_players_count:0,team_2_players_count:0,score_components:list,statistics_rating:{},
            statistics_exp:{match_exp:33},statistics_money:won ? {match_money:6070,quest_money:40000} : {match_money:4170},
            statistics_reputation:{faction_id:1,quest_rep:0},allow_drop_card:false,players:rows});
      }

      private static function task(state:int, flags:int, title:String, why:int = 0, words:String = "") : Array
      {
         return [String(state),String(flags),"0","0",title,String(why),words];
      }

      // Ten tasks, more than the column has rows.
      private function many() : Object
      {
         var tasks:Array = [];
         for each(var title:String in ["Find the camp","Cross the bridge","Cut the wire","Silence the radio","Free the dog",
            "Find the well","Open the gate","Go through the tunnels","Take the square"])
         {
            tasks.push(task(1,0,title));
         }
         tasks.push(task(0,1,"Free the wounded scout"));
         return {head:["Dead City","level_01","1","0","","872","1","2","3","5"],tasks:tasks};
      }

      private function courier() : Object
      {
         return {head:["The Courier","level_01","1","4","Hawk died on the way.","1060","2","2","1","3"],
            tasks:[task(1,0,"Find the scout"),task(1,0,"Get into Scar's camp"),task(0,2,"Walk Hawk to the church"),
               task(0,0,"Hold the church")]};
      }

      // Too long whatever is folded: the lost task stands last but one, after lost optional ones.
      private function long() : Object
      {
         var tasks:Array = [task(1,0,"Find the scout"),task(1,0,"Get into Scar's camp")];
         for(var i:int = 1; i <= 6; i++)
         {
            tasks.push(task(2,1,"Side errand " + i,4,"He left before you came"));
         }
         tasks.push(task(2,2,"Keep the scout alive",3,"Hawk"));
         tasks.push(task(0,0,"Hold the church"));
         return {head:["The Courier","level_01","2","0","","3725","0","0","0","0"],tasks:tasks};
      }

      private function draw(name:String) : void
      {
         report = name == "more" ? this.many() : name == "lost" ? this.courier() : name == "long" ? this.long() : null;
         this.results(name != "lost" && name != "long");
      }

      private function texts(box:DisplayObjectContainer, out:Array) : Array
      {
         for(var i:int = 0; i < box.numChildren; i++)
         {
            var child:DisplayObject = box.getChildAt(i);
            if(child is TextField)
            {
               out.push({text:TextField(child).text,bottom:child.y + TextField(child).textHeight});
            }
            else if(child is DisplayObjectContainer)
            {
               this.texts(DisplayObjectContainer(child),out);
            }
         }
         return out;
      }

      private function words() : Array
      {
         return this.texts(screen.mission,[]).map(function(t:Object, i:int, all:Array) : String
         {
            return t.text;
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
         var have:Array = this.words();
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

      private function check() : void
      {
         this.draw("more");
         this.expect("the screen asks for its match's report",asked.length == 1 && asked[0] == 4242);
         this.expectWords("many tasks: the oldest done in one row, the two latest named",["MISSION","Dead City","Objectives",
            "7 tasks done","Go through the tunnels","optional","Free the wounded scout","3 / 5","Find the stashes",
            "Time","14:32","Restarts used","1 / 2"]);
         this.expect("the stock parts a mission has no use for are away",!screen.iconsTeam2.visible && !screen.txAlly.visible
            && !screen.treasureItem.visible && screen.totalScore.visible);
         this.draw("lost");
         this.expectWords("a lost mission: its reason under the task that lost it, without the full stop",["The Courier",
            "Find the scout","Get into Scar's camp","Walk Hawk to the church","Hawk died on the way","Hold the church",
            "1 / 3","Find the stashes","17:40","2 / 2"]);
         this.draw("long");
         this.expectWords("too long: the lost task with its reason, and how many are left out",["Keep the scout alive",
            "Hawk is dead","and 4 more","Time","1:02:05"]);
         this.expect("lost optional tasks lose their reasons first",this.words().indexOf("He left before you came") < 0);
         this.expect("no restarts row where the mission has none",this.words().indexOf("Restarts used") < 0);
         var lowest:Number = 0;
         for each(var t:Object in this.texts(screen.mission,[]))
         {
            lowest = Math.max(lowest,t.bottom);
         }
         this.expect("the column ends above the box under it: " + lowest,lowest <= 540);
         report = null;
         this.results(true);
         this.expect("no report: the screen as stock",screen.mission.parent == null && screen.txAlly.visible
            && screen.iconsTeam2.visible);
         this.draw("more");
         this.results(true,4);
         this.expect("another match's screen after a mission's: as stock",screen.mission.parent == null
            && screen.iconsTeam2.visible && screen.mission.numChildren == 0);
      }
   }
}

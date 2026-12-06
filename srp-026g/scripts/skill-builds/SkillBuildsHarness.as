package {
 import flash.display.*;
 import flash.events.*;
 import flash.net.*;
 import flash.system.*;
 import flash.text.*;
 import flash.utils.*;
 // The skills window's build tabs (skill-loadouts.md): the lobby movie's own SrvCharWindow and
 // SrvSkillRendererCh on a made-up tree (two branches), srp's presets list told as
 // LocalPlayerProfile.takePresets tells it (SkillBuilds.take), the exe's skills as fill_char_info
 // gives them. Traces SKILLBUILDS lines, `SKILLBUILDS shot tabs` when a capture is due, and
 // `SKILLBUILDS RESULT pass|fail: ...`.
 public class SkillBuildsHarness extends Sprite {
  private var loader:Loader = new Loader();
  private var failures:Array = [];
  private var domain:ApplicationDomain;
  private var stage_:String = "";
  private var win:Object;
  public function SkillBuildsHarness() {
   loader.contentLoaderInfo.addEventListener(Event.INIT,function(e:Event):void {loaded();});
   loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void {e.preventDefault();failures.push("uncaught "+e.error);});
   loader.load(new URLRequest("lobby_menu.swf"),new LoaderContext(false,new ApplicationDomain()));
  }
  private function check(value:Boolean,label:String):void {if(!value) failures.push(stage_+": "+label);}
  private function loaded():void {
   try {
    domain=loader.contentLoaderInfo.applicationDomain;
    run();
   } catch(err:Error) {failures.push("at "+stage_+": "+err+" "+err.getStackTrace());}
   // The window as it stands, drawn for a frame or two before the capture.
   trace("SKILLBUILDS shot tabs");
   var later:Timer=new Timer(2500,1);
   later.addEventListener(TimerEvent.TIMER_COMPLETE,function(e:Event):void {finish();});
   later.start();
  }
  private function prop(id:int,branch:int,column:int,row:int,ranks:int,needs:int):Object {
   var texts:Array=[];
   for(var k:int=0;k<=ranks;k++) texts.push("rank "+k);
   return {id:id,branch:branch,max_value:ranks,name:"skill "+id,description_1:"d",description_2:texts,icon:1,
    column:column,row:row,antiskills:[],branch_points:needs};
  }
  private function run():void {
   var props:Array=[prop(101,0,1,1,5,0),prop(102,0,2,1,5,0),prop(103,0,1,2,3,5),prop(201,1,1,1,5,0),prop(209,1,2,1,5,0)];
   var Window:Class=domain.getDefinition("SrvCharWindow") as Class;
   var Renderer:Class=domain.getDefinition("SrvSkillRendererCh") as Class;
   var Builds:Object=domain.getDefinition("survarium.char.SkillBuilds");
   var Text:Object=domain.getDefinition("survarium.data.LocalizationData");
   Text.setData(HarnessText.DATA["english"]);
   var asks:Array=[];
   Builds.ask=function(build:int):void {asks.push(build);};
   var level:int=20;
   // The exe's skills: fill_skills, then fill_char_info's points (level - the points held).
   function server(held:Object):void {
    var values:Array=[];var spent:int=0;var branches:Array=[0,0,0,0,0];
    for each(var p:Object in props) {var v:int=int(held[p.id]||0);values.push({id:p.id,value:v});spent+=v;branches[p.branch]+=v;}
    win.fillSkills(values);
    win.setData({points_available:level-spent});
    win.fillSkillsProgress([{points:branches[0]},{points:branches[1]},{points:0},{points:0},{points:0}]);
   }
   // srp's list as LocalPlayerProfile tells it: the builds' `S;` rows, the active loadout's build.
   var rows:Array=["S;1;101.5,102.1","S;2;201.3","S;3;","S;4;","S;5;"];
   function list(active:int,done:int,asked:int):void {Builds.take(Builds.parseRows(rows),active,done,asked);}
   stage_="window";win=new Window();win.registerRenderer(Renderer);addChild(DisplayObject(win));
   win.init(new Event(Event.RENDER));
   win.fillSkillsProperties(props);
   server({101:5,102:1});
   win.skillsTabPage.selectedIndex=1;win.skillsTabPage.selectedIndex=0;
   var bar:Sprite=win.buildBar as Sprite;
   function tab(i:int):Sprite {return bar.getChildAt(i+1) as Sprite;}
   function texts(i:int):String {var t:Sprite=tab(i);return TextField(t.getChildAt(0)).text+"|"+TextField(t.getChildAt(1)).text;}
   function click(i:int):void {tab(i).dispatchEvent(new MouseEvent(MouseEvent.CLICK));}
   // Every branch's ranks shown, the window's renderers tab by tab (they draw the open branch).
   function ranks():String {
    var open:int=win.skillsTabPage.selectedIndex;
    var held:Object={};
    for each(var branch:int in [0,1]) {
     win.skillsTabPage.selectedIndex=branch;
     for(var i:int=0;i<win.numChildren;i++) {
      var c:Object=win.getChildAt(i);
      if(!(c is DisplayObjectContainer)) continue;
      for(var j:int=0;j<c.numChildren;j++) {var r:Object=c.getChildAt(j);if(r is Renderer && r.data && r.parent && r.data.newValue>0) held[r.data.id]=r.data.newValue;}
     }
    }
    win.skillsTabPage.selectedIndex=open;
    var out:Array=[];
    for each(var p:Object in props) if(held[p.id]) out.push(p.id+":"+held[p.id]);
    return out.join(",");
   }
   function points():int {return int(win.point_available_value.text);}

   stage_="before srp's list";
   check(bar!=null && !bar.visible,"no tabs before the list (a stock server has none)");
   click(1);
   check(asks.length==0,"no ask before the list");

   stage_="the first list";
   list(0,0,-1);
   check(bar.visible,"the tabs shown");
   check(Builds.shown()==0,"build 1 shown, the active loadout's");
   check(texts(0)=="1|· 6" && texts(1)=="2|· 3" && texts(2)=="3|","numbers and points: "+texts(0)+" "+texts(1)+" "+texts(2));
   check(TextField(bar.getChildAt(0)).text=="Build","the word: "+TextField(bar.getChildAt(0)).text);
   check(ranks()=="101:5,102:1" && points()==14,"build 1's ranks "+ranks()+", points "+points());

   stage_="a click";
   click(1);
   check(asks.join(",")=="1","asked build 2 once: "+asks.join(","));
   check(Builds.shown()==1,"build 2 shown at the click");
   check(ranks()=="201:3" && points()==17,"build 2's ranks at the click "+ranks()+", points "+points());
   check(!win.btn_set.enabled && !win.btn_cancel.enabled,"nothing to confirm");
   click(1);
   check(asks.length==1,"the build shown is not asked again");

   stage_="the answer";
   server({201:3});
   list(1,7,1);
   check(Builds.shown()==1 && ranks()=="201:3" && points()==17,"build 2 kept: "+ranks()+" "+points());

   stage_="a refusal";
   click(2);
   check(asks.join(",")=="1,2" && ranks()=="" && points()==20,"build 3 (empty) at the click: "+ranks()+" "+points());
   list(1,8,2);
   check(Builds.shown()==1,"the active loadout's build again");
   check(ranks()=="201:3" && points()==17,"build 2's ranks drawn again "+ranks()+", points "+points());

   stage_="points not confirmed";
   win.skillsTabPage.selectedIndex=0;
   var renderer:Object=null;
   for(var i:int=0;i<win.numChildren;i++) {
    var c:Object=win.getChildAt(i);
    if(!(c is DisplayObjectContainer)) continue;
    for(var j:int=0;j<c.numChildren;j++) {var r:Object=c.getChildAt(j);if(r is Renderer && r.data && r.data.id==101) renderer=r;}
   }
   check(renderer!=null,"skill 101 drawn");
   if(renderer) {
    renderer.validateNow();
    renderer.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OVER));
    var Ex:Class=domain.getDefinition("scaleform.gfx.MouseEventEx") as Class;
    var e:Object=new Ex(MouseEvent.CLICK);e.buttonIdx=0;renderer.dispatchEvent(e);
    check(win.btn_cancel.enabled,"a point pending");
   }
   click(0);
   check(asks.join(",")=="1,2,0","build 1 asked: "+asks.join(","));
   check(ranks()=="101:5,102:1" && points()==14 && !win.btn_cancel.enabled,"build 1, the pending point dropped: "+ranks()+" "+points());
   server({101:5,102:1});
   list(0,7,0);

   stage_="the rows";
   rows=["S;1;101.5,102.1","S;2;","S;3;301.1,302.2","S;3;303.3","S;4;","S;5;501.1","S;9;101.1","X;1;101.1"];
   var parsed:Array=Builds.parseRows(rows);
   check(parsed.length==5,"five builds");
   check(parsed[2]["301"]==1 && parsed[2]["303"]==3 && parsed[4]["501"]==1,"a long build in two rows");
   check(Builds.spent(0)==6,"build 1 spends 6");
   list(0,0,-1);
   check(texts(2)=="3|· 6","build 3's points: "+texts(2));

   stage_="every language";
   for each(var lang:String in HarnessText.LANGUAGES) {
    Text.setData(HarnessText.DATA[lang]);
    list(0,0,-1);
    var word:String=TextField(bar.getChildAt(0)).text;
    check(word!="" && word!="st_srp_skill_build",lang+": the word "+word);
    var right:Number=bar.x+bar.width;
    check(right<=win.width-40,lang+": the tabs end at "+right);
    trace("SKILLBUILDS "+lang+" "+word+" ends at "+Math.round(right));
   }
   Text.setData(HarnessText.DATA["english"]);
   rows=["S;1;101.5,102.1","S;2;201.3","S;3;","S;4;","S;5;"];
   list(0,0,-1);
   click(1);
   server({201:3});
   list(1,7,1);
   win.skillsTabPage.selectedIndex=1;
  }
  private function finish():void {
   trace("SKILLBUILDS RESULT "+(failures.length ? "fail: "+failures.join("; ") : "pass"));
   fscommand("quit");
  }
 }
}

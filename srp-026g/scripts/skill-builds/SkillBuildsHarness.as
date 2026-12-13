package {
 import flash.display.*;
 import flash.events.*;
 import flash.geom.*;
 import flash.net.*;
 import flash.system.*;
 import flash.text.*;
 import flash.utils.*;
 // The skills window's builds row (skill-loadouts.md): the lobby movie's own SrvCharWindow and
 // SrvSkillRendererCh on a made-up tree (two branches, five rows), srp's presets list told as
 // LocalPlayerProfile.takePresets tells it (SkillBuilds.take), the exe's skills as fill_char_info
 // gives them. The window is scaled as the lobby scales at the stage's size (LobbyMenu.onStageResize:
 // 1920x1080 is 1). Traces SKILLBUILDS lines, `SKILLBUILDS shot row` and `SKILLBUILDS shot picker`
 // when a capture is due, and `SKILLBUILDS RESULT pass|fail: ...`.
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
  private function later(ms:int,then:Function):void {
   var t:Timer=new Timer(ms,1);
   t.addEventListener(TimerEvent.TIMER_COMPLETE,function(e:Event):void {try {then();} catch(err:Error) {failures.push("at "+stage_+": "+err);finish();}});
   t.start();
  }
  private function loaded():void {
   try {
    domain=loader.contentLoaderInfo.applicationDomain;
    run();
   } catch(err:Error) {failures.push("at "+stage_+": "+err+" "+err.getStackTrace());finish();return;}
   trace("SKILLBUILDS shot row");
   later(2500,function():void {
    stage_="the picker";
    win.openPicker(1);
    check(win.pickerView!=null && win.pickerView.stage!=null,"the picker open");
    trace("SKILLBUILDS shot picker");
    later(2500,function():void {
     win.closePicker();
     stage_="the loadout list";
     makeProfile();
     // The panel lays itself out over a few frames (its init makes the title), then the list.
     later(1000,function():void {
      loadouts();
      trace("SKILLBUILDS shot loadouts");
      later(2500,finish);
     });
    });
   });
  }
  private var profile:Object;
  private var layer:Sprite;
  // The Character panel (SrvLocalPlayerProfile), beside the skills window, as the lobby places it.
  private function makeProfile():void {
   profile=new (domain.getDefinition("SrvLocalPlayerProfile") as Class)();
   profile.setAmmoShare(domain.getDefinition("survarium.ammo.AmmoShareLite").getInstance());
   var scale:Number=win.scaleX;
   profile.scaleX=profile.scaleY=scale;profile.x=Math.round(680*scale);profile.y=Math.round(90*scale);
   addChild(DisplayObject(profile));
   addChild(layer);
  }
  // The loadout list (its title opens it): each row's build named by the build tab's icon, in a
  // column of its own right of the level and the build's number; prediction: a build tab clicked
  // and an icon picked show in the active loadout's row at once.
  private function loadouts():void {
   var Profile:Object=domain.getDefinition("survarium.player.LocalPlayerProfile");
   var Builds:Object=domain.getDefinition("survarium.char.SkillBuilds");
   var Transient:Object=domain.getDefinition("survarium.controls.Transient");
   var Icon069:Class=domain.getDefinition("survarium.char.SkillIcon069") as Class;
   // The kit tabs' word for the level is the exe's own dictionary's (not in the movies' texts).
   var words:Object={};
   for(var k:String in HarnessText.DATA["english"]) words[k]=HarnessText.DATA["english"][k];
   words["clan_players_level_label"]="Lvl.";
   domain.getDefinition("survarium.data.LocalizationData").setData(words);
   var scale:Number=win.scaleX;
   profile.x=Math.round(680*scale);profile.y=Math.round(90*scale);
   var first:int=2090000000;
   // Loadout 2 active; loadouts 1..4 carry builds 1..4, loadout 5 (not saved) build 5 (no ranks).
   var rows:Array=[{place:first,nickname:"P2;L;0;0;2;0;-1"}];
   var presets:Array=["1;1;12;1","2;1;15;2","3;1;9;3","4;1;14;4","5;0;0;5"];
   for(var n:int=0;n<5;n++) rows.push({place:first+n+1,nickname:presets[n]});
   for each(var s:String in ["S;1;0;101.5,102.1","S;2;521;201.3","S;3;312;301.1,312.1","S;4;0;303.2,201.1","S;5;0;"]) rows.push({place:first+6,nickname:s});
   check(Profile.presetsTake(rows),"the presets taken");
   function open():Sprite {
    Transient.closeAll();
    var at:Point=DisplayObject(profile).localToGlobal(new Point(40,15));
    var local:Point=DisplayObject(profile).globalToLocal(at);
    profile.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN,true,false,local.x,local.y));
    return Transient.top() as Sprite;
   }
   function row(list:Sprite,i:int):Sprite {return list.getChildByName(String(i)) as Sprite;}
   function cell(list:Sprite,i:int):Sprite {return row(list,i).getChildAt(2) as Sprite;}
   function detail(list:Sprite,i:int):String {return TextField(row(list,i).getChildAt(1)).text;}
   function bitmapOf(o:Object):Object {return o is DisplayObjectContainer && o.numChildren>0 && o.getChildAt(0) is Bitmap ? Bitmap(o.getChildAt(0)).bitmapData : null;}
   function same069(list:Sprite,i:int,skill:int):Boolean {
    var c:Sprite=cell(list,i);
    var fresh:Object=new Icon069();fresh.show(skill);
    return c.numChildren==1 && bitmapOf(c.getChildAt(0))!=null && bitmapOf(c.getChildAt(0))==bitmapOf(fresh);
   }
   var list:Sprite=open();
   check(list!=null,"the title opens the list");
   if(list==null) return;
   var x0:Number=cell(list,0).x;
   for(var i:int=0;i<5;i++) {
    var r:Sprite=row(list,i);
    var c:Sprite=cell(list,i);
    check(c.x==x0,"row "+(i+1)+"'s icon in the column: "+c.x+" "+x0);
    check(c.numChildren==(i<4 ? 1 : 0),"row "+(i+1)+": "+(i<4 ? "its build's icon" : "no icon (a build with no ranks)")+": "+c.numChildren);
    var field:TextField=TextField(r.getChildAt(1));
    if(c.numChildren==1) {
     var b:Rectangle=c.getBounds(r);
     check(field.x+2+field.textWidth+4<=b.left,"row "+(i+1)+": the text left of the icon: "+(field.x+2+field.textWidth)+" "+b.left);
     check(b.top>=0 && b.bottom<=r.height+0.5 && b.right<=r.width,"row "+(i+1)+": the icon within the row: "+b);
     check(Math.abs((b.top+b.bottom)/2-r.height/2)<=1.5,"row "+(i+1)+": the icon centred in the row: "+b);
    }
    trace("SKILLBUILDS loadout "+(i+1)+" "+TextField(r.getChildAt(0)).text+" | "+field.text+" | icon "+c.numChildren);
   }
   check(detail(list,1).indexOf("Build 2")>=0,"loadout 2 names build 2: "+detail(list,1));
   check(same069(list,1,521),"loadout 2: build 2's picked icon (521), as its tab");
   check(same069(list,2,312),"loadout 3: build 3's picked icon (312), as its tab");
   check(same069(list,3,303),"loadout 4: build 4's most-ranked skill's icon (303), as its tab");
   // Prediction: build 3 chosen in the skills window (its tab), then build 3 named by another icon.
   Builds.choose(2);
   list=open();
   check(list!=null && detail(list,1).indexOf("Build 3")>=0 && same069(list,1,312),"loadout 2 shows build 3 at its tab's click: "+(list ? detail(list,1) : ""));
   Builds.pickIcon(2,314);
   list=open();
   check(list!=null && same069(list,1,314) && same069(list,2,314),"build 3's new icon at once, in both loadouts carrying it");
   // The answers: build 3 kept by loadout 2, then its icon kept.
   rows[0].nickname="P2;L;7;3;2;0;-1";
   rows[2].nickname="2;1;15;3";
   Profile.presetsTake(rows);
   rows[0].nickname="P2;L;9;3;2;0;-1";
   rows[8].nickname="S;3;314;301.1,312.1";
   Profile.presetsTake(rows);
   list=open();
   check(list!=null && detail(list,1).indexOf("Build 3")>=0 && same069(list,1,314),"kept by the answers");
   // The picture: back to build 2, the rows as first drawn.
   rows[0].nickname="P2;L;0;0;2;0;-1";
   rows[2].nickname="2;1;15;2";
   rows[8].nickname="S;3;312;301.1,312.1";
   Profile.presetsTake(rows);
   open();
  }
  private function prop(id:int,branch:int,column:int,row:int,ranks:int,needs:int):Object {
   var texts:Array=[];
   for(var k:int=0;k<=ranks;k++) texts.push("rank "+k);
   return {id:id,branch:branch,max_value:ranks,name:"skill "+id,description_1:"d",description_2:texts,icon:(id%10),
    column:column,row:row,antiskills:[],branch_points:needs};
  }
  private function run():void {
   var props:Array=[prop(101,0,1,1,5,0),prop(102,0,2,1,5,0),prop(103,0,1,2,3,5),prop(104,0,2,3,3,10),
    prop(105,0,3,4,3,15),prop(106,0,1,5,1,20),prop(201,1,1,1,5,0),prop(209,1,2,1,5,0)];
   // A branch of fourteen (the medical tree's count): two lines in the picker. Its ids run against
   // the tree's order (the deepest row first, each row right to left), as a real tree's may.
   for(var m:int=0;m<14;m++) props.push(prop(301+m,2,4-m%4,4-int(m/4),1,0));
   var Window:Class=domain.getDefinition("SrvCharWindow") as Class;
   var Renderer:Class=domain.getDefinition("SrvSkillRendererCh") as Class;
   var Builds:Object=domain.getDefinition("survarium.char.SkillBuilds");
   var Text:Object=domain.getDefinition("survarium.data.LocalizationData");
   var Ex:Class=domain.getDefinition("scaleform.gfx.MouseEventEx") as Class;
   Text.setData(HarnessText.DATA["english"]);
   var asks:Array=[];
   var iconAsks:Array=[];
   Builds.ask=function(build:int):void {asks.push(build);};
   Builds.askIcon=function(build:int,skill:int):void {iconAsks.push(build+":"+skill);};
   var level:int=30;
   // The exe's skills: fill_skills, then fill_char_info's points (level - the points held).
   function server(held:Object):void {
    var values:Array=[];var spent:int=0;var branches:Array=[0,0,0,0,0];
    for each(var p:Object in props) {var v:int=int(held[p.id]||0);values.push({id:p.id,value:v});spent+=v;branches[p.branch]+=v;}
    win.fillSkills(values);
    win.setData({points_available:level-spent});
    win.fillSkillsProgress([{points:branches[0]},{points:branches[1]},{points:0},{points:0},{points:0}]);
   }
   // srp's list as LocalPlayerProfile tells it: the builds' `S;` rows, the active loadout's build.
   var rows:Array=["S;1;0;101.5,102.1","S;2;0;201.3","S;3;0;","S;4;0;","S;5;0;"];
   function list(active:int,done:int,asked:int):void {Builds.take(Builds.parseRows(rows),active,done,asked);}
   stage_="window";win=new Window();win.registerRenderer(Renderer);addChild(DisplayObject(win));
   // The lobby's transient layer, over the windows (LobbyMenu's): the picker is carried onto it.
   layer=new Sprite();
   domain.getDefinition("survarium.controls.Transient").layer=layer;
   win.init(new Event(Event.RENDER));
   // The lobby's scale at this stage's size, the window placed as in the lobby (its left column).
   var w:Number=stage.stageWidth, h:Number=stage.stageHeight;
   var scale:Number=w/h<1.85 ? w/1920 : h/1080;
   win.scaleX=win.scaleY=scale;win.x=Math.round(40*scale);win.y=Math.round(90*scale);
   addChild(layer);
   trace("SKILLBUILDS stage "+w+"x"+h+" scale "+scale.toFixed(3));
   win.fillSkillsProperties(props);
   server({101:5,102:1});
   win.skillsTabPage.selectedIndex=1;win.skillsTabPage.selectedIndex=0;
   var bar:Sprite=win.buildBar as Sprite;
   function button(i:int):Object {return bar.getChildAt(i);}
   function face(i:int):Sprite {return bar.getChildByName("buildFace"+i) as Sprite;}
   function hasIcon(i:int):Boolean {return face(i).numChildren==2;}
   function number(i:int):String {var f:Sprite=face(i);return TextField(f.getChildAt(f.numChildren-1)).text;}
   function click(i:int,right:Boolean=false):void {var e:Object=new Ex(MouseEvent.CLICK);e.buttonIdx=right?1:0;button(i).dispatchEvent(e);}
   // Every branch's ranks shown, the window's renderers tab by tab (they draw the open branch).
   function ranks():String {
    var open:int=win.skillsTabPage.selectedIndex;
    var held:Object={};
    for each(var branch:int in [0,1]) {
     win.skillsTabPage.selectedIndex=branch;
     for each(var r:Object in renderers()) if(r.data.newValue>0) held[r.data.id]=r.data.newValue;
    }
    win.skillsTabPage.selectedIndex=open;
    var out:Array=[];
    for each(var p:Object in props) if(held[p.id]) out.push(p.id+":"+held[p.id]);
    return out.join(",");
   }
   function renderers():Array {
    var out:Array=[];
    for(var i:int=0;i<win.numChildren;i++) {
     var c:Object=win.getChildAt(i);
     if(!(c is DisplayObjectContainer)) continue;
     for(var j:int=0;j<c.numChildren;j++) {var r:Object=c.getChildAt(j);if(r is Renderer && r.data && r.parent) out.push(r);}
    }
    return out;
   }
   function points():int {return int(win.point_available_value.text);}
   function box(o:Object):Rectangle {return DisplayObject(o).getBounds(DisplayObject(win));}

   stage_="before srp's list";
   check(!button(0).enabled && !button(4).enabled,"the buttons off before the list");
   click(1);
   check(asks.length==0,"no ask before the list");

   stage_="the first list";
   list(0,0,-1);
   check(button(0).enabled && button(0).selected && !button(1).selected,"build 1 selected, the active loadout's");
   check(hasIcon(0) && hasIcon(1) && !hasIcon(2),"builds 1 and 2 show their most-ranked skill's icon, build 3 none");
   check(number(0)=="1" && number(2)=="3","the numbers: "+number(0)+" "+number(2));
   check(String(button(0).data.name).indexOf("6")>=0,"build 1's tip has its points: "+button(0).data.name);
   check(ranks()=="101:5,102:1" && points()==24,"build 1's ranks "+ranks()+", points "+points());

   stage_="the layout";
   var step:Number=win.skillsTabPage.buttonWidth;
   var tabs:Rectangle=box(win.skillsTabPage);
   var row:Rectangle=new Rectangle(bar.x,bar.y,5*step,win.skillsTabPage.height);
   for(var b:int=0;b<5;b++) check(button(b).x==b*step && face(b).x==b*step,"button "+b+" on the branch tabs' grid: "+button(b).x);
   check(bar.x==win.skillsTabPage.x && row.right<=tabs.right+1,"the row as wide as the branch tabs: "+row+" "+tabs);
   // The row in the branch tabs' place under the title; the tabs under the points, over the tree.
   check(row.top>=box(win.label).bottom && row.bottom<=box(win.point_available).top+2 && row.bottom<=box(win.point_available_value).top+2,"the row under the title, above the points: "+row);
   check(tabs.top>=box(win.point_available).bottom-2 && tabs.top>=box(win.point_available_value).bottom-2,"the branch tabs under the points: "+tabs.top+" "+box(win.point_available).bottom);
   var glow:Rectangle=box(win.selectedTabGlow);
   check(glow.top<tabs.top && glow.bottom>tabs.bottom,"the branch tabs' glow on them: "+glow+" "+tabs);
   check(box(win.btn_reroll).top>=tabs.bottom,"the reset button under the tabs: "+box(win.btn_reroll).top);
   check(box(win.progressIndicator).top>=tabs.bottom,"the progress under the tabs: "+box(win.progressIndicator).top);
   var bottom:Number=0, top:Number=9999;
   win.skillsTabPage.selectedIndex=0;
   for each(var r:Object in renderers()) {bottom=Math.max(bottom,box(r).bottom);top=Math.min(top,box(r).top);}
   check(top>=tabs.bottom,"the tree under the tabs: "+top+" "+tabs.bottom);
   check(bottom<=box(win.btn_set).top,"the tree's fifth row above the buttons: "+bottom+" "+box(win.btn_set).top);
   trace("SKILLBUILDS layout row "+row+" tabs "+tabs+" tree "+top+".."+bottom+" reroll "+box(win.btn_reroll)+" progress "+box(win.progressIndicator));
   // The window's pane of the tabs' art under the row, and a pane of that art under the tabs, as
   // the window lays it under them.
   var pane:DisplayObject=DisplayObjectContainer(win).getChildByName("tabsPane");
   var rowPane:Rectangle=null;
   for(var t:int=0;t<win.numChildren;t++) {var art:Object=win.getChildAt(t);if(art is Bitmap && art.width==573 && art.height==64 && art!=pane) rowPane=box(art);}
   check(pane is Bitmap && rowPane!=null,"a pane under the tabs, the window's own art: "+pane+" "+rowPane);
   if(pane!=null && rowPane!=null) {
    var pb:Rectangle=box(pane);
    check(pb.width==rowPane.width && pb.height==rowPane.height && pb.x==rowPane.x,"the pane as the window's: "+pb+" "+rowPane);
    check(pb.x-tabs.x==rowPane.x-row.x && pb.y-tabs.y==rowPane.y-row.y,"placed under the tabs as the window's under the row: "+pb+" "+rowPane);
    check(win.getChildIndex(pane)<win.getChildIndex(win.skillsTabPage),"the pane under the tabs");
    check(pb.top>=box(win.point_available_value).bottom && pb.top>=box(win.point_available).bottom,"the pane under the points: "+pb.top);
    check(pb.bottom<=top && pb.bottom<=box(win.btn_reroll).top && pb.bottom<=box(win.progressIndicator).top,"the pane above the tree, the reset button and the progress: "+pb.bottom);
    check(rowPane.bottom<=box(win.point_available).top && rowPane.bottom<=box(win.point_available_value).top,"the row's pane above the points: "+rowPane.bottom);
    trace("SKILLBUILDS layout pane "+pb+" row's pane "+rowPane);
   }

   stage_="a click";
   click(1);
   check(asks.join(",")=="1","asked build 2 once: "+asks.join(","));
   check(Builds.shown()==1 && button(1).selected && !button(0).selected,"build 2 selected at the click");
   check(ranks()=="201:3" && points()==27,"build 2's ranks at the click "+ranks()+", points "+points());
   check(!win.btn_set.enabled && !win.btn_cancel.enabled,"nothing to confirm");

   stage_="the answer";
   server({201:3});
   list(1,7,1);
   check(Builds.shown()==1 && ranks()=="201:3" && points()==27,"build 2 kept: "+ranks()+" "+points());

   stage_="a refusal";
   click(2);
   check(asks.join(",")=="1,2" && ranks()=="" && points()==30,"build 3 (empty) at the click: "+ranks()+" "+points());
   list(1,8,2);
   check(Builds.shown()==1 && button(1).selected,"the active loadout's build again");
   check(ranks()=="201:3" && points()==27,"build 2's ranks drawn again "+ranks()+", points "+points());

   stage_="the icon";
   click(1);
   check(win.pickerView!=null,"a click on the build shown opens its icons");
   var cells:Object={};
   for(var i:int=0;i<win.pickerView.numChildren;i++) cells[win.pickerView.getChildAt(i).name]=win.pickerView.getChildAt(i);
   check(cells["101"]!=null && cells["209"]!=null && cells["106"]!=null,"every skill of the tree in the picker");
   check(cells["314"]!=null && win.pickerView.width<=5*win.skillsTabPage.buttonWidth+1,"a long branch wraps within the row: "+win.pickerView.width);
   // The tree's order: each branch row I left to right, then row II, and so on.
   var byId:Object={};
   for each(var q:Object in props) byId[q.id]=q;
   var order:Array=[];var inOrder:Boolean=true;var prev:Object=null;
   for(i=0;i<win.pickerView.numChildren;i++) {
    var pq:Object=byId[int(win.pickerView.getChildAt(i).name)];
    if(prev!=null && prev.branch==pq.branch && (pq.row<prev.row || pq.row==prev.row && pq.column<=prev.column)) inOrder=false;
    prev=pq;order.push(pq.id);
   }
   check(inOrder && order.indexOf(314)<order.indexOf(301),"the icons in the tree's order (row I left to right, then row II): "+order.join(","));
   trace("SKILLBUILDS picker order "+order.join(","));
   check(asks.length==2,"no build asked by it");
   cells["104"].dispatchEvent(new MouseEvent(MouseEvent.CLICK));
   check(win.pickerView==null,"closed by the pick");
   check(iconAsks.join(",")=="1:104","asked build 2's icon: "+iconAsks.join(","));
   check(Builds.icon(1)==104,"shown at once");
   rows[1]="S;2;104;201.3";
   list(1,9,1);
   check(Builds.icon(1)==104 && hasIcon(1),"kept by the answer");
   click(0,true);
   check(win.pickerView!=null && asks.length==2,"a right click opens another build's icons, choosing nothing");
   win.closePicker();
   click(1,true);
   for(i=0;i<win.pickerView.numChildren;i++) cells[win.pickerView.getChildAt(i).name]=win.pickerView.getChildAt(i);
   cells["104"].dispatchEvent(new MouseEvent(MouseEvent.CLICK));
   check(iconAsks.join(",")=="1:104,1:0","the pick again is none: "+iconAsks.join(","));
   rows[1]="S;2;0;201.3";
   list(1,9,1);
   check(Builds.icon(1)==0 && hasIcon(1),"the most-ranked skill's again");

   stage_="points not confirmed";
   win.skillsTabPage.selectedIndex=1;win.skillsTabPage.selectedIndex=0;
   click(0);
   check(asks.join(",")=="1,2,0","build 1 asked: "+asks.join(","));
   var skill:Object=null;
   for each(r in renderers()) if(r.data.id==102) skill=r;
   if(skill) {
    skill.validateNow();skill.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OVER));
    var e:Object=new Ex(MouseEvent.CLICK);e.buttonIdx=0;skill.dispatchEvent(e);
    check(win.btn_cancel.enabled,"a point pending");
   }
   server({101:5,102:1});
   list(0,7,0);
   click(1);
   check(ranks()=="201:3" && !win.btn_cancel.enabled,"build 2, the pending point dropped: "+ranks());
   server({201:3});
   list(1,7,1);

   stage_="the rows";
   var parsed:Object=Builds.parseRows(["S;1;0;101.5,102.1","S;2;209;","S;3;0;301.1,302.2","S;3;0;303.3","S;4;0;","S;5;0;501.1","S;9;0;101.1","X;1;0;101.1"]);
   check(parsed.ranks.length==5 && parsed.icons[1]==209 && parsed.icons[0]==0,"five builds, their icons");
   check(parsed.ranks[2]["301"]==1 && parsed.ranks[2]["303"]==3 && parsed.ranks[4]["501"]==1,"a long build in two rows");

   stage_="every language";
   for each(var lang:String in HarnessText.LANGUAGES) {
    Text.setData(HarnessText.DATA[lang]);
    list(1,0,-1);
    var tip:String=button(1).data.name;
    check(tip.indexOf("st_srp")<0 && tip.indexOf("%")<0 && tip.indexOf("2")>=0 && tip.indexOf("3")>=0,lang+": the tip "+tip);
    trace("SKILLBUILDS "+lang+" "+tip);
   }
   Text.setData(HarnessText.DATA["english"]);
   rows[1]="S;2;104;201.3";
   list(1,0,-1);
   win.skillsTabPage.selectedIndex=1;
  }
  private function finish():void {
   trace("SKILLBUILDS RESULT "+(failures.length ? "fail: "+failures.join("; ") : "pass"));
   fscommand("quit");
  }
 }
}

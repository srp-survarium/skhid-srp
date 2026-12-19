package {
 import flash.display.*;
 import flash.events.*;
 import flash.geom.*;
 import flash.net.*;
 import flash.system.*;
 import flash.text.*;
 import flash.utils.*;
 // The skills window's set points (set-skill-points.md): the lobby movie's own SrvCharWindow on the
 // survival, technical and artefact trees' first rows, the owner's test account of 2026-12-19 (level
 // 32, 22 own points spent, set points in the three trees from three kits, the technical tree's five
 // spent in its row I: "I spent green ones on lvl1 (5)"), the presets list's `T;` and `P;` rows as
 // srp sends them, the exe's own ranks as fill_char_info gives them. On the technical tab it spends
 // every free point: own points in the rows the set's five open, a set point taken back and spent
 // again after the own, last. Then the survival tab. The kit panel's set card (KitSetBonus) of a set of
 // each tree draws its skill points' line. The texts are the game's: srp's own under their names, as
 // the exe gives them to the lobby (harness_text.py); a key the movie is not given reads "#key" here
 // as in the game. Traces SETPOINTS lines, `SETPOINTS shot <name>` when a capture is due, and
 // `SETPOINTS RESULT pass|fail: ...`.
 public class SetPointsHarness extends Sprite {
  private var loader:Loader = new Loader();
  private var failures:Array = [];
  private var domain:ApplicationDomain;
  private var stage_:String = "";
  private var win:Object;
  private var Ex:Class;
  public function SetPointsHarness() {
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
   trace("SETPOINTS shot technical");
   later(2500,function():void {
    stage_="the survival tab";
    win.skillsTabPage.selectedIndex=2;
    report();
    // Row I's own point and five set points open row II (three asked), whoever paid.
    for each(var r:Object in renderers()) {
     if(r.data.id==311 || r.data.id==312) check(r.enabled,"row II open: "+r.data.id);
    }
    trace("SETPOINTS shot survival");
    later(2500,finish);
   });
  }
  private function prop(id:int,branch:int,column:int,row:int,ranks:int,needs:int):Object {
   var texts:Array=[];
   for(var k:int=0;k<=ranks;k++) texts.push("rank "+k);
   return {id:id,branch:branch,max_value:ranks,name:"skill "+id,description_1:"d",description_2:texts,icon:(id%10),
    column:column,row:row,antiskills:[],branch_points:needs};
  }
  private function renderers():Array {
   var Renderer:Class=domain.getDefinition("SrvSkillRendererCh") as Class;
   var out:Array=[];
   for(var i:int=0;i<win.numChildren;i++) {
    var c:Object=win.getChildAt(i);
    if(!(c is DisplayObjectContainer)) continue;
    for(var j:int=0;j<c.numChildren;j++) {var r:Object=c.getChildAt(j);if(r is Renderer && r.data && r.parent) out.push(r);}
   }
   return out;
  }
  private function renderer(id:int):Object {
   for each(var r:Object in renderers()) if(r.data.id==id) return r;
   failures.push(stage_+": no skill "+id);
   return null;
  }
  // A click on skill `id` (`right`: a point taken back); its ranks after it, own and set.
  private function click(id:int,right:Boolean=false):String {
   var r:Object=renderer(id);
   if(r==null) return "none";
   r.validateNow();r.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OVER));
   var e:Object=new Ex(MouseEvent.CLICK);e.buttonIdx=right ? 1 : 0;r.dispatchEvent(e);
   r.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OUT));
   return (int(r.data.newValue)-int(r.data.newSetValue))+"+"+int(r.data.newSetValue);
  }
  private function points():int {return int(win.points_aviable);}
  private function label():TextField {return DisplayObjectContainer(win).getChildByName("setPoints") as TextField;}
  private function icon():DisplayObject {return DisplayObjectContainer(win).getChildByName("setPointsIcon");}
  private function report():void {
   var l:TextField=label();
   var i:DisplayObject=icon();
   var box:Function=function(o:DisplayObject):Rectangle {return o.getBounds(DisplayObject(win));};
   trace("SETPOINTS "+stage_+" label "+(l ? l.visible+" '"+l.text+"' "+box(l) : "none")+" icon "+(i ? i.visible+" "+box(i)+" "+(i is Bitmap && Bitmap(i).bitmapData!=null) : "none")
    +" points "+win.point_available_value.text+" "+box(win.point_available_value));
   for each(var r:Object in renderers()) trace("SETPOINTS "+stage_+" skill "+r.data.id+" "+r.data.newValue+"/"+r.data.maxValue+" set "+r.data.newSetValue+" enabled "+r.enabled);
  }
  private function run():void {
   // The survival tree's row I (342, 302, 324) and row II (311, 312); the technical's row I (401..404)
   // and row II (411, 412); the artefact tree's rows I to III. Rows as the players' trees have them.
   var props:Array=[prop(201,1,1,1,3,0),prop(204,1,2,1,3,0),prop(208,1,3,2,5,5),prop(209,1,4,2,5,5),
    prop(342,2,2,1,1,0),prop(302,2,3,1,2,0),prop(324,2,4,1,3,0),prop(311,2,2,2,3,3),prop(312,2,3,2,3,3),
    prop(401,3,3,1,3,0),prop(402,3,1,1,3,0),prop(403,3,4,1,2,0),prop(404,3,2,1,2,0),prop(411,3,3,2,3,4),prop(412,3,2,2,1,4),
    prop(413,3,1,2,2,4),prop(414,3,4,2,2,4),prop(422,3,1,3,1,8),prop(423,3,2,3,1,8),prop(431,3,3,3,3,8),
    prop(501,4,2,1,3,0),prop(502,4,3,1,5,0),prop(503,4,1,1,1,0),prop(512,4,3,2,5,5),prop(513,4,4,2,1,5),
    prop(521,4,2,3,1,10),prop(522,4,3,3,1,10),prop(523,4,1,3,4,10),prop(534,4,4,3,1,10)];
   var Window:Class=domain.getDefinition("SrvCharWindow") as Class;
   var Renderer:Class=domain.getDefinition("SrvSkillRendererCh") as Class;
   var Builds:Object=domain.getDefinition("survarium.char.SkillBuilds");
   var Text:Object=domain.getDefinition("survarium.data.LocalizationData");
   Ex=domain.getDefinition("scaleform.gfx.MouseEventEx") as Class;
   Text.setData(HarnessText.DATA["english"]);
   // The lobby's modifiers atlas, as LobbyMenu makes it: the pool's icon is a cell of it.
   var Icons:Class=domain.getDefinition("survarium.data.IconContainer") as Class;
   var Sheet:Class=domain.getDefinition("LobbyMenu_ModifierIcons") as Class;
   new Icons("modifiers",38,38,new Sheet(),true,0,0,0,false);
   var level:int=32;
   var own:Object={201:3,204:3,208:5,209:4,342:1,502:5,512:1};
   stage_="window";win=new Window();win.registerRenderer(Renderer);addChild(DisplayObject(win));
   var layer:Sprite=new Sprite();
   domain.getDefinition("survarium.controls.Transient").layer=layer;
   win.init(new Event(Event.RENDER));
   var w:Number=stage.stageWidth, h:Number=stage.stageHeight;
   var scale:Number=w/h<1.85 ? w/1920 : h/1080;
   win.scaleX=win.scaleY=scale;win.x=Math.round(40*scale);win.y=Math.round(90*scale);
   addChild(layer);
   win.fillSkillsProperties(props);
   var values:Array=[];var spent:int=0;var branches:Array=[0,0,0,0,0];
   for each(var p:Object in props) {var v:int=int(own[p.id]||0);values.push({id:p.id,value:v});spent+=v;branches[p.branch]+=v;}
   win.fillSkills(values);
   win.setData({points_available:level-spent});
   win.fillSkillsProgress([{points:branches[0]},{points:branches[1]},{points:branches[2]},{points:branches[3]},{points:branches[4]}]);
   // srp's list as the test server sent it, the pools a row each.
   var rows:Array=["S;1;0;201.3,204.3,208.5,209.4,342.1,502.5,512.1","T;1;302.2,324.3,401.3,404.2,501.3,513.1,534.1",
    "S;2;0;","S;3;0;","S;4;0;","S;5;0;","P;3:5:1:st_srp_set_pathfinder:46","P;5:5:2:st_srp_set_firefighter:48","P;4:5:4:st_srp_set_shturm:47"];
   Builds.take(Builds.parseRows(rows),0,0,-1);
   check(Builds.pool(4)!=null && Builds.pool(4).points==5,"the technical pool read");
   check(Builds.pool(5)!=null && Builds.pool(5).icon==48,"the anomalies pool's icon 48: "+(Builds.pool(5) ? Builds.pool(5).icon : "none"));
   stage_="the technical tab";
   win.skillsTabPage.selectedIndex=3;
   report();
   var l:TextField=label();
   check(l!=null && l.visible && l.text.indexOf("0 / 5")>=0 && l.text.indexOf("Profile 3")>=0,"the label: "+(l ? l.text : "none"));
   check(icon()!=null && icon().visible,"the icon shown");
   // Clear of the points to spend and their words, inside the window.
   var lb:Rectangle=l.getBounds(DisplayObject(win));
   var words:Rectangle=win.point_available.getBounds(DisplayObject(win));
   var value:Rectangle=win.point_available_value.getBounds(DisplayObject(win));
   var drawn:Number=words.x+(words.width-win.point_available.textWidth)/2+win.point_available.textWidth;
   check(lb.left>=Math.max(value.x+win.point_available_value.textWidth,drawn) && lb.right<=575,"the label clear of the points: "+lb+" words end "+drawn);
   if(icon()!=null) check(icon().getBounds(DisplayObject(win)).left>=drawn,"the icon clear of the points: "+icon().getBounds(DisplayObject(win)));
   check(points()==10,"ten own points to spend: "+points());
   // The set's five in row I open row II (four asked) for own points; row III (eight) not yet.
   check(renderer(411).enabled && renderer(412).enabled && renderer(413).enabled,"row II open");
   check(!renderer(422).enabled,"row III closed");
   // Every own point, in rows II and III: each click an own point.
   var clicks:Array=[[411,"1+0"],[411,"2+0"],[411,"3+0"],[412,"1+0"],[413,"1+0"],[413,"2+0"],[422,"1+0"],[423,"1+0"],[431,"1+0"],[431,"2+0"]];
   for each(var c:Array in clicks) {var got:String=click(c[0]);check(got==c[1],"own point in "+c[0]+": "+got);}
   check(points()==0,"the own points spent: "+points());
   check(l.text.indexOf("0 / 5")>=0,"the set's still spent: "+l.text);
   check(click(402)=="0+0","no point left to spend in 402");
   // A set point taken back from row I (row II keeps its four, row III its eight), an own one from
   // row III; then a click spends the own point, the next the set's.
   check(click(404,true)=="0+1","a set point back from 404 first");
   check(l.text.indexOf("1 / 5")>=0,"the label counts it back: "+l.text);
   check(click(431,true)=="1+0" && points()==1,"an own point back from 431: "+points());
   check(click(402)=="1+0" && points()==0,"the own point spent first");
   check(click(402)=="1+1" && l.text.indexOf("0 / 5")>=0,"then the set's: "+l.text);
   check(points()==0,"every point spent: "+points());
   report();
   setCards();
  }
  // A set card of a set of each tree that gives points (made up: two pieces, five points): its last
  // line is the tree's skill points, named by a text the movie has (the owner's test, 2026-12-19:
  // "#st_engineering_skills_label", the skills tab's name, which the exe hands only to the tabs).
  private function setCards():void {
   stage_="the set card";
   var Sets:Object=domain.getDefinition("survarium.data.Sets");
   var Pieces:Object=domain.getDefinition("survarium.data.ArmourSets");
   var Card:Class=domain.getDefinition("survarium.player.KitSetBonus") as Class;
   for(var tree:int=3;tree<=5;tree++) {
    var key:String="harness_"+tree;
    var a:String=String(9000+tree*10), b:String=String(9001+tree*10);
    Sets.pieces[key]=a+" "+b;Sets.tree[key]=String(tree);Sets.points[key]="5";Sets.icon[key]=String(43+tree);
    Pieces.set[a]=key;Pieces.slot[a]="2";Pieces.set[b]=key;Pieces.slot[b]="4";
    var panel:Sprite=new Sprite();var head:Sprite=new Sprite();
    head.graphics.beginFill(0);head.graphics.drawRect(100,0,60,60);head.graphics.endFill();panel.addChild(head);
    var card:Object=new Card(panel,head,0);
    card.showWorn([uint(a),uint(b)]);
    var rows:Array=card.rows();
    var line:Object=rows.length ? rows[rows.length-1] : null;
    var label:String=line ? String(line.label) : "";
    trace("SETPOINTS set card of tree "+tree+": "+label+" | "+(line ? line.value : "none"));
    check(label!="" && label.indexOf("#")<0 && String(line.value).indexOf("+5")>=0,"tree "+tree+"'s line: '"+label+"'");
   }
  }
  private function finish():void {
   trace("SETPOINTS RESULT "+(failures.length ? "fail: "+failures.join("; ") : "pass"));
   fscommand("quit");
  }
 }
}

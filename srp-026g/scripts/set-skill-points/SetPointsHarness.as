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
 // again after the own, last. Then the survival tab; the points bar in three states (no set points,
 // the set's unspent, some spent); the kit panel's set card (KitSetBonus) of a set of each tree, its
 // skill points' line with the tree's tab emblem; the bar in every language, which must fit between
 // its corner ornaments. The texts are the game's: srp's own under their names and the stock ones a
 // harness names (points_aviable), as the exe gives them to the lobby (harness_text.py); a key the
 // movie is not given reads "#key" here as in the game. Runs on the movie before the tab emblems too
 // (its pictures; its checks are this movie's). Traces SETPOINTS lines, `SETPOINTS shot <name>` when
 // a capture is due, and `SETPOINTS RESULT pass|fail: ...`.
 public class SetPointsHarness extends Sprite {
  private var loader:Loader = new Loader();
  private var failures:Array = [];
  private var domain:ApplicationDomain;
  private var stage_:String = "";
  private var win:Object;
  private var Ex:Class;
  private var Text:Object;
  private var Builds:Object;
  private var layer:Sprite = new Sprite();
  // The movie draws a tree's set points with its tab's emblem (TreeEmblem); the one before drew a cell.
  private var emblems:Boolean;
  private static const LEVEL:int = 32;
  private static const OWN:Object = {201:3,204:3,208:5,209:4,342:1,502:5,512:1};
  // The pools as the test server sent them, a row each: tree, points, kits, set, and before the
  // emblems the cell of the tree's icon.
  private static const POOLS:Array = [[3,1,"st_srp_set_pathfinder",46],[5,2,"st_srp_set_firefighter",48],[4,4,"st_srp_set_shturm",47]];
  public function SetPointsHarness() {
   loader.contentLoaderInfo.addEventListener(Event.INIT,function(e:Event):void {loaded();});
   loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void {e.preventDefault();failures.push("uncaught "+e.error);});
   loader.load(new URLRequest("lobby_menu.swf"),new LoaderContext(false,new ApplicationDomain()));
  }
  private function check(value:Boolean,label:String):void {if(!value) failures.push(stage_+": "+label);}
  private function later(ms:int,then:Function):void {
   var t:Timer=new Timer(ms,1);
   t.addEventListener(TimerEvent.TIMER_COMPLETE,function(e:Event):void {try {then();} catch(err:Error) {failures.push("at "+stage_+": "+err+" "+err.getStackTrace());finish();}});
   t.start();
  }
  private function loaded():void {
   try {
    domain=loader.contentLoaderInfo.applicationDomain;
    emblems=domain.hasDefinition("survarium.char.TreeEmblem");
    Builds=domain.getDefinition("survarium.char.SkillBuilds");
    Text=domain.getDefinition("survarium.data.LocalizationData");
    Ex=domain.getDefinition("scaleform.gfx.MouseEventEx") as Class;
    language("english");
    // The lobby's modifiers atlas, as LobbyMenu makes it: the set card's other lines' icons.
    var Icons:Class=domain.getDefinition("survarium.data.IconContainer") as Class;
    var Sheet:Class=domain.getDefinition("LobbyMenu_ModifierIcons") as Class;
    new Icons("modifiers",38,38,new Sheet(),true,0,0,0,false);
    domain.getDefinition("survarium.controls.Transient").layer=layer;
    spendAll();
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
    later(2500,function():void {bars(0);});
   });
  }
  // The texts of `lang` as the exe gives them to the lobby: srp's own and the stock ones named.
  private function language(lang:String):void {
   var data:Object={};
   for(var key:String in HarnessText.DATA[lang]) data[key]=HarnessText.DATA[lang][key];
   for(key in HarnessText.STOCK[lang]) data[key]=HarnessText.STOCK[lang][key];
   Text.setData(data);
  }
  private function pool(tree:int):String {
   for each(var p:Array in POOLS) if(p[0]==tree) return "P;"+p[0]+":5:"+p[1]+":"+p[2]+(emblems ? "" : ":"+p[3]);
   return null;
  }
  // srp's list: the own ranks, set ranks `set`, the pools of `trees`.
  private function rows(set:String,trees:Array):Array {
   var out:Array=["S;1;0;201.3,204.3,208.5,209.4,342.1,502.5,512.1","T;1;"+set,"S;2;0;","S;3;0;","S;4;0;","S;5;0;"];
   for each(var tree:int in trees) out.push(pool(tree));
   return out;
  }
  private function prop(id:int,branch:int,column:int,row:int,ranks:int,needs:int):Object {
   var texts:Array=[];
   for(var k:int=0;k<=ranks;k++) texts.push("rank "+k);
   return {id:id,branch:branch,max_value:ranks,name:"skill "+id,description_1:"d",description_2:texts,icon:(id%10),
    column:column,row:row,antiskills:[],branch_points:needs};
  }
  // A new window of the account with srp's list `list`, on the technical tab (the one before taken away).
  private function window(list:Array):void {
   // The survival tree's row I (342, 302, 324) and row II (311, 312); the technical's rows I to III;
   // the artefact tree's rows I to III. Rows as the players' trees have them.
   var props:Array=[prop(201,1,1,1,3,0),prop(204,1,2,1,3,0),prop(208,1,3,2,5,5),prop(209,1,4,2,5,5),
    prop(342,2,2,1,1,0),prop(302,2,3,1,2,0),prop(324,2,4,1,3,0),prop(311,2,2,2,3,3),prop(312,2,3,2,3,3),
    prop(401,3,3,1,3,0),prop(402,3,1,1,3,0),prop(403,3,4,1,2,0),prop(404,3,2,1,2,0),prop(411,3,3,2,3,4),prop(412,3,2,2,1,4),
    prop(413,3,1,2,2,4),prop(414,3,4,2,2,4),prop(422,3,1,3,1,8),prop(423,3,2,3,1,8),prop(431,3,3,3,3,8),
    prop(501,4,2,1,3,0),prop(502,4,3,1,5,0),prop(503,4,1,1,1,0),prop(512,4,3,2,5,5),prop(513,4,4,2,1,5),
    prop(521,4,2,3,1,10),prop(522,4,3,3,1,10),prop(523,4,1,3,4,10),prop(534,4,4,3,1,10)];
   if(win!=null && win.parent!=null) removeChild(DisplayObject(win));
   var Window:Class=domain.getDefinition("SrvCharWindow") as Class;
   win=new Window();win.registerRenderer(domain.getDefinition("SrvSkillRendererCh") as Class);addChildAt(DisplayObject(win),0);
   win.init(new Event(Event.RENDER));
   var w:Number=stage.stageWidth, h:Number=stage.stageHeight;
   var scale:Number=w/h<1.85 ? w/1920 : h/1080;
   win.scaleX=win.scaleY=scale;win.x=Math.round(40*scale);win.y=Math.round(90*scale);
   if(layer.parent==null) addChild(layer);
   win.fillSkillsProperties(props);
   var values:Array=[];var spent:int=0;var branches:Array=[0,0,0,0,0];
   for each(var p:Object in props) {var v:int=int(OWN[p.id]||0);values.push({id:p.id,value:v});spent+=v;branches[p.branch]+=v;}
   win.fillSkills(values);
   win.setData({points_available:LEVEL-spent});
   win.fillSkillsProgress([{points:branches[0]},{points:branches[1]},{points:branches[2]},{points:branches[3]},{points:branches[4]}]);
   Builds.take(Builds.parseRows(list),0,0,-1);
   win.skillsTabPage.selectedIndex=2;
   win.skillsTabPage.selectedIndex=3;
  }
  private function spendAll():void {
   stage_="window";
   // As the test server sent it: the technical tree's five in its row I.
   window(rows("302.2,324.3,401.3,404.2,501.3,513.1,534.1",[3,5,4]));
   check(Builds.pool(4)!=null && Builds.pool(4).points==5,"the technical pool read");
   stage_="the technical tab";
   report();
   check(points()==10,"ten own points to spend: "+points());
   // The set's five in row I open row II (four asked) for own points; row III (eight) not yet.
   check(renderer(411).enabled && renderer(412).enabled && renderer(413).enabled,"row II open");
   check(!renderer(422).enabled,"row III closed");
   // Every own point, in rows II and III: each click an own point.
   var clicks:Array=[[411,"1+0"],[411,"2+0"],[411,"3+0"],[412,"1+0"],[413,"1+0"],[413,"2+0"],[422,"1+0"],[423,"1+0"],[431,"1+0"],[431,"2+0"]];
   for each(var c:Array in clicks) {var got:String=click(c[0]);check(got==c[1],"own point in "+c[0]+": "+got);}
   check(points()==0,"the own points spent: "+points());
   check(setLeft()=="0 / 5","the set's still spent: "+setLeft());
   check(click(402)=="0+0","no point left to spend in 402");
   // A set point taken back from row I (row II keeps its four, row III its eight), an own one from
   // row III; then a click spends the own point, the next the set's.
   check(click(404,true)=="0+1","a set point back from 404 first");
   check(setLeft()=="1 / 5","the bar counts it back: "+setLeft());
   check(click(431,true)=="1+0" && points()==1,"an own point back from 431: "+points());
   check(click(402)=="1+0" && points()==0,"the own point spent first");
   check(click(402)=="1+1" && setLeft()=="0 / 5","then the set's: "+setLeft());
   check(points()==0,"every point spent: "+points());
   report();
  }
  // The points bar in each state, a window each: no set points, the set's unspent, two of five spent.
  private static const BARS:Array = [["none","302.2,324.3,501.3,513.1,534.1",[]],["unspent","302.2,324.3,501.3,513.1,534.1",[3,5,4]],
   ["spent","302.2,324.3,401.2,501.3,513.1,534.1",[3,5,4]]];
  private function bars(at:int):void {
   if(at>=BARS.length) {cards();return;}
   stage_="the bar, "+BARS[at][0];
   window(rows(BARS[at][1],BARS[at][2]));
   later(1500,function():void {
    reportBar();
    if(emblems) {
     var shown:Boolean=at>0;
     check(setValue()!=null && setValue().visible==shown,"the set counter "+(shown ? "shown" : "hidden"));
     if(at==1) check(setLeft()=="5 / 5","unspent: "+setLeft());
     if(at==2) check(setLeft()=="3 / 5","two spent: "+setLeft());
     if(at==0) check(win.point_available_value.x==stockValueX && win.point_available.x==stockLabelX,"the bar as stock");
     if(at>0) fits("english");
    }
    trace("SETPOINTS shot bar-"+BARS[at][0]);
    later(2500,function():void {if(at==2) withEmblem(); else bars(at+1);});
   });
  }
  // The set counter tried with its tree's emblem before its number (the bar's grey, the number's
  // height): a picture to judge by, which the movie does not draw.
  private function withEmblem():void {
   var v:TextField=setValue(), l:TextField=setLabel();
   if(emblems) {
   var side:Number=Math.round(v.height*0.8);
   var grey:ColorTransform=new ColorTransform(0xB4/255,0xB4/255,0xB4/255);
   var emblem:DisplayObject=domain.getDefinition("survarium.char.TreeEmblem").fitted(4,new Rectangle(v.x+2,v.y+(v.height-side)/2,side,side),grey);
   DisplayObjectContainer(win).addChild(emblem);
   v.x+=side+6;l.x+=side+6;
   }
   trace("SETPOINTS shot bar-emblem");
   later(2500,function():void {bars(3);});
  }
  // The stock counter's places, taken from the window without set points (the first bar).
  private var stockValueX:Number = NaN;
  private var stockLabelX:Number = NaN;
  private function setValue():TextField {return DisplayObjectContainer(win).getChildByName("setPointsValue") as TextField;}
  private function setLabel():TextField {return DisplayObjectContainer(win).getChildByName("setPointsLabel") as TextField;}
  // The set counter's text: "0 / 5" (the movie before: its label's numbers).
  private function setLeft():String {
   var v:TextField=setValue();
   if(v!=null) return v.visible ? v.text : "hidden";
   var old:TextField=DisplayObjectContainer(win).getChildByName("setPoints") as TextField;
   var found:Array=old!=null ? old.text.match(/\d+ \/ \d+/) : null;
   return found!=null ? found[0] : "none";
  }
  // Where a field's text is drawn, in the window's space.
  private function drawn(field:TextField):Rectangle {
   var box:Rectangle=field.getBounds(DisplayObject(win));
   var left:Number=box.x+2;
   var align:String=field.getTextFormat().align;
   if(field.autoSize==TextFieldAutoSize.NONE && align==TextFormatAlign.RIGHT) left=box.right-2-field.textWidth;
   else if(field.autoSize==TextFieldAutoSize.NONE && align==TextFormatAlign.CENTER) left=box.x+(box.width-field.textWidth)/2;
   return new Rectangle(left,box.y,field.textWidth,box.height);
  }
  private function fieldText(name:String,field:TextField):String {
   if(field==null) return name+" none";
   var f:TextFormat=field.getTextFormat();
   return name+" '"+field.text+"' at "+field.getBounds(DisplayObject(win))+" drawn "+drawn(field)+" font "+f.font+" "+f.size+" #"+uint(f.color).toString(16)
    +" "+f.align+" bold "+f.bold+" auto "+field.autoSize+" filters "+field.filters.length+" visible "+field.visible;
  }
  private function reportBar():void {
   if(isNaN(stockValueX)) {stockValueX=win.point_available_value.x;stockLabelX=win.point_available.x;}
   trace("SETPOINTS "+stage_+" "+fieldText("points",win.point_available_value));
   trace("SETPOINTS "+stage_+" "+fieldText("label",win.point_available));
   trace("SETPOINTS "+stage_+" "+fieldText("set value",setValue()));
   trace("SETPOINTS "+stage_+" "+fieldText("set label",setLabel()));
   var tabs:Object=win.skillsTabPage;
   trace("SETPOINTS "+stage_+" tabs at "+tabs.x+" width "+5*tabs.buttonWidth);
  }
  // The bar's room between its corner ornaments (the tabs' row is as wide as the bar).
  private static const ORNAMENT:Number = 40;
  // The two counters inside the bar, clear of its ornaments, the set's right of the own, apart.
  private function fits(lang:String):void {
   var tabs:Object=win.skillsTabPage;
   var left:Number=tabs.x+ORNAMENT, right:Number=tabs.x+5*tabs.buttonWidth-ORNAMENT;
   var own:Rectangle=drawn(win.point_available_value).union(drawn(win.point_available));
   var set:Rectangle=drawn(setValue()).union(drawn(setLabel()));
   trace("SETPOINTS fit "+lang+" own "+Math.round(own.left)+".."+Math.round(own.right)+" set "+Math.round(set.left)+".."+Math.round(set.right)+" room "+left+".."+right);
   check(own.left>=left && set.right<=right && set.left>own.right+12,lang+": the counters "+own+" "+set+" in "+left+".."+right);
  }
  // The set card of a set of each tree that gives points (made up: two pieces, five points), as the
  // kit panel shows it on hover (WeightTipRenderer): its last line the tree's skill points, named by a
  // text the movie has, with the tree's tab emblem (the owner's test, 2026-12-19:
  // "#st_engineering_skills_label"; 2026-12-20: "we already have skill icons in skill tree").
  private function cards():void {
   stage_="the set card";
   var Sets:Object=domain.getDefinition("survarium.data.Sets");
   var Pieces:Object=domain.getDefinition("survarium.data.ArmourSets");
   var Card:Class=domain.getDefinition("survarium.player.KitSetBonus") as Class;
   var Renderer:Class=domain.getDefinition("survarium.player.WeightTipRenderer") as Class;
   var w:Number=stage.stageWidth, h:Number=stage.stageHeight;
   var scale:Number=w/h<1.85 ? w/1920 : h/1080;
   var shown:Array=[];
   for(var tree:int=3;tree<=5;tree++) {
    var key:String="harness_"+tree;
    var a:String=String(9000+tree*10), b:String=String(9001+tree*10);
    Sets.pieces[key]=a+" "+b;Sets.tree[key]=String(tree);Sets.points[key]="5";
    if(Sets.icon!=undefined) Sets.icon[key]=String(43+tree);
    Pieces.set[a]=key;Pieces.slot[a]="2";Pieces.set[b]=key;Pieces.slot[b]="4";
    var panel:Sprite=new Sprite();var head:Sprite=new Sprite();
    head.graphics.beginFill(0);head.graphics.drawRect(100,0,60,60);head.graphics.endFill();panel.addChild(head);
    var card:Object=new Card(panel,head,0);
    card.showWorn([uint(a),uint(b)]);
    var rows:Array=card.rows();
    var line:Object=rows.length ? rows[rows.length-1] : null;
    var label:String=line ? String(line.label) : "";
    trace("SETPOINTS set card of tree "+tree+": "+label+" | "+(line ? line.value : "none")+" | tree "+(line ? line.tree : "none")+" icon "+(line ? line.icon : "none"));
    check(label!="" && label.indexOf("#")<0 && String(line.value).indexOf("+5")>=0,"tree "+tree+"'s line: '"+label+"'");
    if(emblems) check(line!=null && line.tree==tree,"tree "+tree+"'s line shows its tab's emblem");
    var drawnCard:Object=new Renderer();
    drawnCard.data={effects:card};
    drawnCard.scaleX=drawnCard.scaleY=scale;
    drawnCard.x=Math.round(720*scale);drawnCard.y=Math.round((60+(tree-3)*300)*scale);
    addChild(DisplayObject(drawnCard));
    shown.push(drawnCard);
   }
   waitCards(shown,0);
  }
  private function waitCards(shown:Array,tries:int):void {
   var ready:Boolean=true;
   for each(var c:Object in shown) if(c.alpha<1) ready=false;
   if(!ready && tries<20) {later(250,function():void {waitCards(shown,tries+1);});return;}
   check(ready,"the cards laid out");
   trace("SETPOINTS shot cards");
   later(2500,function():void {
    for each(var c:Object in shown) removeChild(DisplayObject(c));
    languages();
   });
  }
  // Every language's bar with set points (some spent) fits between its ornaments.
  private function languages():void {
   if(!emblems) {finish();return;}
   stage_="the languages";
   window(rows(BARS[2][1],BARS[2][2]));
   for each(var lang:String in HarnessText.LANGUAGES) {
    language(lang);
    win.skillsTabPage.selectedIndex=2;
    win.skillsTabPage.selectedIndex=3;
    fits(lang);
   }
   language("english");
   finish();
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
  private function report():void {
   trace("SETPOINTS "+stage_+" set "+setLeft()+" points "+win.point_available_value.text);
   for each(var r:Object in renderers()) trace("SETPOINTS "+stage_+" skill "+r.data.id+" "+r.data.newValue+"/"+r.data.maxValue+" set "+r.data.newSetValue+" enabled "+r.enabled);
  }
  private function finish():void {
   trace("SETPOINTS RESULT "+(failures.length ? "fail: "+failures.join("; ") : "pass"));
   fscommand("quit");
  }
 }
}

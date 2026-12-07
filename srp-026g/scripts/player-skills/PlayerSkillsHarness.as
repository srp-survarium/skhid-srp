package {
 import flash.display.*;
 import flash.events.*;
 import flash.geom.*;
 import flash.net.*;
 import flash.system.*;
 import flash.text.*;
 import flash.utils.*;
 // Another player's skills in the lobby (docs/notes/player_gear.md): srp's rows before a `93`
 // (PlayerSkills), the game's "Information about the player" window (SrvMessagePlayerProfile, as
 // LobbyMenu.show_player_info opens it) with its Skills button, and that player's skills window, the
 // lobby movie's own SrvCharWindow read only, beside it. The tree is the harness's own, of the stock
 // tree's shape, given to the own window as the exe gives it. Checks:
 // - the rows: another range passes by, a bad row or count gives nothing, the ranks once to the next `93`;
 // - no window before the exe gave the tree, none for ranks not of the tree, no button without skills;
 // - the button left of Close, the skills window beside the info window, both on the screen;
 // - its ranks, the points spent, each tab, no Confirm, Cancel or reset; a left and a right click on a
 //   skill change nothing and call nothing (HarnessExternal records the exe's calls);
 // - its own close and the button again;
 // - every language's "Points spent" and "Skills" inside their places;
 // - the builds' row read only: the viewed loadout's build alone, nothing taking the mouse, no picker,
 //   no build chosen, no request (SkillBuilds.ask / askIcon recorded), the own window's SkillBuilds
 //   listener left as it was (the window once took it and a list drew the viewer's build in it);
 // - the loadout tabs: one a loadout, the shown one selected, a click asks for that loadout
 //   (MessagePlayerInfo.askLoadout recorded), its answer (showLoadout) puts its kits and its build in.
 // Traces PSKILLS lines, `PSKILLS shot <name>` when a capture is due, `PSKILLS RESULT pass|fail: ...`.
 public class PlayerSkillsHarness extends Sprite {
  private static const LANGUAGES:Array=["english","ukrainian","russian","german","polish","serbian","czech","hungarian","finnish","belarusian","croatian","portuguese"];
  private var loader:Loader=new Loader();
  private var domain:ApplicationDomain;
  private var dictionaries:Object={};
  private var failures:Array=[];
  private var stage_:String="";
  private var step:int=0, wait:int=0;
  private var host:Sprite=new Sprite();
  private var Message:Object, Skills:Object, Window:Object, External:Object, Ex:Class, ButtonEvent:Class, Builds:Object, Info:Object;
  private var asks:Array=[], loadoutAsks:Array=[], ownChanged:Function;
  private var info:Object, viewer:Object;
  private var props:Array;
  // The player's ranks: three branches with points, 52 spent.
  private static const RANKS:Object={101:5,102:5,103:3,111:1,105:2,106:4,107:2,201:5,202:3,211:5,212:5,301:3,302:4,311:2,312:3};
  public function PlayerSkillsHarness() {
   stage.align=StageAlign.TOP_LEFT;stage.scaleMode=StageScaleMode.NO_SCALE;
   graphics.beginFill(0x1B201E);graphics.drawRect(0,0,stage.stageWidth,stage.stageHeight);graphics.endFill();
   loadDictionary(0);
  }
  private function loadDictionary(i:int):void {
   if(i==LANGUAGES.length) {
    loader.contentLoaderInfo.addEventListener(Event.INIT,loaded);
    loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void{e.preventDefault();failures.push("uncaught "+e.error);});
    loader.load(new URLRequest("lobby_menu.swf"),new LoaderContext(false,new ApplicationDomain()));
    return;
   }
   var tsv:URLLoader=new URLLoader();
   tsv.addEventListener(Event.COMPLETE,function(e:Event):void {
    // The texts the exe gives the lobby: a stock key without its `st_`, srp's under its own name.
    var t:Object={};
    for each(var line:String in String(tsv.data).split("\n")) {
     var f:Array=line.split("\t");
     if(f.length!=2 || String(f[0]).indexOf("st_")!=0) continue;
     t[String(f[0]).substr(3)]=f[1];
     if(String(f[0]).indexOf("st_srp_")==0) t[f[0]]=f[1];
    }
    dictionaries[LANGUAGES[i]]=t;
    loadDictionary(i+1);
   });
   tsv.load(new URLRequest(LANGUAGES[i]+".tsv"));
  }
  private function C(name:String):Class {return domain.getDefinition(name) as Class;}
  private function check(ok:Boolean,why:String):void {if(!ok) failures.push(stage_+": "+why);}
  private function say(text:String):void {trace("PSKILLS "+text);}
  private function language(name:String):void {domain.getDefinition("survarium.data.LocalizationData").setData(dictionaries[name]);}
  private function prop(id:int,branch:int,column:int,row:int,ranks:int,needs:int,anti:Array):Object {
   var texts:Array=[];
   for(var k:int=0;k<=ranks;k++) texts.push("Rank "+k+" of skill "+id);
   return {id:id,branch:branch,max_value:ranks,name:"Skill "+id,description_1:"",description_2:texts,icon:(id%100)%8+1,
    column:column,row:row,antiskills:anti,branch_points:needs};
  }
  // A branch of the stock shape: rows open at 0, 5, 10, 15 and 20 of its points.
  private function branch(b:int):Array {
   var base:int=(b+1)*100;
   return [prop(base+1,b,1,1,5,0,[]),prop(base+2,b,2,1,5,0,[]),prop(base+4,b,3,1,5,0,[]),
    prop(base+3,b,1,2,3,5,[]),prop(base+11,b,2,2,5,5,[base+13]),prop(base+13,b,3,2,5,5,[base+11]),
    prop(base+12,b,4,2,5,5,[]),prop(base+5,b,1,3,3,10,[]),prop(base+6,b,2,3,5,10,[]),
    prop(base+7,b,1,4,3,15,[]),prop(base+8,b,2,4,1,15,[]),prop(base+9,b,1,5,1,20,[])];
  }
  private function rows(names:Array):Array {
   var out:Array=[];
   for(var i:int=0;i<names.length;i++) out.push({place:Skills.PLACE+i,nickname:names[i],rating:0,change:0});
   return out;
  }
  private function ranksRows():Array {
   var entries:Array=[];
   for(var id:String in RANKS) entries.push(id+"."+RANKS[id]);
   entries.sort();
   return rows(["G2;"+entries.length+";2;1.1.101,2.3.0",entries.slice(0,8).join(","),entries.slice(8).join(",")]);
  }
  private function spent():int {var n:int=0;for each(var v:int in RANKS) n+=v;return n;}
  private function kits():Array {
   var out:Array=[];
   for(var i:int=0;i<3;i++) out.push({profileId:7000+i,name:"Kit "+(i+1),level:12,state:0,items:[],item_slots:3,artifact_slots:1});
   return out;
  }
  private function show(skills:Object):Object {
   return Message.showMessage("player_info",{nickname:"Sheep",profiles:kits(),skills:skills,inventoryList:inventory},true);
  }
  private var inventory:Object;
  private function loaded(e:Event):void {
   var at:String="the classes";
   try {
    domain=loader.contentLoaderInfo.applicationDomain;
    addChild(loader);
    addChild(host);
    var scale:Number=stage.stageWidth/stage.stageHeight<1.85 ? stage.stageWidth/1920 : stage.stageHeight/1080;
    var Scene:Object=domain.getDefinition("MainScene");Scene.stage=host;Scene.scaleFactor=scale;
    language("english");
    C("scaleform.clik.controls.ToolTip")["tipContainer"]=new Sprite();
    var Container:Class=C("survarium.data.IconContainer");
    for each(var icons:String in ["equipment","consumables","camo","bundles","factionItemIcons"]) new Container(icons,1,1,new BitmapData(1,1,true,0),false,1,0,0,false);
    domain.getDefinition("survarium.controls.SrvContextMenu").registerStage(stage,host);
    External=domain.getDefinition("HarnessExternal");
    Skills=domain.getDefinition("survarium.char.PlayerSkills");
    Window=domain.getDefinition("survarium.char.CharWindow");
    Builds=domain.getDefinition("survarium.char.SkillBuilds");
    Info=domain.getDefinition("survarium.messages.MessagePlayerInfo");
    Builds.ask=function(build:int):void{asks.push("build "+build);};
    Builds.askIcon=function(build:int,skill:int):void{asks.push("icon "+build+" "+skill);};
    Info.askLoadout=function(nickname:String,loadout:int):void{loadoutAsks.push(nickname+" "+loadout);};
    Ex=C("scaleform.gfx.MouseEventEx");
    ButtonEvent=C("scaleform.clik.events.ButtonEvent");
    Message=domain.getDefinition("survarium.controls.Message");
    Message.initStage(host);
    Message.registerBackground(C("BackBlack"));
    Message.setScaleFactor(scale);
    Message.registerMessage("player_info",C("SrvMessagePlayerProfile"));
    props=branch(0).concat(branch(1),branch(2),branch(3),branch(4));
    addEventListener(Event.ENTER_FRAME,tick);
   } catch(err:Error) {finish("setup at "+at+": "+err+" "+err.getStackTrace());}
  }
  private function tick(e:Event):void {
   if(wait>0){wait--;return;}
   try {
    switch(step++) {
     case 0: rowsAndTree();wait=20;break;
     case 1: noSkills();info=show(claimed());wait=40;break;
     case 2: opened();break;
     case 3: say("shot info");wait=90;break;
     case 4: toggle();wait=20;break;
     case 5: beside();break;
     case 6: say("shot skills");wait=90;break;
     case 7: readOnly();break;
     case 8: say("shot tab");wait=90;break;
     case 9: closing();break;
     case 10: buildsReadOnly();break;
     case 11: loadouts();wait=40;break;
     case 12: loadoutShown();break;
     case 13: say("shot loadouts");wait=90;break;
     case 14: loadoutAnswer();wait=20;break;
     case 15: loadoutAnswered();break;
     case 16: if(languages()) step--;wait=2;break;
     default: finish(failures.length ? "fail: "+failures.join("; ") : "pass");
    }
   } catch(err:Error) {finish("at "+stage_+": "+err+" "+err.getStackTrace());}
  }
  private var _claimed:Object;
  private var none:Object;
  private function noSkills():void {
   stage_="no skills";
   check(none!=null && none.stage!=null && none.btnAccept!=null,"the window without skills is open");
   check(none.getChildByName("btnSkills")==null && none.skillsWindow==null,"no Skills button without skills");
   Message.close(none.getMessageId(),true);
  }
  private function claimed():Object {return _claimed;}
  private function rowsAndTree():void {
   stage_="rows";
   check(!Skills.take([{place:2090000000,nickname:"G1;0",rating:0,change:0}]),"another range passes by");
   check(Skills.take(rows(["G2;2;0;","101.5"])) && Skills.claim()==null,"a count the rows do not have: nothing");
   check(Skills.take(rows(["G2;1;0;","101.x"])) && Skills.claim()==null,"a bad entry: nothing");
   check(Skills.take(rows(["G2;2;0;","101.5,101.4"])) && Skills.claim()==null,"a skill twice: nothing");
   check(Skills.take(rows(["G2;1;0;","101.0"])) && Skills.claim()==null,"no points: nothing");
   check(Skills.take(rows(["G1;0"])) && Skills.claim()==null,"another version: nothing");
   check(Skills.take(rows(["G2;0;3;1.1.0,2.2.0"])) && Skills.claim()==null,"a loadout shown not listed: nothing");
   check(Skills.take(rows(["G2;0;1;1.1.0,1.2.0"])) && Skills.claim()==null,"a loadout twice: nothing");
   check(Skills.take(rows(["G2;0;1;1.6.0"])) && Skills.claim()==null,"a build out of range: nothing");
   check(Skills.take(rows(["G2;0;0;1.1.0"])) && Skills.claim()==null,"loadouts with none shown: nothing");
   var empty:Object=Skills.take(rows(["G2;0;0;"])) ? Skills.claim() : null;
   check(empty!=null && empty.ranks.length==0 && empty.shown==0 && empty.loadouts.length==0,"no ranks: an empty list, no loadouts");
   check(Skills.claim()==null,"once");
   check(Skills.take(ranksRows()),"the ranks' rows are taken");
   _claimed=Skills.claim();
   check(_claimed!=null && _claimed.ranks.length==15,"the ranks: "+(_claimed?_claimed.ranks.length:"none"));
   check(_claimed!=null && _claimed.shown==2 && _claimed.loadouts.length==2 && _claimed.loadouts[0].icon==101 && _claimed.loadouts[1].build==3,"the loadouts");
   check(Skills.claim()==null,"given to one `93`");
   stage_="tree";
   check(Window.othersWindow(_claimed.ranks)==null,"no window before the exe gave the tree");
   // The own window, as LobbyMenu gives it the tree, and the viewer's own builds as srp's list gives them.
   var own:Object=new (C("SrvCharWindow"))();own.registerRenderer(C("SrvSkillRendererCh"));own.init(new Event(Event.RENDER));
   check(Builds.changed!=null,"the own window listens to the builds");
   Builds.take({ranks:[{"101":2},{"201":1},{},{},{}],icons:[0,0,0,0,0]},0,0,-1);
   own.fillSkillsProperties(props);
   var names:Array=["physical_skills_name","sniper_skills_name","medicial_skills_name","engineering_skills_name","knowledge_skills_name"];
   var progress:Array=[];
   for(var b:int=0;b<5;b++) progress.push({id:b,name:dictionaries.english[names[b]],points:0});
   own.fillSkillsProgress(progress);
   check(Window.othersWindow([{id:999,value:1}])==null,"no window for a skill the tree has not");
   check(Window.othersWindow([{id:103,value:4}])==null,"no window for more points than the skill takes");
   check(Window.othersWindow(null)==null,"no window without skills");
   none=show(null);
  }
  private function opened():void {
   stage_="info";
   check(info!=null && info.stage!=null,"the window is open");
   var button:Object=info.getChildByName("btnSkills");
   check(button!=null && button.label=="Skills","the Skills button: "+(button?button.label:"none"));
   check(button!=null && button.y==info.btnAccept.y && button.x+button.width<=info.btnAccept.x,"left of Close, on its row");
   check(getQualifiedClassName(button)==getQualifiedClassName(info.btnAccept),"Close's kind: "+getQualifiedClassName(button));
   viewer=info.skillsWindow;
   check(viewer!=null && viewer.parent==null,"its skills window, not shown yet");
   say("info window "+int(info.getRect(stage).width)+" x "+int(info.getRect(stage).height));
  }
  private function toggle():void {info.getChildByName("btnSkills").dispatchEvent(new ButtonEvent(ButtonEvent.CLICK));}
  private function beside():void {
   stage_="beside";
   check(viewer.parent==info && viewer.visible,"shown by the button");
   var a:Rectangle=info.btnAccept.getRect(stage), v:Rectangle=viewer.getRect(stage), all:Rectangle=info.getRect(stage);
   say("both "+int(all.x)+","+int(all.y)+" "+int(all.width)+" x "+int(all.height)+" on "+stage.stageWidth+" x "+stage.stageHeight);
   check(v.left>a.right,"beside the info window");
   check(all.left>=0 && all.top>=0 && all.right<=stage.stageWidth && all.bottom<=stage.stageHeight,"both on the screen");
   check(Math.abs(all.x+all.width/2-stage.stageWidth/2)<=1 && Math.abs(all.y+all.height/2-stage.stageHeight/2)<=1,"in the middle");
  }
  private function shown():Object {
   var out:Object={};
   for(var i:int=0;i<viewer.numChildren;i++) {
    var c:Object=viewer.getChildAt(i);
    if(!(c is DisplayObjectContainer)) continue;
    for(var j:int=0;j<c.numChildren;j++) {var r:Object=c.getChildAt(j);if(r is C("SrvSkillRendererCh") && r.data && r.parent) {r.validateNow();out[r.data.id]=r;}}
   }
   return out;
  }
  private function ranksOf(tab:int):void {
   viewer.skillsTabPage.selectedIndex=tab;
   var s:Object=shown(), n:int=0;
   for(var id:String in s) {
    n++;
    var want:int=int(RANKS[id]||0);
    check(int(int(id)/100)-1==tab,"tab "+tab+" shows "+id);
    check(s[id].data.newValue==want && s[id].skillProgressIndicator.value==want,"tab "+tab+": "+id+" has "+s[id].data.newValue+", want "+want);
   }
   check(n==12,"tab "+tab+": "+n+" skills");
  }
  private function readOnly():void {
   stage_="read only";
   check(!viewer.btn_set.visible && !viewer.btn_cancel.visible && !viewer.btn_reroll.visible,"no Confirm, Cancel or reset");
   check(viewer.point_available.text=="Points spent","the label: "+viewer.point_available.text);
   check(viewer.point_available_value.text==String(spent()),"the points spent: "+viewer.point_available_value.text+", want "+spent());
   for(var tab:int=4;tab>=0;tab--) ranksOf(tab);
   var s:Object=shown();
   check(s[113].lockSpriteRed.visible && !s[111].lockSpriteRed.visible,"113 locked by 111");
   for each(var id:int in [102,104,103,105,109]) {
    for each(var right:Boolean in [false,true]) {
     var r:Object=s[id];r.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OVER));
     var ev:Object=new Ex(MouseEvent.CLICK);ev.buttonIdx=right?1:0;r.dispatchEvent(ev);r.validateNow();
     check(!r.hoverSprite.visible,id+": no spend highlight");
     r.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OUT));
    }
   }
   ranksOf(0);
   check(viewer.point_available_value.text==String(spent()),"the points after clicks: "+viewer.point_available_value.text);
   for each(var call:Object in External.calls) check(["apply_skills","reroll_ok_clicked","on_skills_tree_selection_changed"].indexOf(call.name)<0,"called "+call.name);
   viewer.skillsTabPage.selectedIndex=1;
  }
  private function closing():void {
   stage_="close";
   var before:Rectangle=info.btnAccept.getRect(stage);
   viewer.btnClose.dispatchEvent(new ButtonEvent(ButtonEvent.CLICK));
   check(viewer.parent==null,"its own close hides it");
   var all:Rectangle=info.getRect(stage);
   check(Math.abs(all.x+all.width/2-stage.stageWidth/2)<=1,"the info window back in the middle");
   toggle();
   check(viewer.parent==info && viewer.visible,"the button shows it again");
   toggle();
   check(viewer.parent==null,"and hides it");
   Message.close(info.getMessageId(),true);
  }
  // One language a call, its window shown at one call and checked at the next (its buttons are made
  // by its configUI, at its first frame); false when every language is done.
  private var lang:int=0, langShown:Object=null, langWaits:int=0;
  private function languages():Boolean {
   stage_="languages";
   if(langShown==null) {
    if(lang==LANGUAGES.length) {language("english");return false;}
    language(LANGUAGES[lang]);
    langShown=show(_claimed);
    return true;
   }
   // its configUI comes at its first frame, later on a busy one: waited for a while
   if(langShown.getChildByName("btnSkills")==null && langWaits++<30) return true;
   langWaits=0;
   var name:String=LANGUAGES[lang];
   var w:Object=Window.othersWindow(_claimed.ranks);
   var label:TextField=w.point_available as TextField;
   var want:String=dictionaries[name]["st_srp_points_spent"];
   check(label.text==want,name+": the label '"+label.text+"'");
   check(label.textWidth<=label.width-4,name+": '"+label.text+"' "+int(label.textWidth)+" in "+int(label.width));
   var b:Object=langShown.getChildByName("btnSkills");
   check(b!=null,name+": the Skills button");
   if(b!=null) {
    b.validateNow();
    var t:TextField=b.textField as TextField;
    check(b.label==dictionaries[name]["st_srp_skills"] && t!=null && t.textWidth<=t.width,name+": the button '"+b.label+"' "+(t?int(t.textWidth)+" in "+int(t.width):""));
    say(name+": '"+label.text+"' "+int(label.textWidth)+" in "+int(label.width)+", '"+b.label+"' "+(t?int(t.textWidth)+" in "+int(t.width):""));
   }
   Message.close(langShown.getMessageId(),true);
   langShown=null;
   lang++;
   return true;
  }
  // The read-only window's builds' row: the viewed loadout's build (3) alone, at its place.
  private function buildsReadOnly():void {
   stage_="builds read only";
   // a listener of the harness's own in the own window's place (Ruffle may init the own window again
   // at a render, its listener with it): the read-only window must leave it there
   ownChanged=function(redraw:Boolean):void {};
   Builds.changed=ownChanged;
   var w:Object=Window.othersWindow(_claimed.ranks,3,212);
   check(Builds.changed==ownChanged,"the own window still listens to the builds");
   var bar:Object=w.buildBar;
   check(bar!=null && bar.name=="othersBuildBar","the read-only row");
   check(bar!=null && !bar.mouseChildren && !bar.mouseEnabled,"nothing in it takes the mouse");
   var tabs:int=0;
   for(var i:int=0;bar!=null && i<bar.numChildren;i++) {
    var c:Object=bar.getChildAt(i);
    if(c is C("scaleform.clik.controls.Button")) {tabs++;check(c.name=="build3" && c.selected && c.x==2*w.skillsTabPage.buttonWidth,"build 3's tab, selected, at its place: "+c.name+" "+c.x);}
    var ev:Object=new Ex(MouseEvent.CLICK);ev.buttonIdx=0;c.dispatchEvent(ev);
    ev=new Ex(MouseEvent.CLICK);ev.buttonIdx=1;c.dispatchEvent(ev);
   }
   check(tabs==1,"one tab: "+tabs);
   w.openPicker(0);w.openPicker(2);
   check(w.pickerView==null,"no picker");
   w.chooseBuild(1);w.chooseBuild(4);
   check(Builds.shown()==0,"no build chosen: "+Builds.shown());
   check(asks.length==0,"no request: "+asks.join(", "));
   // srp's list again: the own window's, not this one's
   Builds.take({ranks:[{"101":2},{"201":1},{},{},{}],icons:[0,0,0,0,0]},1,0,-1);
   var s:Object={};
   for(i=0;i<w.numChildren;i++) {var k:Object=w.getChildAt(i);if(k is DisplayObjectContainer) for(var j:int=0;j<k.numChildren;j++) {var r:Object=k.getChildAt(j);if(r is C("SrvSkillRendererCh") && r.data) s[r.data.id]=r.data.newValue;}}
   check(s[101]==5,"the viewed ranks stay after a list: 101 has "+s[101]);
   var noBuild:Object=Window.othersWindow(_claimed.ranks);
   check(noBuild.buildBar.numChildren==0,"no build known (a results screen's row): an empty row");
  }
  private var loadoutInfo:Object;
  private function loadouts():void {
   stage_="loadouts";
   loadoutInfo=show(_claimed);
  }
  private function loadoutBar():Object {return loadoutInfo.getChildByName("loadoutBar");}
  private function loadoutShown():void {
   stage_="loadouts";
   var bar:Object=loadoutBar();
   check(bar!=null && bar.numChildren==4,"two tabs with their faces: "+(bar?bar.numChildren:"none"));
   var one:Object=bar.getChildByName("loadout1"), two:Object=bar.getChildByName("loadout2");
   check(one!=null && two!=null && !one.selected && two.selected,"loadout 2 shown, selected");
   check(one!=null && two!=null && two.x-one.x==one.width,"loadout n at place n");
   var b:Rectangle=bar.getRect(stage), all:Rectangle=loadoutInfo.getRect(stage);
   check(b.top>=0 && all.bottom<=stage.stageHeight,"the tabs on the screen");
   say("loadouts "+int(b.x)+","+int(b.y)+" "+int(b.width)+" x "+int(b.height));
   check(loadoutInfo.skillsWindow.buildBar.getChildByName("build3")!=null,"the skills window shows loadout 2's build 3");
  }
  private function loadoutAnswer():void {
   stage_="loadout answer";
   loadoutInfo.getChildByName("btnSkills").dispatchEvent(new ButtonEvent(ButtonEvent.CLICK));
   loadoutBar().getChildByName("loadout2").dispatchEvent(new MouseEvent(MouseEvent.CLICK));
   check(loadoutAsks.length==0,"the shown one asks nothing");
   loadoutBar().getChildByName("loadout1").dispatchEvent(new MouseEvent(MouseEvent.CLICK));
   check(loadoutAsks.join(";")=="Sheep 1","asked for loadout 1: "+loadoutAsks.join(";"));
   check(asks.length==0,"no build request: "+asks.join(", "));
   var other:Array=kits();
   for each(var k:Object in other) k.name="Other "+k.name;
   check(Skills.take(rows(["G2;2;1;1.1.101,2.3.0","101.5,102.1"])),"loadout 1's rows");
   loadoutInfo.showLoadout(other,Skills.claim());
  }
  private function loadoutAnswered():void {
   stage_="loadout answered";
   var bar:Object=loadoutBar();
   check(bar.getChildByName("loadout1").selected && !bar.getChildByName("loadout2").selected,"loadout 1 selected");
   check(loadoutInfo.profileSelector.getSelectedProfileData().name=="Other Kit 1","its kits: "+loadoutInfo.profileSelector.getSelectedProfileData().name);
   var w:Object=loadoutInfo.skillsWindow;
   check(w!=null && w.parent==loadoutInfo,"its skills window, still shown");
   check(w!=null && w.buildBar.getChildByName("build1")!=null,"with loadout 1's build 1");
   check(w!=null && w.point_available_value.text=="6","its points: "+(w?w.point_available_value.text:""));
   check(asks.length==0,"no build request: "+asks.join(", "));
   Message.close(loadoutInfo.getMessageId(),true);
  }
  private function finish(result:String):void {
   removeEventListener(Event.ENTER_FRAME,tick);
   trace("PSKILLS RESULT "+result);
   fscommand("quit");
  }
 }
}

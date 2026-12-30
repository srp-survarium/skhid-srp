package {
 import flash.display.*;
 import flash.events.*;
 import flash.geom.*;
 import flash.net.*;
 import flash.system.*;
 import flash.text.*;
 import flash.utils.*;
 // check.sh's harness: the lobby movie's own item card, kit panel and weight row with a made-up set
 // (the tables a build takes from the game data, here filled by hand: a check build has none).
 public class SetBonusHarness extends Sprite {
  private static const HELMET:uint=101, VEST:uint=102, PANTS:uint=103, GLOVES:uint=104, BOOTS:uint=105, VEST_COPY:uint=202, OTHER_BOOTS:uint=305, NOMAD_HELMET:uint=401, NOMAD_VEST:uint=402;
  private static const PIECES:Array=[HELMET,VEST,PANTS,GLOVES,BOOTS];
  private static const WHOLE:Array=[HELMET,VEST_COPY,PANTS,GLOVES,BOOTS];
  private static const NAMES:Object={101:"Zubr helmet",102:"Zubr vest",103:"Zubr pants",104:"Zubr gloves",105:"Zubr boots",106:"Mask",107:"Backpack",202:"Zubr vest (premium)",305:"Old boots",401:"Nomad helmet",402:"Nomad vest"};
  private static const SLOTS:Object={101:0,102:2,103:4,104:5,105:6,106:1,107:3,202:2,305:6,401:0,402:2};
  private var loader:Loader=new Loader();
  private var domain:ApplicationDomain;
  private var Scene:Object, Loc:Object, Set:Object, Effects:Object, Provider:Class, Data:Class, props:Object;
  private var profile:Object, card:Object;
  private var overlay:Sprite=new Sprite();
  private var equipment:Object;
  private static const ART:Object={101:23,102:0,103:1,104:3,105:4,106:5,107:13,202:0,305:8};
  private var frame:int=0;
  // SHOTS holds both set states for the offline viewer.
  private function get shots():Boolean {return loaderInfo.parameters.shots=="1";}
  public function SetBonusHarness() {
   stage.align=StageAlign.TOP_LEFT;stage.scaleMode=StageScaleMode.NO_SCALE;
   graphics.beginFill(0x1B201E);graphics.drawRect(0,0,960,720);graphics.endFill();
   loader.contentLoaderInfo.addEventListener(Event.INIT,loaded);
   loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void{e.preventDefault();});
   loader.load(new URLRequest("lobby_menu.swf"),new LoaderContext(false,new ApplicationDomain()));
  }
  private function require(ok:Boolean,why:String):void {if(!ok)throw new Error(why);}
  private function texts(language:String):Object {var t:Object={};for(var k:String in HarnessText.DATA[language])t[k]=HarnessText.DATA[language][k];for(k in HarnessText.STOCK[language])t[k]=HarnessText.STOCK[language][k];return t;}
  private function plain(s:String):String {return s.replace(/<[^>]+>/g,"");}
  private function piece(dictId:uint,itemId:uint):Object {
   var d:Object=new Data();d.dictId=dictId;d.itemId=itemId;d.name=NAMES[dictId];d.slotId=SLOTS[dictId];d.category=SLOTS[dictId]+1;
   d.superCategory=domain.getDefinition("survarium.item.ItemFactory").getCategory(d.category);d.descriptor=100;d.properties=[];d.modifiers=[];d.modifiersDefault=[];
   if(ART[dictId]!=undefined)d.icon=equipment.getIcon(int(ART[dictId]));
   return d;
  }
  // The kit shown wears these (dictionary ids), each an item of its own id (1000 + dictId); the
  // exe's weight callback after it: the carry limit's float `limit` (Athlete's 2, the set's 3).
  private function wearing(dictIds:Array,limit:Number):void {
   var items:Array=[];for each(var id:uint in dictIds)items.push(piece(id,1000+id));
   profile.profileItems.dataProvider=new Provider(items);
   profile.updateWeight(25,30+limit,Effects.parse(0,0,0,.03,0,30,limit,0,0,0));
  }
  // The property names the bonus lines print (the game's dictionary in the game).
  private function names(weight:String,slow:String):void {
   props.setPropertiesDictionary([{prop_id:106,prop_name:weight,modifier_type:0,postfix:" kg",direction:1,comparable:false},{prop_id:179,prop_name:slow,modifier_type:1,direction:0,comparable:false},
    {prop_id:105,prop_name:"Movement speed",modifier_type:1,direction:1,comparable:false},{prop_id:6,prop_name:"Armor",direction:1,postfix:"",comparable:true,min_value:0,max_value:100,modifier_type:0}]);
  }
  // A card's rows after the item's own, as shown.
  private function lines(c:Object):String {
   var list:Object=c.modifiersList,shown:Array=[];
   for(var i:int=0;i<list.container.numChildren;i++)shown.push(list.container.getChildAt(i).textFieldLabel.text.replace(/\s+$/,""));
   return shown.join("|");
  }
  // The set's mark left of the helmet: the mark, its tooltip, the tooltip's title and rows.
  private function bonus():Sprite {return profile.getChildByName("setBonus") as Sprite;}
  private function tip():Object {return bonus().getChildAt(bonus().numChildren-1);}
  private function markTip():String {
   var effects:Object=tip().tipData.effects,all:Array=[effects.title];
   for each(var row:Object in effects.rows())all.push(plain(row.label+" "+row.value));
   return all.join("|");
  }
  // In the room the cells leave left of the helmet, in the helmet's row, inside the panel.
  private function inRoom(what:String):void {
   var box:Rectangle=bonus().getBounds(profile as DisplayObject),doll:Object=profile.profileItems;
   var head:Rectangle=doll.slotHead.getBounds(profile),back:Rectangle=doll.slotBack.getBounds(profile);
   require(box.left>=back.left && box.right<head.left && box.top>=head.top-1 && box.bottom<=head.bottom+1,what+": the mark left of the helmet, in its row: "+box+" head "+head+" back "+back);
  }
  private function checkPieces(complete:Boolean):void {
   require(overlay.numChildren==1,"one open tooltip: "+overlay.numChildren);
   var panel:Sprite=overlay.getChildAt(0) as Sprite;
   var strip:Sprite=panel.getChildByName("setPieces") as Sprite;
   require(panel.alpha==1 && strip && strip.numChildren==5,"one icon for every piece");
   var edge:Number=-1;
   for(var k:int=0;k<PIECES.length;k++) {
    var cell:Sprite=strip.getChildAt(k) as Sprite;
    require(cell.name=="piece"+PIECES[k] && cell.numChildren==1,"one item picture in slot "+k);
    var pic:Bitmap=cell.getChildAt(0) as Bitmap;
    require(pic && pic.bitmapData==equipment.iconData(ART[PIECES[k]]),"inventory art for "+k);
    var worn:Boolean=complete || PIECES[k]!=BOOTS;
    require(worn ? pic.alpha==1 : pic.alpha>0 && pic.alpha<1,"only the missing piece should be dim");
    var box:Rectangle=pic.getBounds(panel);
    require(box.left>=edge && box.right<=panel.width && box.top>=0 && box.bottom<panel.height,"inside card, no overlap: "+box);
    edge=box.right;
   }
  }
  // The weight's tooltip rows (the tip over the weight widget: its last child's).
  private function weightRows():String {
   var w:Object=profile.playerWeight,rows:Array=[];
   for each(var entry:Object in w.getChildAt(w.numChildren-1).getChildAt(0).tipData.effects.rows())rows.push(entry.heading!=undefined?String(entry.heading):plain(entry.label+(entry.value!=undefined?" "+entry.value:"")));
   return rows.join("|");
  }
  private function loaded(e:Event):void {
   try {
    domain=loader.contentLoaderInfo.applicationDomain;Scene=domain.getDefinition("MainScene");Scene.stage=this;Scene.scaleFactor=1;
    var css:StyleSheet=new StyleSheet();css.setStyle("highlight",{color:"#FEE2B2"});css.setStyle("red",{color:"#CF4242"});css.setStyle("green",{color:"#7FC24B"});css.setStyle("white",{color:"#BCCBCB"});css.setStyle("gray",{color:"#8A9490"});css.setStyle("weight_warning",{color:"#F18A78",display:"inline"});Scene.textStyleSheet=css;
    Loc=domain.getDefinition("survarium.data.LocalizationData");
    var initial:Object=texts("english");
    // The sample leaves these slots empty. The small test dictionary omits their stock labels.
    initial.filter_mask="Mask";
    initial.filter_rig="Gear";
    Loc.setData(initial);
    // The sets' tables, as srp-lobby-tables makes them of the game data: the Zubr with a bonus, the
    // Nomad (helmet and vest) of none.
    var Members:Object=domain.getDefinition("survarium.data.ArmourSets"),Sets:Object=domain.getDefinition("survarium.data.Sets"),Lines:Object=domain.getDefinition("survarium.data.SetBonusLines");
    for each(var id:uint in PIECES.concat(VEST_COPY)){Members.set[String(id)]="zubr_um4";Members.slot[String(id)]=String(SLOTS[id]);}
    for each(id in [NOMAD_HELMET,NOMAD_VEST]){Members.set[String(id)]="nomad";Members.slot[String(id)]=String(SLOTS[id]);}
    Sets.pieces["zubr_um4"]=PIECES.join(" ");Sets.pieces["nomad"]=NOMAD_HELMET+" "+NOMAD_VEST;
    Lines.rows.push({set:"zubr_um4",id:1124,icon:12,prop:106,value:"3",index:5,add:"3"},{set:"zubr_um4",id:1362,icon:22,prop:179,value:"-0.10",index:42,add:"-0.1"});
    var Props:Class=domain.getDefinition("survarium.data.PropertiesDescriptor") as Class;
    props=new Props("properties");names("Weight limit","Slow from bullets");
    domain.getDefinition("survarium.controls.ItemCompare").setPropsDescriptor(props);
    var Container:Class=domain.getDefinition("survarium.data.IconContainer") as Class;
    var Atlas:Class=domain.getDefinition("LobbyMenu_ModifierIcons") as Class;
    new Container("modifiers",38,38,Bitmap(new Atlas()).bitmapData,true,0,0,0,false);
    var gear:Class=domain.getDefinition("LobbyMenu_EquipmentIcons") as Class;
    equipment=new Container("equipment",171,83,new gear(),true,0,0,8,false);
    Data=domain.getDefinition("survarium.data.ItemData") as Class;
    Provider=domain.getDefinition("scaleform.clik.data.DataProvider") as Class;
    var Descriptor:Class=domain.getDefinition("survarium.data.ItemDescriptor") as Class;
    var dictionary:Array=[];
    for(var key:String in NAMES) {
     var icon:int=int(ART[key]);
     dictionary.push({dictId:uint(key),name:NAMES[key],category:SLOTS[key]+1,item_properties:[],
      icon_column:1+int(icon/equipment.rows),icon_row:1+icon%equipment.rows});
    }
    new Descriptor("InventoryItems").setItemsDictionary(dictionary);
    Set=domain.getDefinition("survarium.item.ArmourSet");
    Effects=domain.getDefinition("survarium.player.WeightEffects");
    var Names:Object=domain.getDefinition("survarium.char.SkillNames");Names.record(208,"Rapid");Names.record(209,"Athlete");
    var Profile:Class=domain.getDefinition("SrvLocalPlayerProfile") as Class;
    // The helmet's row and the weight row on the stage.
    profile=new Profile();profile.x=360;profile.y=-280;
    profile.setAmmoShare(domain.getDefinition("survarium.ammo.AmmoShareLite").getInstance());
    addChild(profile as DisplayObject);stage.invalidate();
    // The tooltips over everything (the lobby's tip layer).
    domain.getDefinition("scaleform.clik.controls.ToolTip").tipContainer=overlay;
    var Hint:Class=domain.getDefinition("InventoryItemHint") as Class;
    card=new Hint();card.x=40;card.y=40;addChild(card as DisplayObject);
    addChild(overlay);
    addEventListener(Event.ENTER_FRAME,tick);
   } catch(err:Error){finish("setup: "+err+" "+err.getStackTrace());}
  }
  private function tick(e:Event):void {
   frame++;
   try {
    if(frame==20) {
     tables();
     profile.paperDoll.ammoControl=new (domain.getDefinition("survarium.ammo.AmmoShareControll") as Class)();
     // Four of five. Preview the set, but the weight tooltip only counts the skill.
     wearing([HELMET,VEST_COPY,PANTS,GLOVES,OTHER_BOOTS],2);
     card.data=piece(GLOVES,1000+GLOVES);
    }
    if(frame==30) {
     require(lines(card)=="" && !card.criticalSeparator.visible,"a piece's card has nothing of its set: "+lines(card));
     require(bonus().visible && tip().tipEnabled,"partial set visible");
     require(markTip()=="Set bonus   4 / 5|Weight limit +3 kg|Slow from bullets -10%","preview: "+markTip());
     require(tip().tipData.effects.rows()[0].value=="<white>+3 kg</white>","pending bonus is muted");
     inRoom("missing boots");
     require(weightRows().indexOf("Set bonus")<0 && weightRows().indexOf("Athlete +2 kg")>=0,"no set bonus row short of a piece: "+weightRows());
     card.visible=false;
     tip().dispatchEvent(new MouseEvent(MouseEvent.MOUSE_OVER));
    }
    if(frame==95) {
     checkPieces(false);
     if(shots)trace("SETBONUS shot partial");
    }
    if(frame==155) {
     // Finish the set while its card is open. It must update without another hover.
     wearing(WHOLE,5);
     card.data=piece(BOOTS,1000+BOOTS);
    }
    if(frame==170) {
     checkPieces(true);
     require(lines(card)=="" && !card.criticalSeparator.visible,"a whole set's piece's card has nothing of its set: "+lines(card));
     require(bonus().visible && bonus().numChildren==3 && bonus().getChildAt(0).width>40,"the mark alone, no word");
     inRoom("English");
     require(markTip()=="Set bonus   5 / 5|Weight limit +3 kg|Slow from bullets -10%","the mark's card: "+markTip());
     var rows:Array=tip().tipData.effects.rows();
     require(rows[0].icon==12 && rows[0].value=="<green>+3 kg</green>" && rows[1].value=="<green>-10%</green>","its lines: the modifier icon, the value in the bonus colour");
     require(weightRows().indexOf("Set bonus +3 kg")>=0 && weightRows().indexOf("Athlete +2 kg")>=0,"the weight's tooltip names the set bonus: "+weightRows());
     if(shots)trace("SETBONUS shot whole");
    }
    if(frame==230) {
     // An item of no set: nothing on its card.
     card.data=piece(OTHER_BOOTS,1000+OTHER_BOOTS);
    }
    if(frame==240) {
     require(lines(card)=="" && !card.criticalSeparator.visible,"an item of no set: "+lines(card));
     // A no-bonus outfit must not hide a different set that is in progress.
     wearing([NOMAD_HELMET,NOMAD_VEST,PANTS,GLOVES,OTHER_BOOTS],2);
     require(bonus().visible && tip().tipData.effects.titleValue=="2 / 5","progress for the remaining set");
     wearing([NOMAD_HELMET,NOMAD_VEST,OTHER_BOOTS],2);
     require(!bonus().visible && !tip().tipEnabled && weightRows().indexOf("Set bonus")<0,"nothing for a set of no bonus");
     require(overlay.numChildren==0,"switching to a kit with no bonus clears the open card");
     languages();
     wideSet();
     twoOutfits();
     finish(null);
    }
   } catch(err:Error){finish("frame "+frame+": "+err+" "+err.getStackTrace());}
  }
  // The set's own answers.
  private function tables():void {
   require(Set.of(OTHER_BOOTS)==null && Set.of(VEST_COPY).key=="zubr_um4","an item's set: a copy counts for its piece's");
   var set:Object=Set.of(HELMET);
   require(set.pieces.join(" ")==PIECES.join(" "),"the set's pieces: "+set.pieces);
   require(set.missing([HELMET,VEST_COPY,PANTS]).join(" ")==GLOVES+" "+BOOTS && set.missing([]).length==5,"the pieces a kit lacks");
   require(Set.whole([HELMET,VEST,PANTS,GLOVES,OTHER_BOOTS])==null && Set.whole(WHOLE.concat(999)).key=="zubr_um4" && Set.whole([])==null,"the set a kit wears whole");
   var adds:Array=[];for each(var line:Object in set.lines)adds.push(line.index+":"+line.add);
   require(adds.join(" ")=="5:3 42:-0.1","what the bonus adds to a player modifier: "+adds);
   require(Set.of(NOMAD_VEST).lines.length==0 && Set.whole([NOMAD_HELMET,NOMAD_VEST,PANTS]).key=="nomad","a set of no bonus worn whole");
  }
  // Two more pieces, one covered by the helmet. The same covering slot that grants the
  // bonus should light the mask. A seven-piece set should wrap with the last row centred.
  private function wideSet():void {
   var members:Object=domain.getDefinition("survarium.data.ArmourSets");
   var sets:Object=domain.getDefinition("survarium.data.Sets");
   var progress:Class=domain.getDefinition("survarium.player.ArmourProgress") as Class;
   var pieces:Array=PIECES.concat([106,107]);
   members.set["106"]=members.set["107"]="zubr_um4";
   members.slot["106"]="1";members.slot["107"]="3";
   members.covers[String(HELMET)]="1";
   sets.pieces["zubr_um4"]=pieces.join(" ");
   var snapshot:Object=new progress(Set.of(HELMET),WHOLE);
   require(snapshot.fraction=="6 / 7" && !snapshot.complete,"the helmet covers the mask");
   var strip:Sprite=snapshot.icons(330);
   require(strip.numChildren==7 && strip.width<=330,"large set fits");
   var last:Sprite=strip.getChildAt(6) as Sprite;
   require(last.y>strip.getChildAt(0).y && strip.getChildAt(4).x>0,"centred second row");
   require(Sprite(strip.getChildAt(5)).getChildAt(0).alpha==1 && last.getChildAt(0).alpha<1,"covered mask lit, missing pack dimmed");
   require(Object(progress).nearest(WHOLE.concat(107)).complete,"pack completes covered set");
  }
  // The title and count follow language changes.
  private function languages():void {
   for each(var language:String in HarnessText.LANGUAGES) {
    Loc.setData(texts(language));
    var word:String=Loc.getName("st_srp_armour_set_bonus");
    require(word==HarnessText.DATA[language].st_srp_armour_set_bonus && word.length>0 && word.indexOf("#")<0,language+": "+word);
    wearing(WHOLE,5);
    require(tip().tipData.effects.title==word+"   5 / 5",language+": set title");
    inRoom(language);
   }
   Loc.setData(texts("english"));
  }
  // Both of these sets are complete only while every member is equipped.
  // Use the harness' existing inventory icons so this test needs no asset pack.
  private function twoOutfits():void {
   var members:Object=domain.getDefinition("survarium.data.ArmourSets");
   var sets:Object=domain.getDefinition("survarium.data.Sets");
   var rows:Object=domain.getDefinition("survarium.data.SetBonusLines");
   var dictionary:Object=texts("english");
   dictionary.test_rule_value="No overdose damage";
   dictionary.filter_mask="Mask";
   dictionary.filter_rig="Gear";
   Loc.setData(dictionary);
   var all:Array=props.descriptions();
   all.push({prop_id:206,prop_name:"Overdose protection",modifier_type:1,direction:1,comparable:false},
            {prop_id:208,prop_name:"Pain from head hits",modifier_type:2,direction:0,comparable:false},
            {prop_id:102,prop_name:"Aim time",modifier_type:2,direction:0,comparable:false},
            {prop_id:115,prop_name:"Recoil",modifier_type:2,direction:0,comparable:false});
   props.setPropertiesDictionary(all);
   var mono:Array=[NOMAD_HELMET,NOMAD_VEST];
   var duty:Array=[HELMET,VEST,PANTS,GLOVES,BOOTS];
   sets.pieces["monolith02l"]=mono.join(" ");
   sets.pieces["duty02"]=duty.join(" ");
   for each(var id:uint in mono.concat(duty)){
    members.set[String(id)]=mono.indexOf(id)>=0?"monolith02l":"duty02";
    members.slot[String(id)]=String(SLOTS[id]);
    members.covers[String(id)]="";
   }
   members.covers[String(NOMAD_VEST)]="3 4 5 6";
   members.covers[String(HELMET)]="1";
   members.covers[String(NOMAD_HELMET)]="1";
   rows.rows.push({set:"monolith02l",id:1500,icon:46,prop:206,value:"1",valueText:"test_rule_value",index:37,add:"0.005"},
                  {set:"duty02",id:1082,icon:39,prop:102,value:"-0.06",index:49,add:"-0.06"},
                  {set:"duty02",id:1152,icon:15,prop:115,value:"-0.06",index:18,add:"-0.06"});
   wearing(mono,2);
   require(markTip()=="Set bonus   2 / 2|Overdose protection No overdose damage","the complete pair: "+markTip());
   require(tip().tipData.effects.rows()[0].value=="<green>No overdose damage</green>","an active rule is text");
   require(tip().tipData.effects.rows()[0].icon==46,"the dedicated medicine icon");
   var mixed:Array=[HELMET,NOMAD_VEST];
   wearing(mixed,2);
   require(Set.whole(mixed)==null && markTip()=="Set bonus   1 / 2|Overdose protection No overdose damage","replacement head: "+markTip());
   require(tip().tipData.effects.rows()[0].value=="<white>No overdose damage</white>","a mixed suit gets no protection");
   wearing(duty,2);
   require(markTip()=="Set bonus   5 / 5|Aim time -6%|Recoil -6%","the independent suit: "+markTip());
   for(var k:int=0;k<duty.length;k++){
    var fewer:Array=duty.slice();
    fewer.splice(k,1);
    wearing(fewer,2);
    require(Set.whole(fewer)==null && tip().tipData.effects.titleValue=="4 / 5","each Duty item is required: "+k);
    require(tip().tipData.effects.rows()[0].value=="<white>-6%</white>","no partial handling bonus: "+k);
   }
   wearing(mono,2);
   require(Set.whole(mono).key=="monolith02l" && tip().tipData.effects.rows()[0].value=="<green>No overdose damage</green>","the original helmet reactivates the rule");
   // Reuse the test helmet for the second closed head, on the same owned body.
   members.set[String(HELMET)]="monolith04l";
   members.set[String(NOMAD_VEST)]="monolith02l monolith04l";
   sets.pieces["monolith04l"]=[HELMET,NOMAD_VEST].join(" ");
   rows.rows.push({set:"monolith04l",id:1530,icon:2,prop:208,value:"-0.1",valueText:"",index:37,add:"-0.1"});
   for each(var pair:Array in [[NOMAD_VEST,HELMET],[HELMET,NOMAD_VEST]]){
    wearing(pair,2);
    require(Set.whole(pair).key=="monolith04l","shared torso chooses the wrapped head");
    require(markTip()=="Set bonus   2 / 2|Pain from head hits -10%","wrapped set card: "+markTip());
    require(tip().tipData.effects.rows().length==1,"the two rewards never stack");
   }
   require(Set.whole([HELMET])==null && Set.whole([NOMAD_VEST])==null,"neither piece alone");
   wearing(mono,2);
   require(Set.whole(mono).key=="monolith02l" && markTip()=="Set bonus   2 / 2|Overdose protection No overdose damage","back to the original pair");
   trace("SETBONUS PAIR pass");
  }
  private function finish(error:String):void {
   removeEventListener(Event.ENTER_FRAME,tick);
   trace("SETBONUS RESULT "+(error?"fail: "+error:"pass"));
   if(loaderInfo.parameters.hold!="1")fscommand("quit");
  }
 }
}

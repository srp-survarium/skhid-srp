package {
 import flash.display.*;
 import flash.events.*;
 import flash.geom.*;
 import flash.net.*;
 import flash.system.*;
 import flash.text.*;
 import flash.utils.*;
 // check.sh's harness: the lobby movie's own item card, profile panel and weight row with a made-up set
 // (the tables a build takes from the game data, here filled by hand: a check build has none).
 public class SetBonusHarness extends Sprite {
  private static const HELMET:uint=101, VEST:uint=102, PANTS:uint=103, GLOVES:uint=104, BOOTS:uint=105, VEST_COPY:uint=202, OTHER_BOOTS:uint=305, NOMAD_HELMET:uint=401, NOMAD_VEST:uint=402;
  private static const PIECES:Array=[HELMET,VEST,PANTS,GLOVES,BOOTS];
  private static const NAMES:Object={101:"Zubr helmet",102:"Zubr vest",103:"Zubr pants",104:"Zubr gloves",105:"Zubr boots",202:"Zubr vest (premium)",305:"Old boots",401:"Nomad helmet",402:"Nomad vest"};
  private static const SLOTS:Object={101:0,102:2,103:4,104:5,105:6,202:2,305:6,401:0,402:2};
  private var loader:Loader=new Loader();
  private var domain:ApplicationDomain;
  private var Scene:Object, Loc:Object, Set:Object, Effects:Object, Provider:Class, Data:Class;
  private var profile:Object, card:Object, widget:Object;
  private var frame:int=0;
  // check.sh with SHOTS (-P shots=1): each state held for its picture ("SETBONUS shot <name>").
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
   return d;
  }
  // The kit shown wears these (dictionary ids), each an item of its own id (1000 + dictId).
  private function wearing(dictIds:Array):void {
   var items:Array=[];for each(var id:uint in dictIds)items.push(piece(id,1000+id));
   profile.profileItems.dataProvider=new Provider(items);
  }
  // A card's rows after the item's own: [shown text|..., labels with markup|...].
  private function lines(c:Object):Array {
   var list:Object=c.modifiersList,shown:Array=[],labels:Array=[];
   for(var i:int=0;i<list.container.numChildren;i++)shown.push(list.container.getChildAt(i).textFieldLabel.text.replace(/\s+$/,""));
   for(i=0;i<list.dataProvider.length;i++)labels.push(list.dataProvider[i].label);
   return [shown.join("|"),labels.join("|")];
  }
  private function loaded(e:Event):void {
   try {
    domain=loader.contentLoaderInfo.applicationDomain;Scene=domain.getDefinition("MainScene");Scene.stage=this;Scene.scaleFactor=1;
    var css:StyleSheet=new StyleSheet();css.setStyle("highlight",{color:"#FEE2B2"});css.setStyle("red",{color:"#CF4242"});css.setStyle("green",{color:"#7FC24B"});css.setStyle("white",{color:"#BCCBCB"});css.setStyle("gray",{color:"#8A9490"});css.setStyle("weight_warning",{color:"#F18A78",display:"inline"});Scene.textStyleSheet=css;
    Loc=domain.getDefinition("survarium.data.LocalizationData");Loc.setData(texts("english"));
    // The sets' tables, as srp-lobby-tables makes them of the game data: the Zubr with a bonus, the
    // Nomad (helmet and vest) of none.
    var Members:Object=domain.getDefinition("survarium.data.ArmourSets"),Sets:Object=domain.getDefinition("survarium.data.Sets"),Lines:Object=domain.getDefinition("survarium.data.SetBonusLines");
    for each(var id:uint in PIECES.concat(VEST_COPY)){Members.set[String(id)]="zubr_um4";Members.slot[String(id)]=String(SLOTS[id]);}
    for each(id in [NOMAD_HELMET,NOMAD_VEST]){Members.set[String(id)]="nomad";Members.slot[String(id)]=String(SLOTS[id]);}
    Sets.name["zubr_um4"]="st_srp_set_zubr_um4";Sets.pieces["zubr_um4"]=PIECES.join(" ");
    Sets.name["nomad"]="st_srp_set_nomad";Sets.pieces["nomad"]=NOMAD_HELMET+" "+NOMAD_VEST;
    Lines.rows.push({set:"zubr_um4",id:1124,icon:12,prop:106,value:"3",index:5,add:"3"},{set:"zubr_um4",id:1362,icon:22,prop:179,value:"-0.10",index:42,add:"-0.1"});
    var Props:Class=domain.getDefinition("survarium.data.PropertiesDescriptor") as Class;
    var props:Object=new Props("properties");
    props.setPropertiesDictionary([{prop_id:106,prop_name:"Weight limit",modifier_type:0,postfix:" kg",direction:1,comparable:false},{prop_id:179,prop_name:"Slow from bullets",modifier_type:1,direction:0,comparable:false},
     {prop_id:105,prop_name:"Movement speed",modifier_type:1,direction:1,comparable:false},{prop_id:6,prop_name:"Armor",direction:1,postfix:"",comparable:true,min_value:0,max_value:100,modifier_type:0}]);
    domain.getDefinition("survarium.controls.ItemCompare").setPropsDescriptor(props);
    var Container:Class=domain.getDefinition("survarium.data.IconContainer") as Class;
    var Atlas:Class=domain.getDefinition("LobbyMenu_ModifierIcons") as Class;
    new Container("modifiers",38,38,Bitmap(new Atlas()).bitmapData,true,0,0,0,false);
    Data=domain.getDefinition("survarium.data.ItemData") as Class;
    Provider=domain.getDefinition("scaleform.clik.data.DataProvider") as Class;
    var Descriptor:Class=domain.getDefinition("survarium.data.ItemDescriptor") as Class;
    var dictionary:Array=[];for(var key:String in NAMES)dictionary.push({dictId:uint(key),name:NAMES[key],item_properties:[]});
    new Descriptor("InventoryItems").setItemsDictionary(dictionary);
    Set=domain.getDefinition("survarium.item.ArmourSet");
    Effects=domain.getDefinition("survarium.player.WeightEffects");
    var Names:Object=domain.getDefinition("survarium.char.SkillNames");Names.record(208,"Rapid");Names.record(209,"Athlete");
    var Profile:Class=domain.getDefinition("SrvLocalPlayerProfile") as Class;
    profile=new Profile();profile.x=480;profile.y=-470;
    profile.setAmmoShare(domain.getDefinition("survarium.ammo.AmmoShareLite").getInstance());
    addChild(profile as DisplayObject);stage.invalidate();
    var Hint:Class=domain.getDefinition("InventoryItemHint") as Class;
    card=new Hint();card.x=40;card.y=40;addChild(card as DisplayObject);
    addEventListener(Event.ENTER_FRAME,tick);
   } catch(err:Error){finish("setup: "+err+" "+err.getStackTrace());}
  }
  private function tick(e:Event):void {
   frame++;
   try {
    if(frame==20) {
     tables();
     profile.paperDoll.ammoControl=new (domain.getDefinition("survarium.ammo.AmmoShareControll") as Class)();
     wearing([HELMET,VEST_COPY,PANTS,GLOVES,OTHER_BOOTS]);
     Scene.isShift=false;card.data=piece(GLOVES,1000+GLOVES);
    }
    if(frame==30) {
     // Four of five: the heading with its count, the lines grey and their icons dim; nothing of the missing piece.
     var four:Array=lines(card);
     require(four[0]=="Set: Zubr UM-4  4/5|Weight limit: +3 kg|Slow from bullets: -10%","the card short of a piece: "+four[0]);
     require(four[1].indexOf("<gray>Weight limit: +3 kg</gray>")>=0 && four[1].indexOf("<gray>Slow from bullets: -10%</gray>")>=0,"its lines grey: "+four[1]);
     var rows:Object=card.modifiersList.container;
     require(rows.getChildAt(0).textFieldLabel.x<rows.getChildAt(1).textFieldLabel.x-10,"the heading starts where the lines' icons do");
     require(rows.getChildAt(1).iconContainer.transform.colorTransform.alphaMultiplier<0.5 && rows.getChildAt(1).iconContainer.numChildren>0,"a line's icon, dimmed");
     Scene.isShift=true;
    }
    if(frame==40) {
     var open:Array=lines(card);
     require(open[0]=="Set: Zubr UM-4  4/5|Weight limit: +3 kg|Slow from bullets: -10%|Missing: Zubr boots","Shift names the missing piece: "+open[0]);
     if(shots)trace("SETBONUS shot short");
    }
    if(frame==(shots?200:70)) {
     Scene.isShift=false;
     // The whole set (the vest a premium copy): the count green, the lines as an item's own, nothing missing with Shift.
     wearing([HELMET,VEST_COPY,PANTS,GLOVES,BOOTS]);
     card.data=piece(BOOTS,1000+BOOTS);
    }
    if(frame==(shots?210:80)) {
     var whole:Array=lines(card);
     require(whole[0]=="Set: Zubr UM-4  5/5|Weight limit: +3 kg|Slow from bullets: -10%","the card of a whole set: "+whole[0]);
     require(whole[1].indexOf("Weight limit: <green>+3 kg</green>")>=0 && whole[1].indexOf("Slow from bullets: <green>-10%</green>")>=0 && whole[1].indexOf("<green>5/5</green>")>=0,"its lines live: "+whole[1]);
     require(card.modifiersList.container.getChildAt(1).iconContainer.transform.colorTransform.alphaMultiplier==1,"a live line's icon is not dimmed");
     Scene.isShift=true;
    }
    if(frame==(shots?220:90)) {
     require(lines(card)[0]=="Set: Zubr UM-4  5/5|Weight limit: +3 kg|Slow from bullets: -10%","a whole set misses nothing: "+lines(card)[0]);
     Scene.isShift=false;
     // An item of no set has no such rows.
     card.data=piece(OTHER_BOOTS,1000+OTHER_BOOTS);
    }
    if(frame==(shots?230:100)) {
     require(lines(card)[0]=="","an item of no set: "+lines(card)[0]);
     kit();
     languages();
     card.data=piece(BOOTS,1000+BOOTS);
     if(!shots){finish(null);return;}
    }
    if(frame==260)trace("SETBONUS shot whole");
    if(frame==420)finish(null);
   } catch(err:Error){finish("frame "+frame+": "+err+" "+err.getStackTrace());}
  }
  // The set's own answers, without a card.
  private function tables():void {
   require(Set.of(OTHER_BOOTS)==null && Set.of(VEST_COPY).key=="zubr_um4","an item's set: a copy counts for its piece's");
   var set:Object=Set.of(HELMET);
   require(set.name=="Zubr UM-4" && set.label=="Set: Zubr UM-4" && set.pieces.join(" ")==PIECES.join(" "),"the set's name and pieces: "+set.label+" "+set.pieces);
   require(set.missing([HELMET,VEST_COPY,PANTS]).join(" ")==GLOVES+" "+BOOTS && set.missing([]).length==5,"the pieces a kit lacks");
   require(Set.whole([HELMET,VEST,PANTS,GLOVES,OTHER_BOOTS])==null && Set.whole([HELMET,VEST_COPY,PANTS,GLOVES,BOOTS,999]).key=="zubr_um4" && Set.whole([])==null,"the set a kit wears whole");
   var adds:Array=[];for each(var line:Object in set.lines)adds.push(line.index+":"+line.add);
   require(adds.join(" ")=="5:3 42:-0.1","what the bonus adds to a player modifier: "+adds);
   require(set.summary=="Set: Zubr UM-4 (Weight limit +3 kg, Slow from bullets -10%)","the kit panel's line: "+set.summary);
   // A set of no bonus: its count and missing pieces, no line of a bonus; the kit's line its name alone.
   var nomad:Object=Set.of(NOMAD_VEST);
   require(nomad.key=="nomad" && nomad.lines.length==0 && nomad.summary=="Set: Nomad","a set of no bonus: "+nomad.summary);
   var rows:Array=[];for each(var row:Object in nomad.cardRows([NOMAD_HELMET,VEST],true))rows.push(plain(row.label));
   require(rows.join("|")=="Set: Nomad  1/2|Missing: Nomad vest","a set of no bonus on a card: "+rows.join("|"));
   require(Set.whole([NOMAD_HELMET,NOMAD_VEST,PANTS]).key=="nomad","a set of no bonus worn whole");
  }
  // The weight's tooltip rows (the tip over the weight widget: its last child's).
  private function weightRows():Array {var w:Object=profile.playerWeight;return w.getChildAt(w.numChildren-1).getChildAt(0).tipData.effects.rows();}
  // The set line under the weight row: its word's field (the profile's child "set"), and its text while shown.
  private function setField():TextField {return profile.getChildByName("set")["textFieldLabel"];}
  private function setLine():String {var holder:DisplayObject=profile.getChildByName("set");return holder.visible?setField().text:null;}
  private function said(entry:Object):String {return entry.heading!=undefined?String(entry.heading):plain(entry.label+(entry.value!=undefined?" "+entry.value:""));}
  // The kit's totals: the whole set a source of its own, named, its part out of the float's row (the skill's).
  private function kit():void {
   // The exe's floats: the carry limit's 5 (Athlete 2 and the set's 3); the speed's 0.03 (Rapid).
   profile.updateWeight(25,35,Effects.parse(0,0,0,.03,0,30,5,0,0,0));
   var whole:Array=[];for each(var row:Object in weightRows())whole.push(said(row));
   var text:String=whole.join("|");
   require(text.indexOf("Set: Zubr UM-4 +3 kg")>=0 && text.indexOf("Athlete +2 kg")>=0,"the weight's tooltip names the set: "+text);
   require(setLine()=="Set: Zubr UM-4 (Weight limit +3 kg, Slow from bullets -10%)","the kit's line: "+setLine());
   var line:Object=setField(),weight:Object=profile.playerWeight;
   require(line.parent.y>=weight.y+weight.height-12 && line.numLines==1,"the line under the row, one line: "+line.parent.y+" "+weight.y);
   // One piece off: the float is the skill's alone (the server's), no set row, no line.
   wearing([HELMET,VEST_COPY,PANTS,GLOVES,OTHER_BOOTS]);
   profile.updateWeight(25,32,Effects.parse(0,0,0,.03,0,30,2,0,0,0));
   var short:Array=[];for each(row in weightRows())short.push(said(row));
   require(short.join("|").indexOf("Set:")<0 && short.join("|").indexOf("Athlete +2 kg")>=0,"no set row short of a piece: "+short.join("|"));
   require(setLine()==null,"no line short of a piece: "+setLine());
   // A whole set of no bonus: its name alone under the row, no set row in the tooltip.
   wearing([NOMAD_HELMET,NOMAD_VEST,PANTS,GLOVES,OTHER_BOOTS]);
   profile.updateWeight(25,32,Effects.parse(0,0,0,.03,0,30,2,0,0,0));
   var plainSet:Array=[];for each(row in weightRows())plainSet.push(said(row));
   require(plainSet.join("|").indexOf("Set:")<0,"no set row for a set of no bonus: "+plainSet.join("|"));
   require(setLine()=="Set: Nomad","the kit's line of a set of no bonus: "+setLine());
   wearing([HELMET,VEST_COPY,PANTS,GLOVES,BOOTS]);
   profile.updateWeight(25,35,Effects.parse(0,0,0,.03,0,30,5,0,0,0));
  }
  // Every language's texts: the heading, a missing piece and the kit's line, no key or placeholder left.
  private function languages():void {
   for each(var language:String in HarnessText.LANGUAGES) {
    Loc.setData(texts(language));
    var set:Object=Set.of(HELMET);
    var all:Array=[set.summary];
    for each(var row:Object in set.cardRows([HELMET],true))all.push(plain(row.label));
    for each(var line:String in all)require(line.indexOf("#")<0 && line.indexOf("%1$s")<0 && line.indexOf("undefined")<0,language+": "+line);
    require(set.name==HarnessText.DATA[language].st_srp_set_zubr_um4 && all[1].indexOf(set.name)>=0 && all[1].indexOf("1/5")>=0,language+": the heading "+all[1]);
   }
   Loc.setData(texts("english"));
  }
  private function finish(error:String):void {
   removeEventListener(Event.ENTER_FRAME,tick);
   trace("SETBONUS RESULT "+(error?"fail: "+error:"pass"));
   if(loaderInfo.parameters.hold!="1")fscommand("quit");
  }
 }
}

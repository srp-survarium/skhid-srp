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
  private static const NAMES:Object={101:"Zubr helmet",102:"Zubr vest",103:"Zubr pants",104:"Zubr gloves",105:"Zubr boots",202:"Zubr vest (premium)",305:"Old boots",401:"Nomad helmet",402:"Nomad vest"};
  private static const SLOTS:Object={101:0,102:2,103:4,104:5,105:6,202:2,305:6,401:0,402:2};
  private var loader:Loader=new Loader();
  private var domain:ApplicationDomain;
  private var Scene:Object, Loc:Object, Set:Object, Effects:Object, Provider:Class, Data:Class, props:Object;
  private var profile:Object, card:Object;
  private var frame:int=0;
  // check.sh with SHOTS (-P shots=1): the whole set held for its picture ("SETBONUS shot whole").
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
  // A card's rows after the item's own, as shown (`list`: its rolled lines; its set's, criticalModifiersList).
  private function lines(c:Object,list:String="modifiersList"):String {
   var shown:Array=[];
   for(var i:int=0;i<c[list].container.numChildren;i++)shown.push(plain(c[list].container.getChildAt(i).textFieldLabel.text.replace(/\s+$/,"")));
   return shown.join("|");
  }
  // A piece's card of a set with a bonus: the bonus's lines under the heading "Set bonus" (the owner,
  // 2026-12-10: hovering a piece shows everything it does), whether the kit wears the set or not.
  private function setOnCard(what:String):void {
   require(lines(card)=="" && card.criticalSeparator.visible && card.criticalSeparator.textField.text=="Set bonus","a piece's card has its set's heading: "+what);
   require(lines(card,"criticalModifiersList")=="Weight limit: +3 kg|Slow from bullets: -10%","a piece's card has its set's lines: "+what+": "+lines(card,"criticalModifiersList"));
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
    Loc=domain.getDefinition("survarium.data.LocalizationData");Loc.setData(texts("english"));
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
    Data=domain.getDefinition("survarium.data.ItemData") as Class;
    Provider=domain.getDefinition("scaleform.clik.data.DataProvider") as Class;
    var Descriptor:Class=domain.getDefinition("survarium.data.ItemDescriptor") as Class;
    var dictionary:Array=[];for(var key:String in NAMES)dictionary.push({dictId:uint(key),name:NAMES[key],item_properties:[]});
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
    var overlay:Sprite=new Sprite();domain.getDefinition("scaleform.clik.controls.ToolTip").tipContainer=overlay;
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
     // Four of five: no mark, the skill's +2 kg alone in the tooltip.
     wearing([HELMET,VEST_COPY,PANTS,GLOVES,OTHER_BOOTS],2);
     card.data=piece(GLOVES,1000+GLOVES);
    }
    if(frame==30) {
     setOnCard("short of a piece");
     require(!bonus().visible,"no mark short of a piece");
     require(weightRows().indexOf("Set bonus")<0 && weightRows().indexOf("Athlete +2 kg")>=0,"no set bonus row short of a piece: "+weightRows());
     // The whole set (the vest a premium copy): the mark left of the helmet, its card on hover, "Set bonus" in the weight's tooltip.
     wearing(WHOLE,5);
     card.data=piece(BOOTS,1000+BOOTS);
    }
    if(frame==40) {
     setOnCard("the set whole");
     require(bonus().visible && bonus().numChildren==2 && bonus().getChildAt(0).width>40,"the mark alone, no word");
     inRoom("English");
     require(markTip()=="Set bonus (total)|Weight limit +3 kg|Slow from bullets -10%","the mark's card: "+markTip());
     var rows:Array=tip().tipData.effects.rows();
     require(rows[0].icon==12 && rows[0].value=="<green>+3 kg</green>" && rows[1].value=="<green>-10%</green>","its lines: the modifier icon, the value in the bonus colour");
     require(weightRows().indexOf("Set bonus +3 kg")>=0 && weightRows().indexOf("Athlete +2 kg")>=0,"the weight's tooltip names the set bonus: "+weightRows());
     // An item of no set: nothing on its card.
     card.data=piece(OTHER_BOOTS,1000+OTHER_BOOTS);
    }
    if(frame==50) {
     require(lines(card)=="" && !card.criticalSeparator.visible && !card.criticalModifiersList.visible,"an item of no set: "+lines(card));
     card.data=piece(NOMAD_VEST,1000+NOMAD_VEST);
     require(!card.criticalSeparator.visible && !card.criticalModifiersList.visible,"a piece of a set of no bonus: nothing of it");
     // A whole set of no bonus: no mark.
     wearing([NOMAD_HELMET,NOMAD_VEST,PANTS,GLOVES,OTHER_BOOTS],2);
     require(!bonus().visible && !tip().tipEnabled && weightRows().indexOf("Set bonus")<0,"nothing for a set of no bonus");
     languages();
     wearing(WHOLE,5);
     card.data=piece(BOOTS,1000+BOOTS);
     if(!shots){finish(null);return;}
     tip().dispatchEvent(new MouseEvent(MouseEvent.MOUSE_OVER));
    }
    if(frame==120)trace("SETBONUS shot whole");
    if(frame==280)finish(null);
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
  // Every language has the weight tooltip's word and the mark's card's title; the mark stays in its room.
  private function languages():void {
   for each(var language:String in HarnessText.LANGUAGES) {
    Loc.setData(texts(language));
    var word:String=Loc.getName("st_srp_armour_set_bonus");
    require(word==HarnessText.DATA[language].st_srp_armour_set_bonus && word.length>0 && word.indexOf("#")<0,language+": "+word);
    var heading:String=Loc.getName("st_srp_armour_set_bonus_total");
    require(heading==HarnessText.DATA[language].st_srp_armour_set_bonus_total && heading.length>word.length && heading.indexOf("#")<0,language+": "+heading);
    wearing(WHOLE,5);
    inRoom(language);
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

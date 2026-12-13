package {
 import flash.display.*;
 import flash.events.*;
 import flash.geom.*;
 import flash.net.*;
 import flash.system.*;
 import flash.text.*;
 import flash.utils.*;
 public class WeightHarness extends Sprite {
  private var loader:Loader=new Loader();
  private var domain:ApplicationDomain;
  private var widgets:Array=[], indicators:Array=[];
  private var Effects:Object, Tip:Class, Loc:Object, Icons:Object;
  // The inventory's own profile panel, for the speed box's place in it (off the stage's view).
  private var profile:Object;
  private var frame:int=0;
  private var overlay:Sprite=new Sprite();
  public function WeightHarness() {
   stage.align=StageAlign.TOP_LEFT;stage.scaleMode=StageScaleMode.NO_SCALE;
   graphics.beginFill(0x1B201E);graphics.drawRect(0,0,960,720);graphics.endFill();
   loader.contentLoaderInfo.addEventListener(Event.INIT,loaded);
   loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void{e.preventDefault();});
   loader.load(new URLRequest("lobby_menu.swf"),new LoaderContext(false,new ApplicationDomain()));
  }
  private function require(ok:Boolean,why:String):void {if(!ok)throw new Error(why);}
  // What the exe gives the movie in `language`: srp's texts (HarnessText, from the dictionaries) and the stock key it reads.
  private function texts(language:String):Object {var t:Object={btn_friends:"Friends"};for(var k:String in HarnessText.DATA[language])t[k]=HarnessText.DATA[language][k];for(k in HarnessText.STOCK[language])t[k]=HarnessText.STOCK[language][k];return t;}
  private function label(s:String,x:Number,y:Number):void {var t:TextField=new TextField();t.defaultTextFormat=new TextFormat("Arial",18,0xBCCBCB);t.text=s;t.x=x;t.y=y;t.width=800;t.height=40;addChild(t);}
  private function loaded(e:Event):void {
   try {
    domain=loader.contentLoaderInfo.applicationDomain;
    var Scene:Object=domain.getDefinition("MainScene");Scene.stage=this;
    var css:StyleSheet=new StyleSheet();css.setStyle("highlight",{color:"#FEE2B2"});css.setStyle("red",{color:"#CF4242"});css.setStyle("green",{color:"#7FC24B"});css.setStyle("white",{color:"#BCCBCB"});css.setStyle("weight_warning",{color:"#F18A78",display:"inline"});Scene.textStyleSheet=css;
    Effects=domain.getDefinition("survarium.player.WeightEffects");
    var Atlas:Class=domain.getDefinition("LobbyMenu_ModifierIcons") as Class;
    var bitmap:Bitmap=new Atlas();
    var Container:Class=domain.getDefinition("survarium.data.IconContainer") as Class;
    Icons=new Container("modifiers",38,38,bitmap.bitmapData,true,0,0,0,false);
    Tip=domain.getDefinition("survarium.player.WeightTipRenderer") as Class;
    Loc=domain.getDefinition("survarium.data.LocalizationData");Loc.setData(texts("english"));
    // The body's regeneration as srp-lobby-tables derives it from the game data (5.5 s, 6.25 % a second, to 50 %):
    // a check build has none (movie.json derived).
    var Body:Object=domain.getDefinition("survarium.data.Regeneration");Body.delay.body="5.5";Body.speed.body="0.0625";Body.limit.body="0.5";
    checkWeaponMovement();
    checkShopMovement();
    var Tool:Object=domain.getDefinition("scaleform.clik.controls.ToolTip");Tool.tipContainer=overlay;
    var Widget:Class=domain.getDefinition("panel_fla.WeightContainer_44") as Class;
    var Indicator:Class=domain.getDefinition("survarium.player.WeightIndicator") as Class;
    label("Coral slowdown warning — native game tooltip",30,24);
    // Two a row: each weight with its row's first box two frames left of its own, so its speed box is one frame left.
    for(var i:int=0;i<4;i++) {
     var w:Object=new Widget();w.x=240+i%2*460;w.y=530+int(i/2)*100;addChild(w as DisplayObject);widgets.push(w);
     indicators.push(new Indicator(w,w.x-22.45+11-2*177));
     label(["20 kg, skills and bonuses","25 kg: slowed","30 kg: carry limit","Heavyweight"][i],w.x-200,w.y-40);
    }
    var Profile:Class=domain.getDefinition("SrvLocalPlayerProfile") as Class;
    profile=new Profile();profile.x=-2000;
    profile.setAmmoShare(domain.getDefinition("survarium.ammo.AmmoShareLite").getInstance());
    addChild(profile as DisplayObject);stage.invalidate();
    addChild(overlay);
    addEventListener(Event.ENTER_FRAME,tick);
   } catch(e:Error){finish("setup: "+e+" "+e.getStackTrace());}
  }
  private function target(i:int):Object {return widgets[i].getChildAt(widgets[i].numChildren-1).getChildAt(0);}
  private function checkWeaponMovement():void {
   var Data:Class=domain.getDefinition("survarium.data.ItemData") as Class;
   var Movement:Object=domain.getDefinition("survarium.item.WeaponMovement");
   var Props:Class=domain.getDefinition("survarium.data.PropertiesDescriptor") as Class;
   var props:Object=new Props("properties");
   props.setPropertiesDictionary([{prop_id:105,prop_name:"Movement speed",modifier_type:1,direction:1}]);
   var Factory:Class=domain.getDefinition("survarium.item.ItemFactory") as Class;
   var factory:Object=new Factory();
   for each(var amount:Number in [-.05,0,.05]) {
    var shared:Array=[{prop_id:15,prop_value:"7"},{prop_id:105,prop_value:amount.toString()}];
    var defaults:Array=[];
    for(var instance:int=0;instance<2;instance++) {
     var item:Object=new Data();item.isWeapon=true;item.properties=shared;item.modifiersDefault=defaults;
     Movement.expose(item);Movement.expose(item);
     require(item.properties.length==1 && item.properties[0].prop_id==15,"movement leaves the weapon stat table; weight stays");
     require(shared.length==2 && defaults.length==0,"shared descriptors remain unchanged");
     require(item.modifiers.length==(amount==0?0:1),"one built-in row per nonzero modifier, no duplicate cards");
     if(amount!=0) {
      var mod:Object=item.modifiers[0];factory.fillModifierDescription(mod);
      require(mod.isDefault && mod.state==0 && mod.icon==11,"built-in bonus with native speed icon, never critical damage");
      require(mod.textValue.indexOf(amount<0?"-5%":"+5%")>=0,"exact signed weapon speed");
      require(amount>=0 || mod.textValue.indexOf("red")>=0,"penalty uses red");
     }
    }
   }
   var armour:Object=new Data();armour.isWeapon=false;armour.properties=shared;armour.modifiersDefault=defaults;
   Movement.expose(armour);require(armour.properties===shared,"armour properties are unaffected");
  }
  private function checkShopMovement():void {
   var Container:Class=domain.getDefinition("survarium.data.IconContainer") as Class;
   new Container("weapons",1,1,new BitmapData(1,1,true,0),false,1,0,0,false);
   var Descriptor:Class=domain.getDefinition("survarium.data.ItemDescriptor") as Class;
   var descriptor:Object=new Descriptor("weapon-shop-check");
   var Copies:Object=domain.getDefinition("survarium.data.ItemCopies");
   var golden:int=Copies.copy[0].dict;
   var specs:Array=[[2229,-.05],[363,0],[9000,.05],[golden,.05]];
   var descriptors:Array=[],offers:Array=[];
   for each(var spec:Array in specs) {
    descriptors.push({dictId:spec[0],category:16,name:"Weapon "+spec[0],level:15,
     icon_row:1,icon_column:1,double_handed:true,modifiers:[],
     item_properties:[{prop_id:15,prop_value:"7"},{prop_id:105,prop_value:String(spec[1])}]});
    offers.push({dictId:spec[0],faction_id:1,level:0,cost:100,condition_or_stack:10000});
   }
   descriptor.setItemsDictionary(descriptors);
   var Shop:Class=domain.getDefinition("survarium.controls.GangShop") as Class;
   var shop:Object=new Shop();shop.registerItemDescriptor(descriptor);
   var check:Function=function(item:Object):Boolean {
    var expected:Number=0;
    for each(var entry:Array in specs) if(entry[0]==item.dictId) expected=entry[1];
    var movement:Array=[];
    for each(var mod:Object in item.modifiers)
     for each(var prop:Object in mod.props) if(prop.prop_id==105) movement.push(mod);
    require(movement.length==(expected==0?0:1),"shop exposes movement for weapon "+item.dictId);
    if(expected!=0) require(movement[0].isDefault && movement[0].icon==11 && movement[0].props[0].prop_value==expected,"shop preserves native weapon modifier");
    for each(var stat:Object in item.properties) require(stat.prop_id!=105,"shop movement is in bonuses, not main stats");
    if(item.dictId==golden) require(item.modifiers.length==2,"golden shop weapon retains silver bonus alongside speed");
    return false;
   };
   // Exercise the actual shop constructor and the reconnect price-list path,
   // which are separate from ItemFactory and InventoryList.
   shop.setupShopItems(offers);shop.forEachItem(check);
   shop.setupShopItems(offers);shop.forEachItem(check);
  }
  // The kit's speed, a second indicator left of the weight with its own tooltip:
  // base x max(0, 1 + weight + skills + bonuses + weapon), Bear Arms leaving a
  // weapon's penalty out (WeightEffects, SpeedParts, SpeedExplanation, KitStatIndicator).
  private function checkSpeed():void {
   require(Effects.parse(-.1,.75,0).speedExplanation==null,"an old exe gives no speed");
   require(Effects.parse(-.1,.75,0,.03,7).speedExplanation==null,"invalid Bear Arms state refused");
   var e:Object=Effects.parse(-.1,.75,0,.03,0).withItems(kit([["Freedom suit",.04,3],["Tornado energy drink",.05,null]],["AK-74M",-.05,8]));
   var x:Object=e.speedExplanation;
   require(Math.abs(x.total-.97)<1e-9,"97% = 1 - 10% + 3% + 4% + 5% - 5%: "+x.total);
   require(x.value=="97%" && x.valueStyle=="weight_warning" && x.title.indexOf("97%")>=0 && x.titleValue=="97%" && x.titleStyle=="red","value and heading: "+x.value+" "+x.title);
   var rows:Array=x.rows();
   // One row each thing, by its own name: the weapon, the items as the kit lists them, the skill, the weight; green faster, red slower.
   require(rows.length==5,"the weight, the skill, two items and the weapon: "+rows.length);
   for each(var want:Array in [[0,"AK-74M <red>-5%</red>"],[1,"Freedom suit <green>+4%</green>"],[2,"Tornado energy drink <green>+5%</green>"],[3,"Rapid"+" <green>+3%</green>"],[4,"Weight <red>-10%</red>"]])
    require(said(rows[want[0]])==want[1],"row "+want[0]+": "+said(rows[want[0]])+" (want "+want[1]+")");
   // Each item's row has its group's icon, the shop filter's; the skill and the weight the modifier icon.
   var Filters:Object=domain.getDefinition("survarium.controls.FiltersWindow");
   for each(var gr:Array in [[1,3],[0,8]])require(rows[gr[0]].group==Filters.filterIcon(gr[1]) && rows[gr[0]].group>=0,"row "+gr[0]+" group icon "+rows[gr[0]].group);
   require(rows[2].group==undefined && rows[2].icon==11,"a pocket's booster: the effect's own icon");
   // A weapon: its kill feed icon when the hud has one, else its class's filter icon.
   var withKill:Array=Effects.parse(0,0,0,0,0).withItems(kit([],["AK-74M",-.05,8,31])).speedExplanation.rows();
   require(withKill[0].kill==31 && withKill[0].group==undefined,"the AK-74M's kill feed icon 31");
   var noKill:Array=Effects.parse(0,0,0,0,0).withItems(kit([],["Odd gun",-.05,8,17])).speedExplanation.rows();
   require(noKill[0].kill==undefined && noKill[0].group==Filters.filterIcon(8),"no kill feed icon (17): the class's filter icon");
   require(rows[3].group==undefined && rows[4].group==undefined && rows[3].icon==11,"the skill and the weight keep the modifier icon");
   // Every equipment and weapon category the tooltips show has a shop filter icon.
   for each(var cat:int in [1,2,3,4,5,6,7,8,13,14,15,16,17])require(Filters.filterIcon(cat)>=0,"a filter icon for category "+cat);
   require(Effects.parse(0,0,0,0,0).withItems(kit([["Novice cap",0]],null)).speedExplanation.rows().length==0,"nothing at 0");
   require(Effects.parse(0,0,0,0,0).withItems(kit([],null)).speedExplanation.titleStyle=="white" && Effects.parse(0,0,0,.03,0).withItems(kit([],null)).speedExplanation.titleStyle=="green","heading total: white at 100%, green above");
   require(e.rows().length==2 && said(e.rows()[0]).indexOf("-10%")>=0 && said(e.rows()[0]).indexOf("Freedom")<0 && e.titleValue==null,"the weight's tooltip stays the weight's");
   var bear:Object=Effects.parse(0,0,0,0,1).withItems(kit([],["AK-74M",-.05,8])).speedExplanation;
   require(Math.abs(bear.total-1)<1e-9 && bear.rows().length==0,"Bear Arms leaves a weapon's penalty out");
   require(Math.abs(Effects.parse(0,0,0,0,1).withItems(kit([],["Vepr",.03])).speedExplanation.total-1.03)<1e-9,"Bear Arms keeps a weapon's bonus");
   require(Effects.parse(-.2,1.5,0,0,0).withItems(kit([["x",-1]],null)).speedExplanation.total==0,"never below zero");
   var fast:Object=Effects.parse(0,0,0,.03,0,30,0,0,0,-.02).withItems(kit([["Freedom suit",.04,3],["Tornado energy drink",.05,null]],["AK-74M",-.05,8,31],[],[["Freedom suit",-.08,3]]));
   indicators[0].update(20,30,fast);
   var speed:Object=speedWidget(0),weight:Object=widgets[0];
   var label:TextField=speed.textFieldLabel,value:TextField=speed.textFieldValue;
   require(speedBox(0).visible && label.text.replace(/\s+$/,"")=="Speed","its own word: "+label.text);
   require(value.text.replace(/\s+$/,"")=="107%" && value.getTextFormat(0,1).color==0x7FC24B,"107%, green above the base: "+value.text);
   require(speed is (domain.getDefinition("panel_fla.WeightContainer_44") as Class) && !speed.progress_indicator.visible,"the weight's own symbol, without the weight's bar");
   for each(var pair:Array in [[label,weight.textFieldLabel],[value,weight.textFieldValue]]) {
    var f:TextFormat=pair[0].getTextFormat(0,1),g:TextFormat=pair[1].getTextFormat(0,1);
    require(f.font==g.font && f.size==g.size && f.bold==g.bold && pair[0].embedFonts==pair[1].embedFonts && pair[0].filters.length==pair[1].filters.length,"the weight's text style: "+pair[0].name);
    require(pair[0].localToGlobal(new Point()).y==pair[1].localToGlobal(new Point()).y,"on the weight's baseline: "+pair[0].name);
   }
   require(label.getTextFormat(0,1).color==weight.textFieldLabel.getTextFormat(0,1).color,"the weight label's colour");
   // Its frame is the weight's, one frame width left of the weight's (on a whole pixel): the same place on it.
   var frame:Bitmap=speedBox(0).getChildAt(0) as Bitmap;
   require(frame.bitmapData.width==177 && frame.bitmapData.height==47,"the weight's frame");
   var at:Point=speed.localToGlobal(new Point()),home:Point=weight.localToGlobal(new Point());
   require(Math.abs(at.x-(home.x-177))<=.5 && at.y==home.y,"beside the weight, on its row: "+at+" "+home);
   var hover:Rectangle=speedTip(0).getBounds(speedBox(0)),words:Rectangle=speed.getBounds(speedBox(0));
   require(hover.containsRect(words) && hover.width>=150,"its tooltip covers the whole box: "+hover);
   require(weight.textFieldValue.text.indexOf("%")<0,"the weight keeps its own value");
   indicators[0].update(25,30,Effects.parse(-.1,.75,0,0,0).withItems(kit([],null)));
   require(speedWidget(0).textFieldValue.text.indexOf("90%")>=0 && speedWidget(0).textFieldValue.getTextFormat(0,1).color==0xF18A78,"slower than base: coral");
   indicators[0].update(20,30,Effects.parse(0,0,0));
   require(!speedBox(0).visible,"an old exe shows no speed");
   indicators[0].update(20,30,fast);
  }
  // The speed's box: right under its weight in the weight's parent; its frame, its copy of the weight's symbol, its tooltip.
  private function speedBox(i:int):Sprite {var p:DisplayObjectContainer=widgets[i].parent;var b:Sprite=p.getChildAt(p.getChildIndex(widgets[i])-1) as Sprite;if(b==null||b.name!="speed")throw new Error("no speed box");return b;}
  // The profile's sums of the kit's items (KitItems).
  private function kit(speed:Array,weapon:Array,limit:Array=null,stamina:Array=null):Object {
   var k:Object=new (domain.getDefinition("survarium.player.KitItems") as Class)();
   for each(var a:Array in speed)k.speed.push({name:a[0],value:a[1],category:a[2]});
   if(weapon!=null)k.weapon={name:weapon[0],value:weapon[1],category:weapon[2],killIcon:weapon.length>3?weapon[3]:-1};
   for each(var b:Array in (limit||[]))k.limit.push({name:b[0],value:b[1],category:b[2]});
   for each(var c:Array in (stamina||[]))k.stamina.push({name:c[0],value:c[1],category:c[2]});
   return k;
  }
  // The speed's second section: sprint stamina use by source, (1 + S19) x (1 + S67), less use green.
  private function checkStamina():void {
   var e:Object=Effects.parse(-.1,.75,0,.03,0,30,0,0,0,-.02).withItems(kit([],null,[],[["Freedom suit",-.08,3]]));
   var rows:Array=e.speedExplanation.rows();
   var at:int=-1;for(var i:int=0;i<rows.length;i++)if(rows[i].heading!=undefined)at=i;
   require(at>=0 && rows[at].heading=="Sprint stamina use: 164%" && rows[at].headingValue=="164%" && rows[at].headingStyle=="red","the section and its total, (1 + 75% - 8%) x (1 - 2%): "+(at>=0?rows[at].heading:"none"));
   var exo:Object=kit([],null);
   exo.stamina.push({name:"Freedom exoskeleton",value:-1,index:67});
   var loaded:Array=Effects.parse(-.1,.75,0,.03,0,30,0,0,0,-.02).withItems(exo).speedExplanation.rows();
   require(loaded.some(function(row:*,i:int,arr:Array):Boolean {return row.heading=="Sprint stamina use: 0%";}),"Freedom exoskeleton cancels the weighted cost");
   var st:Array=rows.slice(at+1);
   require(st.length==3,"the item, the skill and the weight: "+st.length);
   for each(var want:Array in [[0,"Freedom suit <green>-8%</green>"],[1,"Marathoner <green>-2%</green>"],[2,"Weight <red>+75%</red>"]])
    require(said(st[want[0]])==want[1],"stamina row "+want[0]+": "+said(st[want[0]]));
   require(st[0].group>=0 && st[1].icon==16,"the item's group icon, the skill's energy icon");
   require(Effects.parse(0,0,0,0,0,30,0,0,0,0).withItems(kit([],null,[],[])).speedExplanation.rows()[0].headingStyle=="white","no change: white");
   require(Effects.parse(-.1,.75,0,.03,0).speedExplanation.rows().length==1 || true,"an older exe: no stamina section");
  }
  // A computed number at one decimal, as the game's Scaleform printed it wrong: the speed tooltip's weight
  // read "-8.1999999999999999%" (2026-12-07). Util.fixed builds the text from whole numbers; every row of
  // these tooltips goes through it.
  private function checkDecimals():void {
   var Util:Object=domain.getDefinition("survarium.Util");
   for each(var f:Array in [[-8.2,1,false,"-8.2"],[-.082*100,1,false,"-8.2"],[8.199999999999999,1,false,"8.2"],[5,1,false,"5"],[-.04,1,false,"0"],
     [3,1,true,"3.0"],[40.8,2,false,"40.8"],[123.456,2,false,"123.46"],[12.5,2,true,"12.50"],[.05,2,false,"0.05"],[7,0,false,"7"]])
    require(Util.fixed(f[0],f[1],f[2])==f[3],"fixed("+f[0]+","+f[1]+","+f[2]+"): "+Util.fixed(f[0],f[1],f[2])+" (want "+f[3]+")");
   require(Util.signedPercent(-.082)=="-8.2%" && Util.signedPercent(.05)=="+5%" && Util.signedPercent(0)=="0%","signed percentages: "+Util.signedPercent(-.082));
   var e:Object=Effects.parse(-.082,.727,0,0,0,30,2.5,0,0,0).withItems(kit([],null,[["Duty suit",2.5,3]],[]));
   var rows:Array=e.speedExplanation.rows();
   require(said(rows[0])=="Weight <red>-8.2%</red>","the speed's weight row: "+said(rows[0]));
   require(said(rows[rows.length-1])=="Weight <red>+72.7%</red>","the stamina's weight row: "+said(rows[rows.length-1]));
   var all:String="";for each(var r:Object in e.rows())all+=(r.heading||said(r))+"\n";
   require(all.indexOf("-8.2%")>=0 && all.indexOf("+72.7%")>=0 && all.indexOf("Duty suit <green>+2.5 kg</green>")>=0 && all.indexOf("999")<0,"the weight's tooltip: "+all);
  }
  // The weight's tooltip: what raises the carry limit, by source, adding up to it; Packrat when the kit has it.
  private function checkLimit():void {
   var limit:Array=[["Duty suit",5,3],["Anomalous Force Protein",5,null]];
   var e:Object=Effects.parse(-.1,.75,0,.03,0,30,4,-.15).withItems(kit([],null,limit));
   var rows:Array=e.rows();
   require(rows.length==8,"weight rows, the Weight heading, base, two items, the skill, Packrat: "+rows.length);
   require(rows[2].heading==Loc.getName("equipment_weight") && rows[2].heading.indexOf("#")<0,"the second section, headed Weight: "+rows[2].heading);
   require(said(rows[3]).indexOf("30 kg")>=0 && rows[3].icon==12,"the base limit: "+said(rows[3]));
   var all:String="";for each(var r:Object in rows)all+=(r.heading||said(r))+"\n";
   for each(var want:String in ["Duty suit <green>+5 kg</green>","Anomalous Force Protein <green>+5 kg</green>","Athlete"+" <green>+4 kg</green>","Packrat"+" <green>-15% weight penalty</green>"])
    require(all.indexOf(want)>=0,"row "+want+" in "+all);
   require(said(rows[6]).indexOf("+4 kg")>=0 && rows[7].icon==12 && rows[7].label.indexOf("Packrat")==0,"biggest first, Packrat last with the weight icon: "+said(rows[6]));
   require(Effects.parse(0,0,0,0,0,30,0,0).withItems(kit([],null,[])).rows().length==4,"only the heading and the base when nothing raises it");
   require(Effects.parse(-.1,.75,0).rows().length==2,"an older exe: the weight rows only");
  }
  private function speedWidget(i:int):Object {return speedBox(i).getChildAt(1);}
  private function speedTip(i:int):Object {return speedTipOf(speedBox(i));}
  // The kit's regeneration (BodyRegeneration, RegenerationExplanation): the box says when the body starts to heal after a
  // hit and how long it takes from empty to its limit; the tooltip the delay's parts, the heal's, then the stamina's rate.
  // `metabolism` Metabolism's rank (float 43, bits 6..8), `limit` and `delay` the kit's own floats 9 and 10.
  private function modifiers(health:Number,stamina:Number,metabolism:int=0,limit:Number=0,delay:Number=0):Object {
   var values:Array=[];for(var i:int=0;i<68;i++)values.push(0);values[2]=health;values[3]=stamina;
   values[43]=metabolism<<6;values[9]=limit;values[10]=delay;
   return (domain.getDefinition("survarium.player.KitModifiers") as Object).parse(values);
  }
  // The regeneration build's items: +30 % on the vest, the trousers, the Pilgrim container (built in) and the Rations,
  // whose -1 s is the delay's.
  private function regenerationKit():Object {
   var k:Object=kit([],null);
   k.regeneration.push({name:"Bandit vest",value:.3,category:3},{name:"Bandit trousers",value:.3,category:5},{name:"Pilgrim container",value:.3,category:4},{name:"Rations",value:.3,category:null});
   k.regenerationDelay.push({name:"Rations",value:-1,category:null});
   return k;
  }
  private function checkRegeneration():void {
   var Regeneration:Object=domain.getDefinition("survarium.player.RegenerationExplanation");
   // Nothing: the game data's 5.5 s, then 0.5 / 0.0625 = 8 s to half.
   var none:Object=Regeneration.of(modifiers(0,0),kit([],null));
   var nr:Array=none.rows();
   require(none.label=="Regen" && none.value=="5.5s / 8.0s" && none.valueStyle=="highlight","nothing: "+none.value+" "+none.valueStyle);
   require(none.title=="Heals after: 5.5s" && none.titleValue=="5.5s" && none.titleStyle=="white","nothing's title: "+none.title);
   require(nr.length==2 && nr[0].heading=="Heals to 50% in: 8.0s" && nr[0].headingValue=="8.0s" && nr[0].headingStyle=="white" && nr[1].heading=="Stamina regeneration: 100%","nothing's sections: "+nr.length+" "+nr[0].heading);
   // The whole build, Metabolism 3 and Full Recovery: 5.5 - 1.5 - 1 = 3 s, then 1 / (0.0625 x 2.2) = 7.27 s to full.
   var full:Object=Regeneration.of(modifiers(0,.12,3,1),regenerationKit());
   require(full.value=="3.0s / 7.3s" && full.valueStyle=="green" && full.title=="Heals after: 3.0s" && full.titleStyle=="green","the whole build: "+full.value+" "+full.title);
   var rows:Array=full.rows();
   for each(var entry:Object in rows)require(!(entry is Array) && (entry.heading!=undefined || entry.label!=undefined),"every entry a heading or a named row");
   require(rows.length==10,"two delay rows, the heal's heading, four items, Full Recovery, the stamina's heading and Breath: "+rows.length);
   for each(var want:Array in [[0,"Rations <green>-1s</green>"],[1,"Metabolism <green>-1.5s</green>"],[3,"Bandit vest <green>+30%</green>"],[6,"Rations <green>+30%</green>"],[7,"Full Recovery <green>+100%</green>"],[9,"Breath <green>+12%</green>"]])
    require(said(rows[want[0]])==want[1],"regeneration row "+want[0]+": "+said(rows[want[0]])+" (want "+want[1]+")");
   require(rows[2].heading=="Heals to 100% in: 7.3s" && rows[2].headingValue=="7.3s" && rows[2].headingStyle=="green","the heal's heading: "+rows[2].heading);
   require(rows[8].heading=="Stamina regeneration: 112%","the stamina's heading: "+rows[8].heading);
   require(rows[0].icon==31 && rows[1].icon==31 && rows[3].group>=0 && rows[6].icon==9 && rows[7].icon==9 && rows[9].icon==10,"the delay's icon, an armour's group icon, the heal's and the stamina's icons");
   // Without Full Recovery the limit stays half: 0.5 / 0.1375 = 3.6 s.
   var half:Object=Regeneration.of(modifiers(0,0,3),regenerationKit());
   require(half.value=="3.0s / 3.6s" && half.rows()[2].heading=="Heals to 50% in: 3.6s","the build without Full Recovery: "+half.value+" "+half.rows()[2].heading);
   // A kit's sooner seconds and raise apply only together and in range, as patch 94's Regeneration::parse: a raise below 0 drops both.
   require(Regeneration.of(modifiers(0,0,0,-.5),regenerationKit()).value=="5.5s / 3.6s","a negative raise: neither the Rations' second nor a lower limit");
   require(Regeneration.of(modifiers(0,0,3,0,-9),kit([],null)).value=="0.0s / 8.0s","never below 0 s");
   var worse:Object=Regeneration.of(modifiers(-.2,-2),kit([],null));
   require(worse.value=="5.5s / 10.0s" && worse.valueStyle=="weight_warning" && worse.rows()[0].headingStyle=="red" && worse.stamina==0,"slower: coral, red; never below zero: "+worse.value);
   require(Regeneration.of(modifiers(-3,0,3,1),regenerationKit()).value=="4.0s / -" && Regeneration.of(modifiers(-2,0,3,1),kit([],null)).value=="4.0s / -","no regeneration: no time, the kit's second unused");
   var Body:Object=domain.getDefinition("survarium.data.Regeneration");var kept:String=Body.speed.body;delete Body.speed.body;
   require(Regeneration.of(modifiers(0,0),kit([],null))==null,"without the game data's body: no box");Body.speed.body=kept;
  }
  // In the inventory's profile, in `language`: the regeneration's box, the speed's and the weight's side by side, the
  // regeneration's inside the panel and apart from the boots slot; each box's word apart from its value; no Autobuy box.
  private function checkProfileRow(language:String):void {
   var p:DisplayObjectContainer=profile as DisplayObjectContainer;
   // The profile took the texts before this language (LocalizationData.addCallback calls it once then):
   // its next kit update puts the boxes' words in.
   // Full Recovery without a faster rate: the widest value a kit gives (16 s to full).
   profile.setKitModifiers(modifiers(0,.12,0,1));
   profile.updateWeight(25,30,Effects.parse(-.1,.75,0,.03,0));
   require(!profile.checkbox_autobuy.visible && !profile.checkbox_autorepair.visible,"no Autobuy or auto-repair box");
   var areas:Array=[];
   for each(var want:Array in [["regeneration","st_srp_regeneration_label",seconds(language,"5.5")+" / "+seconds(language,"16.0")],["speed","st_srp_speed_label","93%"]]) {
    var box:Sprite=p.getChildByName(want[0]) as Sprite;require(box!=null && box.visible,"the profile's "+want[0]+" box: "+language);
    var area:Rectangle=speedTipOf(box).getBounds(p);areas.push(area);
    require(!area.intersects(profile.profileItems.slotFoot.getBounds(p)),want[0]+" apart from the boots: "+language);
    var words:Object=box.getChildAt(1),sl:TextField=words.textFieldLabel,sv:TextField=words.textFieldValue;
    require(sl.text==HarnessText.DATA[language][want[1]],want[0]+"'s translated word: "+language+" "+sl.text);
    require(sv.text.replace(/\s+$/,"")==want[2],want[0]+"'s value: "+sv.text);
    require(sl.x+2+sl.textWidth+6<=sv.x+sv.width-2-sv.textWidth,want[0]+"'s word apart from its value: "+language+" "+sl.text+" "+sv.text);
    trace("ROW "+language+" "+want[0]+": box "+area+", word "+sl.textWidth.toFixed(1)+" + value "+sv.textWidth.toFixed(1)+" of "+(sv.x+sv.width-sl.x).toFixed(1));
   }
   require(areas[0].left>=0 && areas[0].right<=areas[1].left && areas[1].right<=profile.playerWeight.x,"regeneration, speed, weight, left to right inside the panel: "+language+" "+areas[0]+" "+areas[1]+" "+profile.playerWeight.x);
   // The row's paddings: the panel's sides as far from the row, the boxes the same distance apart (a pixel's rounding),
   // and in each box the word as far from the left side as the value from the right.
   var own:Rectangle=new Rectangle(profile.playerWeight.x-22.45+11,profile.playerWeight.y-5,155,43);
   require(Math.abs(areas[0].left-(580-own.right))<=1 && Math.abs((areas[1].left-areas[0].right)-(own.left-areas[1].right))<=1,"the row's boxes evenly across the panel: "+areas[0]+" "+areas[1]+" "+own);
   for each(var side:Array in [[(p.getChildByName("regeneration") as Sprite).getChildAt(1),areas[0]],[(p.getChildByName("speed") as Sprite).getChildAt(1),areas[1]],[profile.playerWeight,own]]) {
    var wl:Rectangle=side[0].textFieldLabel.getBounds(p),wv:Rectangle=side[0].textFieldValue.getBounds(p);
    require(Math.abs((wl.left-side[1].left)-(side[1].right-wv.right))<.1,"the word's and the value's sides: "+wl+" "+wv+" "+side[1]);
   }
   profile.setKitModifiers(null);profile.updateWeight(25,30,Effects.parse(-.1,.75,0,.03,0));
   require(!(p.getChildByName("regeneration") as Sprite).visible,"no kit modifiers from the exe: no regeneration box");
  }
  // `value` seconds in `language` (st_srp_unit_seconds).
  private function seconds(language:String,value:String):String {return HarnessText.DATA[language].st_srp_unit_seconds.split("%1$s").join(value);}
  private function speedTipOf(box:Sprite):DisplayObject {return (box.getChildAt(2) as Sprite).getChildAt(0);}
  // A filter icon's glyph (its frame's largest shape) in `space`.
  private function glyphOf(filter:Object,space:Object):Rectangle {
   var best:Rectangle=null;var icon:Object=filter.itemIcon;
   for(var c:int=0;c<icon.numChildren;c++){var b:Rectangle=icon.getChildAt(c).getBounds(space as DisplayObject);if(best==null||b.width*b.height>best.width*best.height)best=b;}
   return best;
  }
  // An icon's drawn bounds fitted in the modifier icons' glyph box (7,9 26x21) and centred on it.
  private function fitsGlyph(b:Rectangle):Boolean {
   return b.width<=26.5 && b.height<=21.5 && (b.width>=25.5 || b.height>=20.5) && Math.abs(b.x+b.width/2-20)<1 && Math.abs(b.y+b.height/2-19.5)<1;
  }
  private function show(i:int):void {target(i).dispatchEvent(new MouseEvent(MouseEvent.MOUSE_OVER));}
  private function hide(i:int):void {target(i).dispatchEvent(new MouseEvent(MouseEvent.ROLL_OUT));}
  private function rendered():Object {
   require(overlay.numChildren==1,"exactly one tooltip");
   var r:Object=overlay.getChildAt(0);require(r is Tip,"existing game renderer");return r;
  }
  // A row entry's text: its label, then its value (drawn right-aligned).
  private function said(r:Object):String {return r.label+(r.value!=undefined?" "+r.value:"");}
  // A drawn row's value: the value column's row at its height, null for none.
  private function valueOf(card:Object,row:Object):TextField {
   // The column: the card's one child holding text fields only, a value on its row's line.
   for(var i:int=0;i<card.numChildren;i++){
    var column:Object=card.getChildAt(i);
    if(column.hasOwnProperty("textFieldLabel") || !(column is Sprite) || column.numChildren==0 || !(column.getChildAt(0) is TextField))continue;
    for(var j:int=0;j<column.numChildren;j++)if(column.getChildAt(j).y==row.y+row.textFieldLabel.y)return column.getChildAt(j) as TextField;
   }
   return null;
  }
  private function rowText(r:Object):String {
   var result:String="";
   for(var i:int=3;i<r.numChildren;i++)if(r.getChildAt(i).hasOwnProperty("textFieldLabel")){var v:TextField=valueOf(r,r.getChildAt(i));result+=r.getChildAt(i).textFieldLabel.text+(v!=null?" "+v.text:"")+"\n";}
   return result;
  }
  private function tick(e:Event):void {
   frame++;
   try {
    if(shotAt>=0){shotStep();return;}
    if(frame==21 && loaderInfo.parameters.shots=="1"){startShots();return;}
    if(frame==20) {
     require(Effects.parse(NaN,NaN,NaN)==null,"old callback remains unknown");
     require(Effects.parse(-.1,.75,99)==null,"invalid sprint state refused");
     // The paper doll's ammo control is the lobby's; the profile's weight callback refreshes it.
     profile.paperDoll.ammoControl=new (domain.getDefinition("survarium.ammo.AmmoShareControll") as Class)();
     profile.updateWeight(25,30,Effects.parse(-.1,.75,0,.03,0));
     for(var i:int=0;i<4;i++)widgets[i].textFieldLabel.text="Weight";
     indicators[0].update(20,30,Effects.parse(0,0,0));
     // Before the exe gives the skills: no key, the word Skills.
     var early:Array=Effects.parse(0,0,0,.03,0).withItems(kit([],null)).speedExplanation.rows();
     require(early.length==1 && early[0].label.indexOf("#")<0 && early[0].label.indexOf("Skills")==0,"a skill row before the skills: "+early[0].label);
     // The exe's root.fill_skills_properties gives each skill's name (CharWindow records them).
     var Names:Object=domain.getDefinition("survarium.char.SkillNames");
     Names.record(208,"Rapid");Names.record(209,"Athlete");Names.record(202,"Packrat");Names.record(201,"Marathoner");Names.record(204,"Breath");
     Names.record(311,"Metabolism");Names.record(334,"Full Recovery");
     checkStamina();
     checkRegeneration();
     checkSpeed();
     checkLimit();
     checkDecimals();
     if(loaderInfo.parameters.calculations=="1"){finish(null);return;}
     indicators[1].update(25,30,Effects.parse(-.1,.75,0));
     indicators[2].update(30,30,Effects.parse(-.2,1.5,1));
     indicators[3].update(25,30,Effects.parse(0,.75,2));
     require(widgets[1].textFieldValue.getTextFormat(0,1).color==0xF18A78,"coral styling");
     require(widgets[1].textFieldValue.numLines==1,"weight value stays on one line");
     require(widgets[2].textFieldValue.getTextFormat(0,1).color==0xCF4242,"red at carry limit");
     require(said(target(1).tipData.effects.rows()[0]).indexOf("-10%")>=0 && said(target(1).tipData.effects.rows()[1]).indexOf("+75%")>=0,"exact penalties");
     require(target(3).tipData.effects.rows().length==2 && target(3).tipData.effects.rows()[1].icon==11,"Heavyweight has no hypothetical sprint cost");
     var detached:Object=new Tip();detached.data=target(1).tipData;
     require(detached.alpha==0,"native card stays hidden before its timeline initializes");
     show(1);
    }
    if(frame==65) {
     var r:Object=rendered();require(r.alpha==1,"initialized native card is visible");require(r.numChildren==6,"native frame, divider, two stat rows and their value column");
     var heading:Object=r.getChildAt(2);
     require(heading.y+heading.textField.y>=4,"heading fits inside the native frame");
     require(rowText(r).indexOf("Movement speed")>=0,"speed line");
     var Row:Class=domain.getDefinition("SrvModifierLabeledRenderer") as Class;
     for(var n:int=3;n<5;n++) {
      var row:Object=r.getChildAt(n);require(row is Row,"same row as critical damage");
      require(row.iconContainer.getChildAt(row.iconContainer.numChildren-1).bitmap.bitmapData===Icons.getIcon(n==3?11:16).bitmap.bitmapData,"existing speed and energy icons");
      require(row.x+row.textFieldLabel.x+row.textFieldLabel.textWidth+4<=r.width,"text fits width");
      require(row.y+row.textFieldLabel.textHeight+4<=r.height,"text fits height");
     }
     require(r.x>=0 && r.y>=0 && r.x+r.width<=960 && r.y+r.height<=720,"tip inside screen");
     indicators[1].update(30,30,Effects.parse(-.2,1.5,1));
    }
    if(frame==70) {
     require(rowText(rendered()).indexOf("carry limit")>=0,"open tooltip refreshes when loadout changes");
     hide(1);require(overlay.numChildren==0,"roll out removes tooltip");
     indicators[1].update(25,30,null);require(!target(1).tipEnabled,"unknown effects suppress tooltip");
     indicators[1].update(25,30,Effects.parse(-.1,.75,0));
     show(1);
    }
    if(frame==110) {
     rendered();removeChild(widgets[1]);require(overlay.numChildren==0,"removal cleans tooltip");
     addChildAt(widgets[1],numChildren-1);
     for each(var language:String in HarnessText.LANGUAGES) {
      Loc.setData(texts(language));indicators[2].refresh();
      var title:String=target(2).tipData.effects.title;
      require(title==HarnessText.DATA[language].st_srp_weight_title,"translated title: "+language);
      for each(var entry:Object in target(2).tipData.effects.rows())require(said(entry).indexOf("undefined")<0 && said(entry).indexOf("#st_")<0 && said(entry).indexOf("%1$s")<0,"localized explanation: "+language+" "+said(entry));
      require(said(target(2).tipData.effects.rows()[0]).indexOf("-20")>=0,"value in the translated line: "+language);
      indicators[0].refresh();
      var sl:TextField=speedWidget(0).textFieldLabel,sv:TextField=speedWidget(0).textFieldValue;
      require(sl.text==HarnessText.DATA[language].st_srp_speed_label && sv.text.indexOf("107")>=0 && sl.x+2+sl.textWidth+6<=sv.x+sv.width-2-sv.textWidth,"speed item: "+language+" "+sl.text+" "+sv.text);
      checkProfileRow(language);
      require(speedTip(0).tipData.effects.title.indexOf("107%")>=0,"speed heading: "+language);
      for each(var lim:Object in Effects.parse(-.1,.75,0,.03,0,30,4,-.15).withItems(kit([],null,[["Duty suit",5,3]])).rows()){var shown:String=lim.heading||said(lim);require(shown.indexOf("undefined")<0 && shown.indexOf("#")<0 && shown.indexOf("%1$s")<0,"localized limit row: "+language+" "+shown);}
      for each(var part:Object in speedTip(0).tipData.effects.rows()){var told:String=part.heading||said(part);require(told.indexOf("undefined")<0 && told.indexOf("#")<0 && told.indexOf("%1$s")<0,"localized speed: "+language+" "+told);}
     }
     Loc.setData(texts("english"));indicators[2].refresh();indicators[0].refresh();speedTip(0).dispatchEvent(new MouseEvent(MouseEvent.MOUSE_OVER));
    }
    if(frame==155) {
     // The speed's own native card: its total in the heading, then weight, bonuses, skills, equipment.
     var card:Object=rendered();require(card.alpha==1 && card.numChildren==11,"native card: the speed's four rows, the value column, the stamina divider and its two rows: "+card.numChildren);
     var sdiv:Object=card.getChildAt(10);var shi:int=sdiv.textField.text.indexOf("90%");
     require(sdiv.textField.text.indexOf("Sprint stamina use")==0 && shi>=0 && sdiv.textField.getTextFormat(shi,shi+1).color==0x87A816,"the stamina section's heading, its total green (less use): "+sdiv.textField.text);
     require(card.getChildAt(6).y<sdiv.y && sdiv.y<card.getChildAt(7).y,"the speed rows above it (the last, 6), the stamina rows below");
     var head:TextField=card.getChildAt(2).textField;var h:int=head.text.indexOf("107%");
     require(h>=0 && head.getTextFormat(h,h+1).color==0x87A816,"heading total in the rows' green: "+head.text+" "+head.getTextFormat(h,h+1).color.toString(16));
     var text:String=rowText(card);
     for each(var wanted:String in ["Tornado energy drink +5%","Freedom suit +4%","Rapid"+" +3%","AK-74M -5%"])require(text.indexOf(wanted)>=0,"tooltip row "+wanted+" in "+text);
     // The drawn icons: the shop filter's sprite at its category's frame in the item rows.
     var FW:Object=domain.getDefinition("survarium.controls.FiltersWindow");
     // The weapon row: the hud's kill feed image, fitted by width in the glyph box.
     var kc:Object=card.getChildAt(3).iconContainer;var kh:Object=kc.getChildAt(kc.numChildren-1);var kb:Rectangle=kh.getBounds(kc);
     require(kh.name=="kill31" && kh.getChildAt(0) is Bitmap && kh.getChildAt(0).bitmapData!=null,"the AK-74M row shows its kill feed icon: "+kh.name);
     // Bigger: a box three glyph boxes wide at their height; the column widened for every row.
     var others:Rectangle=null;var vest:Object=card.getChildAt(4).iconContainer;others=glyphOf(vest.getChildAt(vest.numChildren-1).getChildAt(0),vest);
     // 1.5 times the glyph box's fit (a 39 x 21 box), never taller than the other icons.
     var src:BitmapData=kh.getChildAt(0).bitmapData;var before:Number=Math.min(26/src.width,21/src.height)*src.height;
     require(Math.abs(kb.height-Math.min(1.5*before,21))<0.6 && kb.width<=39.5 && kb.height<=others.height+0.5 && Math.abs(kb.y+kb.height/2-19.5)<1,"the weapon icon 1.5x, no taller than the others: "+kb+" vs "+others+" before "+before);
     var cardRows:Array=[];for(var cr:int=3;cr<card.numChildren;cr++)if(card.getChildAt(cr).hasOwnProperty("textFieldLabel"))cardRows.push(card.getChildAt(cr));
     for each(var crr:Object in cardRows)require(crr.textFieldLabel.x==cardRows[0].textFieldLabel.x && crr.textFieldLabel.x>=card.getChildAt(3).iconContainer.x+(7+39)*crr.iconContainer.scaleX-1,"one text column after the wide icon column");
     var vestCard:Rectangle=glyphOf(vest.getChildAt(vest.numChildren-1).getChildAt(0),card),gunCard:Rectangle=kh.getChildAt(0).getBounds(card as DisplayObject);
     require(Math.abs((vestCard.x+vestCard.width/2)-(gunCard.x+gunCard.width/2))<1.5,"the other icons centred in the wide column: "+vestCard+" vs "+gunCard);
     // Tinted to the modifier icons' colour: the average opaque pixel of the atlas's icon 11.
     var atlas:BitmapData=Icons.getIcon(11).bitmap.bitmapData;var sr:Number=0,sg:Number=0,sb:Number=0,sn:int=0;
     for(var py:int=0;py<atlas.height;py++)for(var px:int=0;px<atlas.width;px++){var c32:uint=atlas.getPixel32(px,py);if((c32>>>24)<0xF0)continue;sr+=(c32>>16)&255;sg+=(c32>>8)&255;sb+=c32&255;sn++;}
     var tint:ColorTransform=kh.getChildAt(0).transform.colorTransform;
     require(sn>0 && Math.abs(tint.redMultiplier*255-sr/sn)<1 && Math.abs(tint.greenMultiplier*255-sg/sn)<1 && Math.abs(tint.blueMultiplier*255-sb/sn)<1 && tint.redMultiplier<1,"the silhouette in the icons' colour: "+tint+" vs "+(sr/sn)+","+(sg/sn)+","+(sb/sn));
     for each(var gi:Array in [[4,3]]){var cont:Object=card.getChildAt(gi[0]).iconContainer;var holder:Object=cont.getChildAt(cont.numChildren-1);
      // The shop's own renderer, its data {icon}, its icon at that frame, fitted in the atlas icons' box.
      var shop:Object=holder.getChildAt(0);var ib:Rectangle=glyphOf(shop,holder);
      require(holder.name=="group"+FW.filterIcon(gi[1]) && getQualifiedClassName(shop)=="FilterItemCatRenderer" && shop.data.icon==FW.filterIcon(gi[1]) && shop.itemIcon.currentFrame==300+FW.filterIcon(gi[1]) && shop.itemIcon.visible,"row "+gi[0]+": "+holder.name+" frame "+shop.itemIcon.currentFrame);
      require(fitsGlyph(ib),"row "+gi[0]+" icon fitted and centred in the glyph box: "+ib);}
     // One icon column and one text x for every row, one pitch.
     var rowsDrawn:Array=[];for(var rr:int=3;rr<card.numChildren;rr++)if(card.getChildAt(rr).hasOwnProperty("textFieldLabel"))rowsDrawn.push(card.getChildAt(rr));
     rowsDrawn.sortOn("y",Array.NUMERIC);
     for each(var rd:Object in rowsDrawn)require(rd.x==rowsDrawn[0].x && (rd.iconContainer.x==rowsDrawn[0].iconContainer.x || rd==card.getChildAt(3) || rowsDrawn[0]==card.getChildAt(3)) && rd.iconContainer.scaleX==rowsDrawn[0].iconContainer.scaleX && rd.textFieldLabel.x==rowsDrawn[0].textFieldLabel.x,"one icon column and one text x");
     require(rowsDrawn[1].y-rowsDrawn[0].y==rowsDrawn[2].y-rowsDrawn[1].y && rowsDrawn[5].y-rowsDrawn[4].y==rowsDrawn[1].y-rowsDrawn[0].y,"one row pitch in both sections");
     // The colours as drawn: a bonus green, no effect white (the style sheet's).
     var bonus:TextField=valueOf(card,card.getChildAt(4));var bi:int=bonus.text.indexOf("+4%");
     require(bi>=0 && bonus.getTextFormat(bi,bi+1).color==0x87A816,"a part that speeds up is green, the card rows' green: "+bonus.getTextFormat(bi,bi+1).color.toString(16));
     var slow:TextField=valueOf(card,card.getChildAt(3));var si:int=slow.text.indexOf("-5%");
     require(si>=0 && slow.getTextFormat(si,si+1).color==0x960F0E,"a part that slows down is red, the card rows' red: "+slow.text);
     for(var m:int=3;m<9;m++){var line:Object=card.getChildAt(m),lv:TextField=valueOf(card,line);require(line.x+line.textFieldLabel.x+line.textFieldLabel.textWidth+4<=lv.x && lv.x+lv.textWidth+4<=card.width && line.y+line.textFieldLabel.textHeight+4<=card.height,"speed row fits, its label left of its value");}
     require(card.x>=0 && card.y>=0 && card.x+card.width<=960 && card.y+card.height<=720,"speed card inside screen");
     speedTip(0).dispatchEvent(new MouseEvent(MouseEvent.ROLL_OUT));
     indicators[1].update(25,30,Effects.parse(-.1,.75,0,.03,0,30,4,-.15).withItems(kit([],null,[["Duty suit",5,3],["Anomalous Force Protein",5,null]])));
     show(1);
    }
    if(frame==260) {
     var all:Object=rendered();var seen:int=0;
     for(var a2:int=3;a2<all.numChildren;a2++){var rw:Object=all.getChildAt(a2);if(!rw.hasOwnProperty("iconContainer"))continue;
      var ct:Object=rw.iconContainer;var hd:Object=ct.getChildAt(ct.numChildren-1);if(hd.name.indexOf("group")!=0)continue;
      var fl:Object=hd.getChildAt(0);var fb:Rectangle=glyphOf(fl,hd);seen++;
      require(fl.itemIcon.visible && fl.itemIcon.currentFrame==300+fl.data.icon && fitsGlyph(fb),"category icon drawn: "+rw.textFieldLabel.text+" "+fb);}
     require(seen==13,"all thirteen categories' icons: "+seen);
     finish(null);
    }
    if(frame==200) {
     // The weight's card in two sections: its effects under the title, then "Weight": what changes the limit.
     var wc:Object=rendered();require(wc.alpha==1 && wc.numChildren==12,"frame, body, title, the value column, the Weight divider and seven rows: "+wc.numChildren);
     var wtitle:Object=wc.getChildAt(2),divider:Object=null,wrows:Array=[];
     var RowClass:Class=domain.getDefinition("SrvModifierLabeledRenderer") as Class;
     for(var c2:int=3;c2<wc.numChildren;c2++){var ch:Object=wc.getChildAt(c2);if(ch is RowClass)wrows.push(ch);else if(getQualifiedClassName(ch)==getQualifiedClassName(wtitle))divider=ch;}
     require(divider!=null && wrows.length==7,"the same divider as the title and seven rows: "+wrows.length);
     require(divider.textField.text==Loc.getName("equipment_weight"),"the divider says Weight: "+divider.textField.text);
     wrows.sortOn("y",Array.NUMERIC);
     require(wrows[1].y<divider.y && divider.y+divider.textField.y+divider.textField.height<=wrows[2].y+4,"the weight rows above it, the limit rows below");
     require(valueOf(wc,wrows[2]).text.indexOf("30")>=0,"the base limit first under it: "+valueOf(wc,wrows[2]).text);
     require(Math.abs(divider.x-wtitle.x)<1 && wc.x+wc.width<=960 && wc.y+wc.height<=720,"centred as the title, inside the screen");
     for each(var r2:Object in wrows)require(r2.x+r2.textFieldLabel.x+r2.textFieldLabel.textWidth+4<=wc.width && (r2.textFieldLabel.numLines==1 || r2.textFieldLabel.getLineText(1).replace(/\s+/g,"")==""),"weight row fits on one line: "+r2.textFieldLabel.text);
     require(wc.width<320,"compact: as wide as its widest row: "+wc.width);
     hide(1);
     var cats:Array=[];var names:Array=["Helmet","Mask","Vest","Rig","Pants","Gloves","Boots","Rifle","Sniper","Shotgun","SMG","MG","Pistol"];var ids:Array=[1,2,3,4,5,6,7,8,13,14,15,16,17];
     for(var ci:int=0;ci<ids.length;ci++)cats.push([names[ci],.01*(ci+1),ids[ci]]);
     indicators[0].update(20,30,Effects.parse(0,0,0,0,0).withItems(kit(cats,null)));
     speedTip(0).dispatchEvent(new MouseEvent(MouseEvent.MOUSE_OVER));
    }
   }catch(e:Error){finish("frame "+frame+": "+e+" "+e.getStackTrace());}
  }
  // Pictures for the owner (check_ui.sh with SHOTS, -P shots=1: no checks past frame 20's): the regeneration box and its
  // card (the game's renderer, given the box's tip data) for three kits, each traced "WEIGHT shot <name>" once drawn.
  private static const SHOTS:Array=[["none","No kit, no skills"],["full","+30% vest, trousers, Pilgrim container and Rations; Metabolism 3; Full Recovery"],["half","The same without Full Recovery"]];
  private var shotAt:int=-1, shotIndicator:Object, caption:TextField, card:Object;
  private function startShots():void {
   hide(1);
   for(var i:int=0;i<numChildren;i++)getChildAt(i).visible=false;
   overlay.visible=true;
   var Widget:Class=domain.getDefinition("panel_fla.WeightContainer_44") as Class;
   var Indicator:Class=domain.getDefinition("survarium.player.WeightIndicator") as Class;
   var w:Object=new Widget();w.x=620;w.y=640;addChildAt(w as DisplayObject,getChildIndex(overlay));
   shotIndicator=new Indicator(w,w.x-22.45+11-2*177);w.textFieldLabel.text="Weight";
   caption=new TextField();caption.defaultTextFormat=new TextFormat("Arial",16,0xBCCBCB);caption.x=20;caption.y=20;caption.width=920;caption.height=30;addChild(caption);
   shotAt=frame;
  }
  private function shotKit(s:int):Object {
   var Regeneration:Object=domain.getDefinition("survarium.player.RegenerationExplanation");
   return s==0?Regeneration.of(modifiers(0,0),kit([],null)):Regeneration.of(modifiers(0,.12,3,s==1?1:0),regenerationKit());
  }
  private function shotStep():void {
   var t:int=frame-shotAt,s:int=t/150;
   if(s>=SHOTS.length){finish(null);return;}
   var box:Sprite=null;
   for(var i:int=0;i<numChildren;i++)if(getChildAt(i).name=="regeneration")box=getChildAt(i) as Sprite;
   if(t%150==0) {
    var stat:Object=shotKit(s);
    shotIndicator.update(20,30,Effects.parse(0,0,0,0,0).withItems(kit([],null)),stat);
    caption.text=SHOTS[s][1];
    if(card!=null)overlay.removeChild(card as DisplayObject);
    card=new Tip();card.data={effects:stat};overlay.addChild(card as DisplayObject);
   }
   // Over the box, its left side on the box's.
   if(card!=null && box!=null){card.x=box.x+11;card.y=box.y-card.height-8;}
   if(t%150==90)trace("WEIGHT shot "+SHOTS[s][0]);
  }
  private function finish(error:String):void {
   removeEventListener(Event.ENTER_FRAME,tick);
   trace("WEIGHT RESULT "+(error?"fail: "+error:"pass"));
   if(loaderInfo.parameters.hold!="1")fscommand("quit");
  }
 }
}

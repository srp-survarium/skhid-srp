package {
 import flash.display.*;
 import flash.events.*;
 import flash.geom.*;
 import flash.net.*;
 import flash.system.*;
 import flash.text.*;
 import flash.utils.*;
 // The kit's quick places (docs/notes/quick-slots.md) with the lobby movie's own player panel
 // (SrvLocalPlayerProfile) and paper doll, kits given whole as patch 199's exe gives them:
 // - the pockets, then the containers, six places in all; a worn oxygen tank takes no place and
 //   no key in any kit (only the back slot draws it), nor does a backpack;
 // - Artifact Container's container after the pockets, a declined added pocket's red lock before
 //   Artifact Container's slot (srp's `K` row of the presets list);
 // - nothing sent back, the back slot keeps the tank.
 // - each place's key the kit's order: a key picked for a container, a pocket (the place there
 //   taking the other's key), a container fewer (no other key moves), srp's Q row (the tank's old
 //   code 7 no place), another kit's own order.
 // Then the look: tank.png, the quick row of four kits (no tank; a tank; a medkit and a tank; six
 // pockets and a tank). Item icons are the harness's own (a blue "O2" for the tank, a red "+" for
 // the medkit); the slot labels the stock English.
 // Traces QUICK lines, `QUICK shot tank` when the capture is due, `QUICK RESULT pass|fail: ...`.
 public class QuickSlotsHarness extends Sprite {
  private static const W:int=1900, H:int=330;
  private static const MEDKIT:int=219, TANK:int=230, PACK:int=231, BOOSTER:int=232;
  private static const MEDKIT_ID:int=50, TANK_ID:int=60, PACK_ID:int=61;
  private static const BACK:int=3, QUICK_1:int=13, QUICK_4:int=16;
  private static const SHOTS:Array=["no tank: 3 pockets, 1 container","a tank: 3 pockets, 1 container","a medkit, a tank: 4 pockets, 2 containers","a tank: 6 pockets, 1 container"];
  private var loader:Loader=new Loader();
  private var domain:ApplicationDomain;
  private var lobby:Object, profile:Object, doll:Object, Profile:Object, Mark:Object;
  private var inspected:Object;
  private var stock:Object={};
  private var relocated:Array=[];
  private var descriptor:Object, inventory:Object;
  private var failures:Array=[];
  private var step:int=0, wait:int=0, frames:int=0;
  private var places:Array;
  private var shot:Bitmap;
  public function QuickSlotsHarness() {
   var tsv:URLLoader=new URLLoader();
   tsv.addEventListener(Event.COMPLETE,function(e:Event):void {
    for each(var line:String in String(tsv.data).split("\n")) {
     var f:Array=line.split("\t");
     if(f.length==2 && String(f[0]).indexOf("st_")==0) stock[String(f[0]).substr(3)]=f[1];
    }
    stock.pd_artifact=stock.pd_artefact;
    loader.load(new URLRequest("lobby_menu.swf"),new LoaderContext(false,new ApplicationDomain()));
   });
   tsv.load(new URLRequest("english.tsv"));
   loader.contentLoaderInfo.addEventListener(Event.INIT,loaded);
   loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void{e.preventDefault();});
  }
  // The stock texts and srp's (HarnessText: each {QUICK_USE_n} the default key's text, 3..8).
  private function texts():Object {var t:Object={};for(var k:String in stock)t[k]=stock[k];for(k in HarnessText.DATA["english"])t[k]=HarnessText.DATA["english"][k];return t;}
  private function C(name:String):Class {return domain.getDefinition(name) as Class;}
  private function check(ok:Boolean,why:String):void {if(!ok)failures.push(why);}
  // A 171 x 83 icon sheet of one cell: a coloured plate with its text.
  private function plate(color:uint,text:String):BitmapData {
   var b:BitmapData=new BitmapData(171,83,true,0);
   b.fillRect(new Rectangle(50,12,71,59),0xFF000000|color);
   var t:TextField=new TextField();t.defaultTextFormat=new TextFormat("_sans",30,0xFFFFFF,true);t.autoSize=TextFieldAutoSize.LEFT;t.text=text;
   b.draw(t,new Matrix(1,0,0,1,85-t.width/2,41-t.height/2));
   return b;
  }
  private function loaded(e:Event):void {
   var at:String="the classes";
   try {
    domain=loader.contentLoaderInfo.applicationDomain;
    lobby=loader.content;
    addChild(loader);
    domain.getDefinition("MainScene").stage=lobby;
    domain.getDefinition("survarium.data.LocalizationData").setData(texts());
    C("scaleform.clik.controls.ToolTip")["tipContainer"]=new Sprite();
    var Container:Class=C("survarium.data.IconContainer");
    new Container("equipment",171,83,plate(0x3A6EA5,"O2"),true,0,0,0,false);
    new Container("consumables",171,83,plate(0xB0342C,"+"),true,0,0,0,false);
    for each(var icons:String in ["camo","bundles","factionItemIcons"]) new Container(icons,1,1,new BitmapData(1,1,true,0),false,1,0,0,false);
    at="the panel";
    domain.getDefinition("survarium.controls.SrvContextMenu").registerStage(stage,lobby);
    profile=new (C("SrvLocalPlayerProfile"))();
    profile.setAmmoShare(domain.getDefinition("survarium.ammo.AmmoShareLite").getInstance());
    lobby.player_profile=profile;
    profile.perkSwitch.send=function(r:int):void {};
    lobby.addChild(profile);
    inventory=new (C("SrvInventoryReskin"))();
    inventory.name="inventory_list";
    lobby.inventory_list=inventory;
    lobby.addChild(inventory);
    inventory.x=W*3;
    descriptor=new (C("survarium.data.ItemDescriptor"))("quick-slots-check");
    inventory.registerItemDescriptor(descriptor);
    profile._relocateFunction=function(moves:Array):void {for each(var r:Object in moves) relocated.push(r.id+":"+r.sourceSlot);};
    profile.registerInventory(inventory);
    var shop:*=new (C("survarium.controls.GangShop"))();
    profile.paperDoll.ammoControl=new (C("survarium.ammo.AmmoShareControll"))();
    profile.paperDoll.ammoControl.registerShop(shop);
    profile.paperDoll.ammoControl.registerInventory(inventory);
    doll=profile.paperDoll;
    Profile=domain.getDefinition("survarium.player.LocalPlayerProfile");
    // the kit and the pieces told to the exe's lobby character (patch 300): Ruffle has no ExternalInterface
    Profile.exe=function(... call):* { return true; };
    Mark=domain.getDefinition("survarium.player.PerkSlotMark");
    at="the items";
    var Category:Object=C("survarium.constants.ItemCategory");
    descriptor.setItemsDictionary([
     {dictId:BOOSTER,category:Category.MEDKITS,name:"Booster",level:1,icon_row:1,icon_column:1,is_stack:true,fills_whole_pocket:true,modifiers:[],item_properties:[]},
     {dictId:MEDKIT,category:Category.MEDKITS,name:"Medkit",level:1,icon_row:1,icon_column:1,is_stack:true,modifiers:[],item_properties:[]},
     // an oxygen tank: a back piece with an oxygen capacity (prop 11)
     {dictId:TANK,category:Category.RIGS,name:"Oxygen tank",level:1,icon_row:1,icon_column:1,is_stack:false,modifiers:[],item_properties:[{prop_id:11,value:60}]},
     {dictId:PACK,category:Category.RIGS,name:"Backpack",level:1,icon_row:1,icon_column:1,is_stack:false,modifiers:[],item_properties:[{prop_id:10,value:1}]}]);
    inventory.fillSellers([]);
    inventory.sellersTabPage.selectedIndex=0;
    inventory.toggleShopMode(false);
    inventory.filterItems(null);
    inventory.optionControl.checkbox_all_traders.selected=true;
    inventory.setupShopItems([]);
    inventory.setupBundleData([]);
    var owned:Array=[
     {id:MEDKIT_ID,dictId:MEDKIT,faction_id:0,condition_or_stack:20,modifiers:[],rarity_level:0,repair_time:0,reroll_time:0,is_attached_to:0},
     {id:TANK_ID,dictId:TANK,faction_id:0,condition_or_stack:100,modifiers:[],rarity_level:0,repair_time:0,reroll_time:0,is_attached_to:0},
     {id:PACK_ID,dictId:PACK,faction_id:0,condition_or_stack:100,modifiers:[],rarity_level:0,repair_time:0,reroll_time:0,is_attached_to:0}];
    for(var extra:int=1;extra<=5;extra++)
     owned.push({id:MEDKIT_ID+extra,dictId:MEDKIT,faction_id:0,condition_or_stack:20,modifiers:[],rarity_level:0,repair_time:0,reroll_time:0,is_attached_to:0});
    owned.push({id:62,dictId:BOOSTER,faction_id:0,condition_or_stack:1,modifiers:[],rarity_level:0,repair_time:0,reroll_time:0,is_attached_to:0});
    inventory.setupInventoryData(owned);
    addEventListener(Event.ENTER_FRAME,tick);
   } catch(err:Error) {finish("setup at "+at+": "+err+" "+err.getStackTrace());}
  }
  private function slot(quick:int):Object {return doll.getSlotAt(12+quick);}
  private function back():Object {return doll.getSlotAt(BACK);}
  // Kit `id` as patch 199's exe gives it: its pockets and containers, and its items: `worn` on the
  // back (none: 0), a medkit in the pocket `medkit` (none: 0).
  private function kit(id:int,pockets:int,containers:int,worn:int=0,medkit:int=0):void {
   var items:Array=[];
   if(worn!=0) items.push({itemId:worn,slotId:BACK,condition_or_stack:100});
   if(medkit!=0) items.push({itemId:MEDKIT_ID,slotId:medkit,condition_or_stack:4});
   profile.fillProfileItems({profileId:id,items:items,item_slots:pockets,artifact_slots:containers});
  }
  private function occupied(count:int,containers:int,booster:Boolean=false):void {
   var items:Array=[{itemId:TANK_ID,slotId:BACK,condition_or_stack:100}];
   for(var n:int=0;n<count;n++) items.push({itemId:booster && n==0 ? 62 : MEDKIT_ID+n,slotId:QUICK_1+n,condition_or_stack:4});
   profile.fillProfileItems({profileId:1,items:items,item_slots:6,artifact_slots:containers});
  }
  // srp's `K` row of the presets list (kit:container:weapon perk, 0 none, 1 taken, 2 declined).
  private function list(k:String,q:String="Q;1:0,2:0,3:0"):void {
   var rows:Array=["P2;L;0;0;1;0;-1","1;1;0","2;0;-1","3;0;-1","4;0;-1","5;0;-1",k,q];
   var out:Array=[];for(var i:int=0;i<rows.length;i++) out.push({place:2090000000+i,nickname:rows[i],rating:0,change:0});
   check(Profile.presetsTake(out),"the presets' rows are taken");
  }
  private function marks():Array {
   var d:DisplayObjectContainer=doll as DisplayObjectContainer, out:Array=[];
   for(var i:int=0;i<d.numChildren;i++) if(d.getChildAt(i) is (Mark as Class)) out.push(d.getChildAt(i));
   return out;
  }
  private function atPlace(p:int):Object {
   for(var q:int=1;q<=6;q++) if(slot(q).visible && Math.abs(slot(q).x-places[p-1].x)<12 && slot(q).y==places[p-1].y) return slot(q);
   return null;
  }
  // The quick places as drawn, in order: p a pocket (m holding the medkit), t the tank (never), c a
  // container, r a closed pocket (locked, empty); * Artifact Container's mark on it.
  private function layout():String {
   var out:Array=[], cm:Object=marks()[0];
   for(var p:int=1;p<=6;p++) {
    var s:Object=atPlace(p);
    if(s==null) continue;
    var t:String;
    if(s.data!=null && int(s.data.dictId)==TANK) t="t";
    else if(s.data!=null && int(s.data.dictId)==BOOSTER) t="b";
    else if(s.artifact) t="c";
    else if(!s.enabled) t="r";
    else t=s.data!=null && int(s.data.dictId)==MEDKIT?"m":"p";
    if(cm.visible && cm.slot==s) t+="*";
    out.push(t);
   }
   return out.join(" ");
  }
  // Each quick place's key, as drawn in its corner (- none).
  private function keys():String {
   var out:Array=[];
   for(var p:int=1;p<=6;p++) {
    var s:Object=atPlace(p);
    if(s==null) continue;
    var key:String="-";
    for(var i:int=0;i<s.numChildren;i++) {
     var c:Object=s.getChildAt(i);
     if(c is Sprite && c.visible && c.numChildren==1 && c.getChildAt(0) is TextField) key=c.getChildAt(0).text;
    }
    out.push(key);
   }
   return out.join(" ");
  }
  private function expect(want:String,what:String,wantKeys:String):void {
   var got:String=layout(), gotKeys:String=keys();
   trace("QUICK "+what+": "+got+" / keys "+gotKeys);
   check(got==want,what+": "+want+" wanted, "+got+" drawn");
   check(gotKeys==wantKeys,what+": keys "+wantKeys+" wanted, "+gotKeys+" drawn");
   check(relocated.length==0,what+": nothing sent back: "+relocated);
  }
  // The back slot keeps the tank and its icon; no quick place has it.
  private function wornTank(what:String):void {
   check(back().data!=null && int(back().data.itemId)==TANK_ID,what+": the back slot keeps the tank");
   check(back().data!=null && back().contains(back().data.icon),what+": the back slot draws the tank's icon");
   for(var q:int=1;q<=6;q++) check(slot(q).data==null || int(slot(q).data.dictId)!=TANK,what+": no quick place has the tank");
  }
  private function label(b:BitmapData,text:String,x:Number,y:Number):void {
   var t:TextField=new TextField();t.defaultTextFormat=new TextFormat("_sans",14,0xC8D0D6);t.autoSize=TextFieldAutoSize.LEFT;t.text=text;
   b.draw(t,new Matrix(1,0,0,1,x,y));
  }
  private function quickArea():Rectangle {
   var a:Rectangle=DisplayObject(slot(1)).getBounds(doll as DisplayObject);
   for(var q:int=2;q<=6;q++) a=a.union(DisplayObject(slot(q)).getBounds(doll as DisplayObject));
   a.inflate(6,6);
   return a;
  }
  private function cell(n:int):void {
   var a:Rectangle=quickArea(), x:Number=20+n*(a.width+30), y:Number=40;
   if(shot==null) shot=new Bitmap(new BitmapData(W,H,false,0x14181B));
   label(shot.bitmapData,SHOTS[n],x,y-22);
   shot.bitmapData.draw(doll as DisplayObject,new Matrix(1,0,0,1,x-a.x,y-a.y),null,null,new Rectangle(x,y,a.width,a.height),false);
  }
  private function tick(e:Event):void {
   if(++frames<10 || --wait>0) return;
   wait=5;
   try {
    switch(step++) {
     case 0:
      places=[];for(var q:int=1;q<=6;q++) places.push(new Point(slot(q).x,slot(q).y));
      list("K;1:0:0,2:0:0,3:0:0");
      kit(1,3,1);
      break;
     case 1:
      expect("p p p c","no tank","- - - 3");
      cell(0);
      kit(1,3,1,TANK_ID);
      break;
     case 2:
      expect("p p p c","a tank: no place, no key","- - - 3");
      wornTank("a tank");
      cell(1);
      kit(1,4,2,TANK_ID,QUICK_4);
      break;
     case 3:
      expect("p p p m c c","a filled fourth pocket, then both containers","- - - 3 4 5");
      wornTank("a medkit and a tank");
      cell(2);
      // The medkit in the first pocket: its key the first; the empty pockets none.
      kit(1,4,1,TANK_ID,QUICK_1);
      step=40;
      break;
     case 40:
      expect("m p p p c","a medkit in the first pocket, a tank","3 - - - 4");
      kit(1,6,1,TANK_ID);
      step=4;
      break;
     case 4:
      expect("p p p p p c","six empty pockets and a container, a tank","- - - - - 3");
      wornTank("six pockets");
      cell(3);
      // A stored medkit in the sixth pocket keeps its place.
      profile.fillProfileItems({profileId:1,items:[{itemId:TANK_ID,slotId:BACK,condition_or_stack:100},
       {itemId:MEDKIT_ID,slotId:18,condition_or_stack:4}],item_slots:6,artifact_slots:1});
      step=41;
      break;
     case 41:
      expect("p p p p c m","the sixth pocket keeps the medkit and first key","- - - - 4 3");
      occupied(6,0); step=42; break;
     case 42:
      expect("m m m m m m","six occupied pockets","3 4 5 6 7 8");
      wornTank("six held items");
      occupied(5,1); step=43; break;
     case 43:
      expect("m m m m m c","five items and one artifact container","3 4 5 6 7 8");
      wornTank("full with a container");
      occupied(5,0); step=44; break;
     case 44:
      expect("m m m m m p","five items, the sixth pocket empty, a tank","3 4 5 6 7 -");
      check(slot(6).enabled && slot(6).data==null,"the empty sixth pocket is equippable");
      occupied(6,0,true); step=45; break;
     case 45:
      expect("b m m m m m","a passive booster occupies the sixth place without taking a key","- 3 4 5 6 7");
      kit(1,4,2,PACK_ID);
      step=5;
      break;
     case 5:
      expect("p p p p c c","a backpack takes no place","- - - - 3 4");
      kit(1,5,0,TANK_ID);
      break;
     case 6:
      expect("p p p p p","five pockets and a tank, no container","- - - - -");
      kit(1,2,2,TANK_ID);
      break;
     case 7:
      expect("p p c c","Tank Container's and the gear's containers after the pockets","- - 3 4");
      // Artifact Container's container after the pockets.
      kit(2,3,1,TANK_ID);list("K;1:0:0,2:1:0,3:0:0");
      step=9;
      break;
     case 9:
      expect("p p p c*","Artifact Container's container after the pockets","- - - 3");
      // The weapon perk declined: its pocket's red lock before Artifact Container's slot.
      profile.enableSecondWeapon(false);
      kit(2,2,1,TANK_ID);list("K;1:0:0,2:1:2,3:0:0");
      break;
     case 10:
      expect("p p r c*","the weapon perk declined: its red lock before Artifact Container's container","- - - 3");
      // Artifact Container's slot a pocket: the red lock before it.
      kit(2,2,0,TANK_ID);list("K;1:0:0,2:2:2,3:0:0");
      break;
     case 11:
      expect("p r p*","Artifact Container's pocket: the red lock before it","- - -");
      addChild(shot);
      trace("QUICK shot tank");
      wait=300;
      break;
     case 12:
      // Any place on any key (quick-slots.md, "Any place on any key"): the kit's order, srp's Q row.
      removeChild(shot);
      profile.enableSecondWeapon(true);
      kit(1,3,2,TANK_ID,QUICK_1);list("K;1:0:0,2:0:0,3:0:0");
      break;
     case 13:
      expect("m p p c c","the game's own order","3 - - 4 5");
      // the first container (place 1 of the three) onto key 1: the medkit takes its key
      doll.pickQuickKey(1,0);
      check(keys()=="4 - - 3 5","the container onto key 1: 4 - - 3 5 wanted, "+keys()+" drawn");
      // the second container onto key 6, its key left empty
      doll.pickQuickKey(2,5);
      check(keys()=="4 - - 3 8","the container onto key 6: 4 - - 3 8 wanted, "+keys()+" drawn");
      // the medkit onto the first container's key: a swap of a pocket and a container
      doll.pickQuickKey(0,0);
      check(keys()=="3 - - 4 8","the medkit back onto key 1: 3 - - 4 8 wanted, "+keys()+" drawn");
      // a container fewer: the others keep their keys
      kit(1,3,1,TANK_ID,QUICK_1);
      break;
     case 14:
      expect("m p p c","a container fewer: the medkit and the other container keep their keys","3 - - 4");
      // srp's order: the container on key 1 (code 8), the medkit the first free key
      list("K;1:0:0,2:0:0,3:0:0","Q;1:8,2:0,3:0");
      break;
     case 15:
      expect("m p p c","srp's order: the container on key 1","4 - - 3");
      // an order saved when the tank had a key (code 7 on key 1): no place, the game's own order
      list("K;1:0:0,2:0:0,3:0:0","Q;1:7,2:0,3:0");
      step=50;
      break;
     case 50:
      expect("m p p c","the tank's old code: no place","3 - - 4");
      // another kit: its own order (the default)
      kit(2,3,1,TANK_ID,QUICK_1);
      step=16;
      break;
     case 16:
      expect("m p p c","another kit: its own order","3 - - 4");
      inspected=new (C("SrvBasePlayerProfile"))();
      lobby.addChild(inspected);
      inspected.registerInventory(inventory);
      inspected.fillProfileItems({profileId:1,items:[],item_slots:1,artifact_slots:1});
      break;
     case 17:
      var container:Object=inspected.profileItems.getSlotAt(QUICK_1+1);
      check(container.visible && container.artifact,"inspected kit shows its artifact slot");
      check(container.keyBadge==null || !container.keyBadge.visible,"inspected kit shows a local key binding");
      finish(failures.length==0?"pass":"fail: "+failures.join("; "));
      break;
    }
   } catch(err:Error) {finish("fail at step "+(step-1)+": "+err+" "+err.getStackTrace()+"; before it: "+failures.join("; "));}
  }
  private function finish(result:String):void {
   removeEventListener(Event.ENTER_FRAME,tick);
   trace("QUICK RESULT "+result);
  }
 }
}

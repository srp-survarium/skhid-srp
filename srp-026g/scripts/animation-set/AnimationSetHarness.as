package {
 import flash.display.*;
 import flash.events.*;
 import flash.geom.*;
 import flash.net.*;
 import flash.system.*;
 import flash.utils.*;
 // check.sh's harness: the lobby movie's own kit panel and its animation set box, srp's answers fed
 // as the ranking list gives them.
 public class AnimationSetHarness extends Sprite {
  private static const FIRST:int=2097100000;
  private var loader:Loader=new Loader();
  private var domain:ApplicationDomain;
  private var Loc:Object, Box:Object, Click:Class;
  private var profile:Object;
  private var frame:int=0;
  private function get shots():Boolean {return loaderInfo.parameters.shots=="1";}
  public function AnimationSetHarness() {
   stage.align=StageAlign.TOP_LEFT;stage.scaleMode=StageScaleMode.NO_SCALE;
   graphics.beginFill(0x1B201E);graphics.drawRect(0,0,960,720);graphics.endFill();
   loader.contentLoaderInfo.addEventListener(Event.INIT,loaded);
   loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void{e.preventDefault();});
   loader.load(new URLRequest("lobby_menu.swf"),new LoaderContext(false,new ApplicationDomain()));
  }
  private function require(ok:Boolean,why:String):void {if(!ok)throw new Error(why);}
  private function texts(language:String):Object {var t:Object={};for(var k:String in HarnessText.DATA[language])t[k]=HarnessText.DATA[language][k];for(k in HarnessText.STOCK[language])t[k]=HarnessText.STOCK[language][k];return t;}
  private function box():Object {return profile.getChildByName("animationSet");}
  private function said(row:String):void {require(Box.take([{place:FIRST,nickname:row,rating:0,change:0}]),"srp's row taken: "+row);}
  private function click(tick:Boolean):void {var b:Object=box();b.selected=tick;b.dispatchEvent(new Click(Click.CLICK));}
  // In the room right of the boots, in their row, not past the gloves' column.
  private function inRoom(what:String):void {
   var doll:Object=profile.profileItems,at:Rectangle=(box() as DisplayObject).getBounds(profile as DisplayObject);
   var foot:Rectangle=doll.slotFoot.getBounds(profile),arms:Rectangle=doll.slotArms.getBounds(profile);
   require(at.left>foot.right && at.top>=foot.top-1 && at.bottom<=foot.bottom+1 && at.right<=arms.right,what+": the box right of the boots in their row, inside the gloves' column: "+at+" boots "+foot+" gloves "+arms);
  }
  private function loaded(e:Event):void {
   try {
    domain=loader.contentLoaderInfo.applicationDomain;var Scene:Object=domain.getDefinition("MainScene");Scene.stage=this;Scene.scaleFactor=1;
    Loc=domain.getDefinition("survarium.data.LocalizationData");Loc.setData(texts("english"));
    Box=domain.getDefinition("survarium.animations.AnimationSetBox");
    Click=domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
    var Profile:Class=domain.getDefinition("SrvLocalPlayerProfile") as Class;
    profile=new Profile();profile.x=360;profile.y=-280;
    profile.setAmmoShare(domain.getDefinition("survarium.ammo.AmmoShareLite").getInstance());
    addChild(profile as DisplayObject);stage.invalidate();
    var overlay:Sprite=new Sprite();domain.getDefinition("scaleform.clik.controls.ToolTip").tipContainer=overlay;addChild(overlay);
    addEventListener(Event.ENTER_FRAME,tick);
   } catch(err:Error){finish("setup: "+err+" "+err.getStackTrace());}
  }
  private function tick(e:Event):void {
   frame++;
   try {
    if(frame==20) {
     profile.paperDoll.ammoControl=new (domain.getDefinition("survarium.ammo.AmmoShareControll") as Class)();
     profile.updateWeight(25,30,null);
    }
    if(frame==30) {
     require(box()!=null && box().label==HarnessText.DATA.english.st_srp_animations_021,"the box, its label");
     require(box().tipData.name==HarnessText.DATA.english.st_srp_animations_021_hint,"its hint");
     inRoom("English");
     // A sign-in: unticked until srp's word; srp's 0.21 ticks it.
     Box.shared().signedIn();
     require(!box().selected,"unticked at a sign-in");
     require(!Box.take([{place:FIRST+1,nickname:"A1;0;1"}]) && !Box.take([{place:2097000000,nickname:"F1;0;1;3"}]),"rows of another start pass by");
     said("A1;0;1");
     require(box().selected,"srp's 0.21 ticks it");
     // A click shows at once; refused (in a match): srp's set again.
     click(false);
     require(!box().selected,"a click shown at once");
     said("A1;2;1");
     require(box().selected,"a refusal brings srp's set back");
     // Chosen: kept.
     click(false);
     said("A1;1;0");
     require(!box().selected,"chosen 0.26");
     // Two clicks before the answer to the first: the last kept.
     click(true);click(false);click(true);
     said("A1;1;1");
     require(box().selected,"the last click");
     for each(var language:String in HarnessText.LANGUAGES) {
      Loc.setData(texts(language));
      box().fitLabel();box().validateNow();
      require(box().label==HarnessText.DATA[language].st_srp_animations_021 && box().label.length>0,language+": "+box().label);
      inRoom(language);
     }
     Loc.setData(texts("english"));box().fitLabel();
     if(!shots){finish(null);return;}
     box().dispatchEvent(new MouseEvent(MouseEvent.MOUSE_OVER));
    }
    if(frame==120)trace("ANIMSET shot panel");
    if(frame==280)finish(null);
   } catch(err:Error){finish("frame "+frame+": "+err+" "+err.getStackTrace());}
  }
  private function finish(error:String):void {
   removeEventListener(Event.ENTER_FRAME,tick);
   trace("ANIMSET RESULT "+(error?"fail: "+error:"pass"));
   if(loaderInfo.parameters.hold!="1")fscommand("quit");
  }
 }
}

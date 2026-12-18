package {
 import flash.display.*;
 import flash.events.*;
 import flash.net.*;
 import flash.system.*;
 public class DistanceDetailHarness extends Sprite {
  private var loader:Loader = new Loader();
  private var fixtureLoader:URLLoader = new URLLoader();
  private var nativeMenu:Object;
  private var settings:Object;
  private var failures:Array = [];
  private var frame:int = 0;
  private var pendingPreset:int = 1;
  private var pendingDetail:int = 0;
  private var detailCalls:int = 0;
  private var savedOcclusion:String = "1";
  private var occlusionWrites:Array = [];
  private var labels:Array;
  public function DistanceDetailHarness() {
   fixtureLoader.addEventListener(Event.COMPLETE,fixtureLoaded);
   fixtureLoader.addEventListener(IOErrorEvent.IO_ERROR,function(e:Event):void { finish("native fixture missing"); });
   fixtureLoader.load(new URLRequest("native-check.json"));
  }
  private function fixtureLoaded(e:Event):void {
   var fixture:Object=JSON.parse(String(fixtureLoader.data));
   nativeMenu=fixture.native_menu;
   labels=fixture.distance_detail_labels;
   loader.contentLoaderInfo.addEventListener(Event.INIT,loaded);
   loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void { e.preventDefault(); });
   loader.load(new URLRequest("main_menu.swf"),new LoaderContext(false,new ApplicationDomain()));
  }
  private function loaded(e:Event):void {
   try {
    var Window:Class=loader.contentLoaderInfo.applicationDomain.getDefinition("SrvSettingsWndow") as Class;
    settings=new Window(); addChild(DisplayObject(settings));
    addEventListener(Event.ENTER_FRAME,tick);
   } catch(err:Error) { finish("setup "+err); }
  }
  private function updates(rows:Array):void {
   for each(var row:Array in rows) settings.setValue(row[0],row[1],row[2],Boolean(row[3]));
  }
  private function setter(id:int):Function {
   return function(value:*):uint {
    var index:uint=uint(value);
    if(id==8) {
     pendingPreset=index;
     if(index<5) updates(nativeMenu.presets[index]);
    } else if(id==19) {
     pendingDetail=index; detailCalls++;
     for each(var trace:Object in nativeMenu.manual) {
      if(trace.preset==pendingPreset && trace.choice==index) { updates(trace.updates); break; }
     }
    }
    return index;
   };
  }
  private function setup():void {
   // Like patch 83, answer queries and saves synchronously. An old Low
   // profile has Fast, and opening Graphics must leave it untouched.
   var api:Object=loader.contentLoaderInfo.applicationDomain.getDefinition("SrpExe");
   api.standIn=function(name:String,value:String):void {
    if(name=="srp_occlusion") {
     if(value!=null) { savedOcclusion=value; occlusionWrites.push(value); }
     settings.setCheckOption([name,"Occlusion culling",savedOcclusion,savedOcclusion,"Accurate","Fast"]);
    } else if(name=="srp_dxvk") settings.setCheckOption([name,"Renderer","0","0"]);
    else if(name=="srp_hud_texts") settings.setHudTexts(["HUD","","","","","","DirectX","Vulkan","","","","","","",""]);
   };
   settings.setLabels([{name:"gameplay_options_type",label:"Game"},{name:"controllers_options_type",label:"Controls"},{name:"video_options_type",label:"Graphics"},{name:"sound_options_type",label:"Sound"}]);
   var options:Array=[];
   for(var i:int=0;i<20;i++) {
    var option:Object={label:i==19?"Distance detail":"Option "+i,setter:setter(i)};
    if(i==8) option.dataProvider=["Minimum","Low","Medium","High","Ultra","Custom"];
    if(i>=9 && i<=18) option.dataProvider=["Minimum","Low","Medium","High","Ultra"];
    if(i==19) option.dataProvider=["Normal","High","Maximum"];
    options.push(option);
   }
   settings.setSettings(2,options); settings.setSettings(0,[]); settings.selectIndex(2);
   // An older profile saved Low with Normal. Keep it until a preset is picked.
   var saved:Array=[];
   for(i=0;i<20;i++) saved.push({id:i,value:i>=8 && i<=18 ? 1 : 0});
   settings.setValues(2,saved);
  }
  private function get detail():Object { return settings.settings_content["_distance_detail"]; }
  private function get occlusion():Object { return settings.settings_content.getChildByName("_srp_occlusion"); }
  private function get preset():Object { return settings.settings_content["_overall_graphics"]; }
  private function click(button:Object):void {
   if(!button.enabled) { failures.push("clicked arrow/button disabled"); return; }
   var ButtonEvent:Class=loader.contentLoaderInfo.applicationDomain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
   button.dispatchEvent(new ButtonEvent("buttonClick"));
  }
  private function check(expectedPreset:int,expectedDetail:int,pending:Boolean=true):void {
   if(preset.selectedIndex!=expectedPreset || pendingPreset!=expectedPreset) failures.push("preset "+preset.selectedIndex+" native "+pendingPreset+" expected "+expectedPreset);
   if(detail.selectedIndex!=expectedDetail || pendingDetail!=expectedDetail) failures.push("detail "+detail.selectedIndex+" native "+pendingDetail+" expected "+expectedDetail);
   if(detail.textField2.text!=detail.dataProvider[expectedDetail]) failures.push("stale detail label "+detail.textField2.text);
   if(pending && !settings.btn_accept.enabled) failures.push("Apply did not enable");
   if(detail.prevBtn.enabled!=(expectedDetail>0) || detail.nextBtn.enabled!=(expectedDetail<2)) failures.push("arrow enable states wrong");
   trace("DETAIL state preset="+preset.selectedIndex+" detail="+detail.selectedIndex+" apply="+settings.btn_accept.enabled+" left="+detail.prevBtn.enabled+" right="+detail.nextBtn.enabled);
  }
  private function checkOcclusion(label:String,writes:String):void {
   // Quality increases to the right. The exe still saves Accurate as "0" and Fast as "1".
   var index:int=label=="Fast"?0:1;
   if(!occlusion.visible || occlusion.selectedIndex!=index || occlusion.textField2.text!=label)
    failures.push("occlusion at frame "+frame+" (expected "+index+" "+label+", got "+occlusion.selectedIndex+" "+occlusion.textField2.text+")");
   if(occlusion.prevBtn.enabled!=(index>0) || occlusion.nextBtn.enabled!=(index<1)) failures.push("occlusion arrows at "+frame);
   if(occlusionWrites.join()!=writes) failures.push("occlusion saves at "+frame+": "+occlusionWrites+" expected "+writes);
  }
  private function tick(e:Event):void {
   frame++;
   try {
    if(frame==10) setup();
    // Real arrow ButtonEvents, not assignments to selectedIndex.
    if(frame==15) {
     check(1,0,false);
     checkOcclusion("Fast","");
     if(settings.btn_accept.enabled) failures.push("opening Graphics changed saved settings");
     click(preset.nextBtn);
     preset.validateNow();
     check(2,2);
    }
    if(frame==18) { check(2,2); checkOcclusion("Fast",""); click(preset.nextBtn); }
    if(frame==21) { check(3,2); checkOcclusion("Accurate",""); click(preset.nextBtn); }
    if(frame==25) { check(4,2); checkOcclusion("Accurate",""); click(preset.prevBtn); }
    if(frame==30) { check(3,2,false); click(detail.prevBtn); }
    if(frame==33) { check(5,1); click(detail.prevBtn); }
    if(frame==35) { check(5,0); click(detail.nextBtn); }
    if(frame==40) { check(5,1); click(detail.nextBtn); }
    if(frame==45) { check(5,2); click(detail.prevBtn); }
    if(frame==50) { check(5,1); click(detail.prevBtn); }
    if(frame==52) { check(5,0); click(detail.nextBtn); }
    if(frame==55) {
     check(5,1); click(settings.btn_accept);
     // Native Apply/reinitialize is covered in the fixture producer; replay
     // the saved pair as the player returns it to the menu.
     settings.setValues(2,[{id:8,value:5},{id:19,value:1}]);
    }
    if(frame==60) {
     check(5,1,false); checkOcclusion("Accurate","0");
     if(settings.btn_accept.enabled) failures.push("Apply remained enabled after save");
     click(occlusion.prevBtn);
     click(detail.prevBtn);
    }
    if(frame==65) { check(5,0); checkOcclusion("Fast","0"); click(settings.btn_cancel); settings.setValue(2,19,1,true); }
    if(frame==70) {
     pendingDetail=1; check(5,1,false); checkOcclusion("Accurate","0");
     if(settings.btn_accept.enabled) failures.push("Cancel left pending changes");
     settings.selectIndex(0);
    }
    if(frame==75) { if(detail.visible || occlusion.visible) failures.push("quality picker visible outside Graphics"); settings.selectIndex(2); }
    if(frame==80) { check(5,1,false); checkOcclusion("Accurate","0"); preset.selectedIndex=0; }
    if(frame>=85 && frame<=125 && frame%10==5) {
     var expected:int=(frame-85)/10;
     check(expected,expected==0 ? 0 : 2);
     if(expected<4) click(preset.nextBtn);
    }
    // Override Ultra, save Fast alone, then return from Custom to Ultra.
    if(frame==126) click(occlusion.prevBtn);
    if(frame==130) { check(5,2); checkOcclusion("Fast","0"); click(settings.btn_accept); }
    if(frame==133) {
     checkOcclusion("Fast","0,1");
     if(settings.btn_accept.enabled) failures.push("saving Fast left changes");
     click(preset.prevBtn);
    }
    if(frame==138) { check(4,2); checkOcclusion("Accurate","0,1"); click(occlusion.prevBtn); }
    if(frame==141) { check(5,2,false); checkOcclusion("Fast","0,1"); preset.selectedIndex=3; }
    if(frame==145) { check(3,2); checkOcclusion("Accurate","0,1"); click(occlusion.prevBtn); }
    if(frame==149) { check(5,2,false); checkOcclusion("Fast","0,1"); click(occlusion.nextBtn); }
    if(frame==154) { check(5,2); checkOcclusion("Accurate","0,1"); click(settings.btn_cancel); }
    if(frame==158) { checkOcclusion("Fast","0,1"); click(occlusion.nextBtn); }
    if(frame==162) { checkOcclusion("Accurate","0,1"); click(settings.btn_accept); }
    if(frame==166) {
     checkOcclusion("Accurate","0,1,0");
     if(settings.btn_accept.enabled) failures.push("saving Accurate left changes");
    }
    if(frame>=130 && frame<130+labels.length*10 && frame%10==0) {
     var texts:Array=labels[(frame-130)/10];
     var DP:Class=loader.contentLoaderInfo.applicationDomain.getDefinition("scaleform.clik.data.DataProvider") as Class;
     detail.label=texts[0]; detail.dataProvider=new DP([texts[1],texts[2],texts[3]]);
    }
    if(frame>=135 && frame<135+labels.length*10 && frame%10==5) {
     if(detail.textField.textWidth>detail.textField.width-3 || detail.textField2.textWidth>detail.textField2.width-3) failures.push("translation clipped");
     if(detail.getBounds(DisplayObject(settings)).bottom>settings.btn_accept.y) failures.push("overlaps buttons");
    }
    if(frame==135+labels.length*10) {
     if(detailCalls<8) failures.push("arrows did not reach native setters");
     finish(null);
    }
   } catch(err:Error) { finish("frame "+frame+": "+err+" "+err.getStackTrace()); }
  }
  private function finish(error:String):void {
   removeEventListener(Event.ENTER_FRAME,tick); if(error) failures.push(error);
   trace("DETAIL RESULT "+(failures.length?"fail: "+failures.join("; "):"pass"));
   if(loaderInfo.parameters.hold!="1") fscommand("quit");
  }
 }
}

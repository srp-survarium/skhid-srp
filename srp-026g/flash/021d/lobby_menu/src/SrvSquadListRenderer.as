package
{
   import adobe.utils.*;
   import flash.accessibility.*;
   import flash.desktop.*;
   import flash.display.*;
   import flash.errors.*;
   import flash.events.*;
   import flash.external.*;
   import flash.filters.*;
   import flash.geom.*;
   import flash.globalization.*;
   import flash.media.*;
   import flash.net.*;
   import flash.net.drm.*;
   import flash.printing.*;
   import flash.profiler.*;
   import flash.sampler.*;
   import flash.sensors.*;
   import flash.system.*;
   import flash.text.*;
   import flash.text.engine.*;
   import flash.text.ime.*;
   import flash.ui.*;
   import flash.utils.*;
   import flash.xml.*;
   import survarium.friends.SquadListRender;
   
   public dynamic class SrvSquadListRenderer extends SquadListRender
   {
      
      public var __setPropDict:Dictionary = new Dictionary(true);
      
      public var __lastFrameProp:int = -1;
      
      public function SrvSquadListRenderer()
      {
         super();
         addFrameScript(0,this.frame1,9,this.frame10,19,this.frame20,29,this.frame30,39,this.frame40,40,this.frame41,49,this.frame50,59,this.frame60,69,this.frame70,79,this.frame80,80,this.frame81,89,this.frame90,99,this.frame100,109,this.frame110,119,this.frame120);
         addEventListener(Event.FRAME_CONSTRUCTED,this.__setProp_handler,false,0,true);
      }
      
      internal function __setProp_tipArea_SrvSquadListRenderer_(param1:int) : *
      {
         if(tipArea != null && param1 >= 1 && param1 <= 80 && (this.__setPropDict[tipArea] == undefined || !(int(this.__setPropDict[tipArea]) >= 1 && int(this.__setPropDict[tipArea]) <= 80)))
         {
            this.__setPropDict[tipArea] = param1;
            try
            {
               tipArea["componentInspectorSetting"] = true;
            }
            catch(e:Error)
            {
            }
            tipArea.enabled = true;
            tipArea.enableInitCallback = false;
            tipArea.tooltipRendererName = "SrvProfileTipRenderer";
            tipArea.visible = true;
            try
            {
               tipArea["componentInspectorSetting"] = false;
            }
            catch(e:Error)
            {
            }
         }
      }
      
      internal function __setProp_handler(param1:Object) : *
      {
         var _loc2_:int = currentFrame;
         if(this.__lastFrameProp == _loc2_)
         {
            return;
         }
         this.__lastFrameProp = _loc2_;
         this.__setProp_tipArea_SrvSquadListRenderer_(_loc2_);
      }
      
      internal function frame1() : *
      {
         preventAutosizing = true;
      }
      
      internal function frame10() : *
      {
         stop();
      }
      
      internal function frame20() : *
      {
         stop();
      }
      
      internal function frame30() : *
      {
         stop();
      }
      
      internal function frame40() : *
      {
         stop();
      }
      
      internal function frame41() : *
      {
      }
      
      internal function frame50() : *
      {
         stop();
      }
      
      internal function frame60() : *
      {
         stop();
      }
      
      internal function frame70() : *
      {
         stop();
      }
      
      internal function frame80() : *
      {
         stop();
      }
      
      internal function frame81() : *
      {
         preventAutosizing = true;
      }
      
      internal function frame90() : *
      {
         stop();
      }
      
      internal function frame100() : *
      {
         stop();
      }
      
      internal function frame110() : *
      {
         stop();
      }
      
      internal function frame120() : *
      {
         stop();
      }
   }
}


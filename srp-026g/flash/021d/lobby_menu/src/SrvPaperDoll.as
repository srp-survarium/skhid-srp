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
   import survarium.paperdoll.PaperDoll;
   
   public dynamic class SrvPaperDoll extends PaperDoll
   {
      
      public var bitmaps:*;
      
      public function SrvPaperDoll()
      {
         super();
         addFrameScript(0,this.frame1);
         this.__setProp_hintButton_PaperDoll_paperdoll_0();
      }
      
      internal function __setProp_hintButton_PaperDoll_paperdoll_0() : *
      {
         try
         {
            hintButton["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         hintButton.autoRepeat = false;
         hintButton.autoSize = "none";
         hintButton.data = "";
         hintButton.enabled = true;
         hintButton.enableInitCallback = false;
         hintButton.focusable = true;
         hintButton.label = "";
         hintButton.selected = false;
         hintButton.toggle = false;
         hintButton.visible = false;
         try
         {
            hintButton["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function frame1() : *
      {
         stop();
      }
   }
}


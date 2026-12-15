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
   import survarium.controls.TaskRenderer;
   
   public dynamic class SrvTaskRendererShort extends TaskRenderer
   {
      
      public function SrvTaskRendererShort()
      {
         super();
         this.__setProp_btnHint_SrvTaskRendererShort_();
      }
      
      internal function __setProp_btnHint_SrvTaskRendererShort_() : *
      {
         try
         {
            btnHint["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btnHint.autoRepeat = false;
         btnHint.autoSize = "none";
         btnHint.data = "";
         btnHint.enabled = true;
         btnHint.enableInitCallback = false;
         btnHint.focusable = true;
         btnHint.label = "";
         btnHint.selected = false;
         btnHint.tooltipRendererName = "SrvProfileTipRenderer";
         btnHint.toggle = false;
         btnHint.visible = true;
         try
         {
            btnHint["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


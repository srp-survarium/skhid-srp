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
   import survarium.char.CharacteristicsRenderer;
   
   public dynamic class CharPropRenderer extends CharacteristicsRenderer
   {
      
      public function CharPropRenderer()
      {
         super();
         this.__setProp_indicator_CharPropRenderer_();
      }
      
      internal function __setProp_indicator_CharPropRenderer_() : *
      {
         try
         {
            indicator["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         indicator.enabled = true;
         indicator.enableInitCallback = false;
         indicator.maximum = 2000;
         indicator.minimum = -1000;
         indicator.value = 0;
         indicator.visible = true;
         try
         {
            indicator["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


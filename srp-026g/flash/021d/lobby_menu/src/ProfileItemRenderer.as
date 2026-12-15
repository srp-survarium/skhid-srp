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
   import survarium.controls.ProfileItemRenderer;
   
   public dynamic class ProfileItemRenderer extends survarium.controls.ProfileItemRenderer
   {
      
      public function ProfileItemRenderer()
      {
         super();
         addFrameScript(9,this.frame10,19,this.frame20,29,this.frame30,39,this.frame40,49,this.frame50,59,this.frame60,69,this.frame70,79,this.frame80);
         this.__setProp_progress_indicator_ProfileItemRenderer_();
         this.__setProp_textFieldName_ProfileItemRenderer_();
      }
      
      internal function __setProp_progress_indicator_ProfileItemRenderer_() : *
      {
         try
         {
            progress_indicator["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         progress_indicator.enabled = false;
         progress_indicator.enableInitCallback = false;
         progress_indicator.maximum = 100;
         progress_indicator.minimum = 0;
         progress_indicator.value = 0;
         progress_indicator.visible = false;
         try
         {
            progress_indicator["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_textFieldName_ProfileItemRenderer_() : *
      {
         try
         {
            textFieldName["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         textFieldName.text = "";
         try
         {
            textFieldName["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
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
   }
}


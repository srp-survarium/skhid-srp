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
   import survarium.char.EnterName;
   
   public dynamic class SrvEnterName extends EnterName
   {
      
      public function SrvEnterName()
      {
         super();
         this.__setProp_btn_set_SrvEnterName_Layer1_0();
         this.__setProp_btn_cancel_SrvEnterName_Layer1_0();
      }
      
      internal function __setProp_btn_set_SrvEnterName_Layer1_0() : *
      {
         try
         {
            btn_set["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_set.autoRepeat = false;
         btn_set.autoSize = "none";
         btn_set.data = "";
         btn_set.enabled = true;
         btn_set.enableInitCallback = false;
         btn_set.focusable = true;
         btn_set.label = "OK";
         btn_set.selected = false;
         btn_set.toggle = false;
         btn_set.visible = true;
         try
         {
            btn_set["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_cancel_SrvEnterName_Layer1_0() : *
      {
         try
         {
            btn_cancel["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_cancel.autoRepeat = false;
         btn_cancel.autoSize = "none";
         btn_cancel.data = "";
         btn_cancel.enabled = true;
         btn_cancel.enableInitCallback = false;
         btn_cancel.focusable = true;
         btn_cancel.label = "Отмена";
         btn_cancel.selected = false;
         btn_cancel.toggle = false;
         btn_cancel.visible = true;
         try
         {
            btn_cancel["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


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
   import survarium.menu.Settings;
   
   public dynamic class SrvSettingsWndow extends Settings
   {
      
      public function SrvSettingsWndow()
      {
         super();
         this.__setProp_tabs_SrvSettingsWndow_Layer2_0();
         this.__setProp_btn_cancel_SrvSettingsWndow_Layer2_0();
         this.__setProp_btn_accept_SrvSettingsWndow_Layer2_0();
      }
      
      internal function __setProp_tabs_SrvSettingsWndow_Layer2_0() : *
      {
         try
         {
            tabs["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         tabs.autoSize = "none";
         tabs.buttonWidth = 120;
         tabs.direction = "horizontal";
         tabs.enabled = true;
         tabs.enableInitCallback = false;
         tabs.focusable = true;
         tabs.itemRendererName = "InventoryTabButton";
         tabs.spacing = -22;
         tabs.visible = true;
         try
         {
            tabs["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_cancel_SrvSettingsWndow_Layer2_0() : *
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
      
      internal function __setProp_btn_accept_SrvSettingsWndow_Layer2_0() : *
      {
         try
         {
            btn_accept["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_accept.autoRepeat = false;
         btn_accept.autoSize = "none";
         btn_accept.data = "";
         btn_accept.enabled = true;
         btn_accept.enableInitCallback = false;
         btn_accept.focusable = true;
         btn_accept.label = "Применить";
         btn_accept.selected = false;
         btn_accept.toggle = false;
         btn_accept.visible = true;
         try
         {
            btn_accept["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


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
   import survarium.controls.PlayerProfile;
   
   public dynamic class SrvPlayerProfile extends PlayerProfile
   {
      
      public function SrvPlayerProfile()
      {
         super();
         this.__setProp_btn_fix_SrvPlayerProfile_Layer2_0();
         this.__setProp_checkbox_autorepair_SrvPlayerProfile_Layer1_0();
         this.__setProp_checkbox_autobuy_SrvPlayerProfile_Layer1_0();
         this.__setProp_weight_indicator_SrvPlayerProfile_Layer1_0();
         this.__setProp_speed_indicator_SrvPlayerProfile_Layer1_0();
         this.__setProp_isolation_indicator_SrvPlayerProfile_Layer1_0();
         this.__setProp_armor_indicator_SrvPlayerProfile_Layer1_0();
         this.__setProp_btn_show_ammo_SrvPlayerProfile_Layer1_0();
      }
      
      internal function __setProp_btn_fix_SrvPlayerProfile_Layer2_0() : *
      {
         try
         {
            btn_fix["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_fix.autoRepeat = false;
         btn_fix.autoSize = "none";
         btn_fix.data = "";
         btn_fix.enabled = true;
         btn_fix.enableInitCallback = false;
         btn_fix.focusable = true;
         btn_fix.label = "Починить";
         btn_fix.selected = false;
         btn_fix.toggle = false;
         btn_fix.visible = false;
         try
         {
            btn_fix["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_checkbox_autorepair_SrvPlayerProfile_Layer1_0() : *
      {
         try
         {
            checkbox_autorepair["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         checkbox_autorepair.autoSize = "none";
         checkbox_autorepair.data = "";
         checkbox_autorepair.enabled = false;
         checkbox_autorepair.enableInitCallback = false;
         checkbox_autorepair.focusable = true;
         checkbox_autorepair.label = "Авто-починка после боя";
         checkbox_autorepair.selected = false;
         checkbox_autorepair.visible = true;
         try
         {
            checkbox_autorepair["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_checkbox_autobuy_SrvPlayerProfile_Layer1_0() : *
      {
         try
         {
            checkbox_autobuy["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         checkbox_autobuy.autoSize = "right";
         checkbox_autobuy.data = "";
         checkbox_autobuy.enabled = true;
         checkbox_autobuy.enableInitCallback = false;
         checkbox_autobuy.focusable = true;
         checkbox_autobuy.label = "";
         checkbox_autobuy.selected = false;
         checkbox_autobuy.visible = true;
         try
         {
            checkbox_autobuy["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_weight_indicator_SrvPlayerProfile_Layer1_0() : *
      {
         try
         {
            weight_indicator["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         weight_indicator.enabled = true;
         weight_indicator.enableInitCallback = false;
         weight_indicator.maximum = 100;
         weight_indicator.minimum = 0;
         weight_indicator.value = 0;
         weight_indicator.visible = true;
         try
         {
            weight_indicator["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_speed_indicator_SrvPlayerProfile_Layer1_0() : *
      {
         try
         {
            speed_indicator["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         speed_indicator.enabled = true;
         speed_indicator.enableInitCallback = false;
         speed_indicator.maximum = 100;
         speed_indicator.minimum = 0;
         speed_indicator.value = 0;
         speed_indicator.visible = true;
         try
         {
            speed_indicator["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_isolation_indicator_SrvPlayerProfile_Layer1_0() : *
      {
         try
         {
            isolation_indicator["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         isolation_indicator.enabled = true;
         isolation_indicator.enableInitCallback = false;
         isolation_indicator.maximum = 100;
         isolation_indicator.minimum = 0;
         isolation_indicator.value = 0;
         isolation_indicator.visible = true;
         try
         {
            isolation_indicator["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_armor_indicator_SrvPlayerProfile_Layer1_0() : *
      {
         try
         {
            armor_indicator["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         armor_indicator.enabled = true;
         armor_indicator.enableInitCallback = false;
         armor_indicator.maximum = 100;
         armor_indicator.minimum = 0;
         armor_indicator.value = 0;
         armor_indicator.visible = true;
         try
         {
            armor_indicator["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_show_ammo_SrvPlayerProfile_Layer1_0() : *
      {
         try
         {
            btn_show_ammo["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_show_ammo.autoRepeat = false;
         btn_show_ammo.autoSize = "none";
         btn_show_ammo.data = "";
         btn_show_ammo.enabled = true;
         btn_show_ammo.enableInitCallback = false;
         btn_show_ammo.focusable = true;
         btn_show_ammo.label = "";
         btn_show_ammo.selected = false;
         btn_show_ammo.toggle = true;
         btn_show_ammo.visible = true;
         try
         {
            btn_show_ammo["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


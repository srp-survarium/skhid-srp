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
   import survarium.controls.VictoryScreen;
   
   public dynamic class SrvVictoryScreen extends VictoryScreen
   {
      
      public function SrvVictoryScreen()
      {
         super();
         this.__setProp_premium_button_SrvVictoryScreen_();
         this.__setProp_found_items_list_SrvVictoryScreen_found_0();
      }
      
      internal function __setProp_premium_button_SrvVictoryScreen_() : *
      {
         try
         {
            premium_button["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         premium_button.autoRepeat = false;
         premium_button.autoSize = "none";
         premium_button.data = "";
         premium_button.enabled = true;
         premium_button.enableInitCallback = false;
         premium_button.focusable = true;
         premium_button.label = "";
         premium_button.selected = false;
         premium_button.tooltipRendererName = "";
         premium_button.toggle = false;
         premium_button.visible = true;
         try
         {
            premium_button["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_found_items_list_SrvVictoryScreen_found_0() : *
      {
         try
         {
            found_items_list["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         found_items_list.autoSize = "none";
         found_items_list.buttonWidth = 100;
         found_items_list.direction = "horizontal";
         found_items_list.enabled = true;
         found_items_list.enableInitCallback = false;
         found_items_list.focusable = true;
         found_items_list.itemRendererName = "VSRewardButton";
         found_items_list.spacing = 5;
         found_items_list.visible = true;
         try
         {
            found_items_list["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


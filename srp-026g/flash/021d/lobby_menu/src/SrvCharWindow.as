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
   import survarium.char.CharWindow;
   
   public dynamic class SrvCharWindow extends CharWindow
   {
      
      public function SrvCharWindow()
      {
         super();
         addFrameScript(0,this.frame1);
         this.__setProp_profile_name_SrvCharWindow_Layer1_0();
         this.__setProp_achievementsList_SrvCharWindow_Layer5_0();
         this.__setProp_characteristicsList_SrvCharWindow_Layer5_0();
         this.__setProp_btn_reroll_SrvCharWindow_Layer2_0();
         this.__setProp_btn_cancel_SrvCharWindow_Layer2_0();
         this.__setProp_btn_set_SrvCharWindow_Layer2_0();
      }
      
      internal function __setProp_profile_name_SrvCharWindow_Layer1_0() : *
      {
         try
         {
            profile_name["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         profile_name.text = "";
         try
         {
            profile_name["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_achievementsList_SrvCharWindow_Layer5_0() : *
      {
         try
         {
            achievementsList["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         achievementsList.columnWidth = 155;
         achievementsList.direction = "vertical";
         achievementsList.draggable = false;
         achievementsList.enabled = false;
         achievementsList.enableInitCallback = false;
         achievementsList.externalColumnCount = 0;
         achievementsList.focusable = true;
         achievementsList.itemRendererName = "AchiLabel";
         achievementsList.itemRendererInstanceName = "";
         achievementsList.margin = 0;
         achievementsList.inspectablePadding = {
            "top":0,
            "right":0,
            "bottom":0,
            "left":0
         };
         achievementsList.rowHeight = 130;
         achievementsList.scrollBar = "SrvScrollBar";
         achievementsList.visible = false;
         achievementsList.wrapping = "normal";
         try
         {
            achievementsList["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_characteristicsList_SrvCharWindow_Layer5_0() : *
      {
         try
         {
            characteristicsList["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         characteristicsList.columnWidth = 480;
         characteristicsList.direction = "vertical";
         characteristicsList.enabled = true;
         characteristicsList.enableInitCallback = false;
         characteristicsList.externalColumnCount = 0;
         characteristicsList.focusable = true;
         characteristicsList.itemRendererName = "CharPropRenderer";
         characteristicsList.itemRendererInstanceName = "";
         characteristicsList.margin = 0;
         characteristicsList.noIndexOnLostFocus = false;
         characteristicsList.inspectablePadding = {
            "top":0,
            "right":0,
            "bottom":0,
            "left":0
         };
         characteristicsList.rowHeight = 31;
         characteristicsList.scrollBar = "";
         characteristicsList.visible = true;
         characteristicsList.wrapping = "normal";
         try
         {
            characteristicsList["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_reroll_SrvCharWindow_Layer2_0() : *
      {
         try
         {
            btn_reroll["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_reroll.autoRepeat = false;
         btn_reroll.autoSize = "none";
         btn_reroll.data = "";
         btn_reroll.enabled = true;
         btn_reroll.enableInitCallback = false;
         btn_reroll.focusable = true;
         btn_reroll.label = "Отменить";
         btn_reroll.selected = false;
         btn_reroll.toggle = false;
         btn_reroll.visible = true;
         try
         {
            btn_reroll["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_cancel_SrvCharWindow_Layer2_0() : *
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
         btn_cancel.label = "Отменить";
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
      
      internal function __setProp_btn_set_SrvCharWindow_Layer2_0() : *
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
         btn_set.label = "Отменить";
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
      
      internal function frame1() : *
      {
      }
   }
}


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
   import survarium.controls.QuestWindow;
   
   public dynamic class SrvQuestWindow extends QuestWindow
   {
      
      public function SrvQuestWindow()
      {
         super();
         this.__setProp_tabBar_Quest_();
         this.__setProp_all_factions_Quest_();
         this.__setProp_btn_close2_Quest_();
      }
      
      internal function __setProp_tabBar_Quest_() : *
      {
         try
         {
            tabBar["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         tabBar.autoSize = "none";
         tabBar.buttonWidth = 120;
         tabBar.direction = "horizontal";
         tabBar.enabled = false;
         tabBar.enableInitCallback = false;
         tabBar.focusable = true;
         tabBar.itemRendererName = "SrvInventoryTabButton";
         tabBar.spacing = 0;
         tabBar.visible = true;
         try
         {
            tabBar["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_all_factions_Quest_() : *
      {
         try
         {
            all_factions["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         all_factions.autoSize = "none";
         all_factions.data = "";
         all_factions.enabled = true;
         all_factions.enableInitCallback = false;
         all_factions.focusable = true;
         all_factions.label = "Все группировки";
         all_factions.selected = false;
         all_factions.visible = true;
         try
         {
            all_factions["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_close2_Quest_() : *
      {
         try
         {
            btn_close2["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_close2.autoRepeat = false;
         btn_close2.autoSize = "none";
         btn_close2.data = "";
         btn_close2.enabled = false;
         btn_close2.enableInitCallback = false;
         btn_close2.focusable = true;
         btn_close2.label = "Закрыть";
         btn_close2.selected = false;
         btn_close2.toggle = false;
         btn_close2.visible = false;
         try
         {
            btn_close2["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


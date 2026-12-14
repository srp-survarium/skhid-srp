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
   import survarium.quest.QuestTipRenderer;
   
   public dynamic class SrvQuestTipRenderer extends QuestTipRenderer
   {
      
      public function SrvQuestTipRenderer()
      {
         super();
         this.__setProp_taskList_SrvQuestTipRenderer_Layer1_0();
      }
      
      internal function __setProp_taskList_SrvQuestTipRenderer_Layer1_0() : *
      {
         try
         {
            taskList["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         taskList.autoSize = "none";
         taskList.buttonWidth = 0;
         taskList.direction = "vertical";
         taskList.enabled = true;
         taskList.enableInitCallback = false;
         taskList.focusable = true;
         taskList.itemRendererName = "SrvTaskRenderer";
         taskList.spacing = 0;
         taskList.visible = true;
         try
         {
            taskList["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


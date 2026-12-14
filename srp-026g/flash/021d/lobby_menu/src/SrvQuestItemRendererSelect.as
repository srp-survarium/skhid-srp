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
   import survarium.controls.QuestItemRenderer;
   
   public dynamic class SrvQuestItemRendererSelect extends QuestItemRenderer
   {
      
      public function SrvQuestItemRendererSelect()
      {
         super();
         addFrameScript(0,this.frame1,3,this.frame4,7,this.frame8,11,this.frame12,21,this.frame22,31,this.frame32,41,this.frame42,51,this.frame52,61,this.frame62);
         this.__setProp_rewardBar_SrvQuestItemRendererSelect_conent_0();
         this.__setProp_taskList_SrvQuestItemRendererSelect_conent_0();
      }
      
      internal function __setProp_rewardBar_SrvQuestItemRendererSelect_conent_0() : *
      {
         try
         {
            rewardBar["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         rewardBar.autoSize = "none";
         rewardBar.buttonWidth = 0;
         rewardBar.direction = "horizontal";
         rewardBar.enabled = true;
         rewardBar.enableInitCallback = false;
         rewardBar.focusable = true;
         rewardBar.itemRendererName = "SrvRewardButton";
         rewardBar.spacing = 15;
         rewardBar.visible = true;
         try
         {
            rewardBar["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_taskList_SrvQuestItemRendererSelect_conent_0() : *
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
      
      internal function frame1() : *
      {
      }
      
      internal function frame4() : *
      {
         stop();
      }
      
      internal function frame8() : *
      {
         stop();
      }
      
      internal function frame12() : *
      {
         stop();
      }
      
      internal function frame22() : *
      {
         stop();
      }
      
      internal function frame32() : *
      {
         stop();
      }
      
      internal function frame42() : *
      {
         stop();
      }
      
      internal function frame52() : *
      {
         stop();
      }
      
      internal function frame62() : *
      {
         stop();
      }
   }
}


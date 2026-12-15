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
   
   public dynamic class SrvQuestItemRenderer extends QuestItemRenderer
   {
      
      public var __setPropDict:Dictionary = new Dictionary(true);
      
      public var __lastFrameProp:int = -1;
      
      public function SrvQuestItemRenderer()
      {
         super();
         addFrameScript(0,this.frame1,10,this.frame11,11,this.frame12,21,this.frame22);
         addEventListener(Event.FRAME_CONSTRUCTED,this.__setProp_handler,false,0,true);
      }
      
      internal function __setProp_rewardBar_SrvQuestItemRenderer_conent_0(param1:int) : *
      {
         if(rewardBar != null && param1 >= 1 && param1 <= 11 && (this.__setPropDict[rewardBar] == undefined || !(int(this.__setPropDict[rewardBar]) >= 1 && int(this.__setPropDict[rewardBar]) <= 11)))
         {
            this.__setPropDict[rewardBar] = param1;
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
      }
      
      internal function __setProp_rewardBar_SrvQuestItemRenderer_conent_11(param1:int) : *
      {
         if(rewardBar != null && param1 >= 12 && param1 <= 22 && (this.__setPropDict[rewardBar] == undefined || !(int(this.__setPropDict[rewardBar]) >= 12 && int(this.__setPropDict[rewardBar]) <= 22)))
         {
            this.__setPropDict[rewardBar] = param1;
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
            rewardBar.visible = false;
            try
            {
               rewardBar["componentInspectorSetting"] = false;
            }
            catch(e:Error)
            {
            }
         }
      }
      
      internal function __setProp_taskList_SrvQuestItemRenderer_conent_0(param1:int) : *
      {
         if(taskList != null && param1 >= 1 && param1 <= 11 && (this.__setPropDict[taskList] == undefined || !(int(this.__setPropDict[taskList]) >= 1 && int(this.__setPropDict[taskList]) <= 11)))
         {
            this.__setPropDict[taskList] = param1;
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
      
      internal function __setProp_taskList_SrvQuestItemRenderer_quest_icon_11(param1:int) : *
      {
         if(taskList != null && param1 >= 12 && param1 <= 22 && (this.__setPropDict[taskList] == undefined || !(int(this.__setPropDict[taskList]) >= 12 && int(this.__setPropDict[taskList]) <= 22)))
         {
            this.__setPropDict[taskList] = param1;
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
            taskList.visible = false;
            try
            {
               taskList["componentInspectorSetting"] = false;
            }
            catch(e:Error)
            {
            }
         }
      }
      
      internal function __setProp_handler(param1:Object) : *
      {
         var _loc2_:int = currentFrame;
         if(this.__lastFrameProp == _loc2_)
         {
            return;
         }
         this.__lastFrameProp = _loc2_;
         this.__setProp_rewardBar_SrvQuestItemRenderer_conent_0(_loc2_);
         this.__setProp_rewardBar_SrvQuestItemRenderer_conent_11(_loc2_);
         this.__setProp_taskList_SrvQuestItemRenderer_conent_0(_loc2_);
         this.__setProp_taskList_SrvQuestItemRenderer_quest_icon_11(_loc2_);
      }
      
      internal function frame1() : *
      {
      }
      
      internal function frame11() : *
      {
         stop();
      }
      
      internal function frame12() : *
      {
      }
      
      internal function frame22() : *
      {
         stop();
      }
   }
}


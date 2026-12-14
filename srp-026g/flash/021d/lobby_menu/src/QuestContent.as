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
   
   public dynamic class QuestContent extends MovieClip
   {
      
      public var scrollListReputations:DefaultScrollingListW;
      
      public var scrollList:DefaultScrollingListW;
      
      public function QuestContent()
      {
         super();
         this.__setProp_scrollList_questsContent_();
         this.__setProp_scrollListReputations_questsContent_();
      }
      
      internal function __setProp_scrollList_questsContent_() : *
      {
         try
         {
            this.scrollList["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         this.scrollList.enabled = true;
         this.scrollList.enableInitCallback = false;
         this.scrollList.focusable = false;
         this.scrollList.itemRendererName = "SrvQuestItemRenderer";
         this.scrollList.itemRendererInstanceName = "";
         this.scrollList.margin = 0;
         this.scrollList.inspectablePadding = {
            "top":0,
            "right":0,
            "bottom":0,
            "left":0
         };
         this.scrollList.rowHeight = 209;
         this.scrollList.scrollBar = "SrvScrollBar";
         this.scrollList.visible = true;
         this.scrollList.wrapping = "normal";
         try
         {
            this.scrollList["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_scrollListReputations_questsContent_() : *
      {
         try
         {
            this.scrollListReputations["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         this.scrollListReputations.enabled = true;
         this.scrollListReputations.enableInitCallback = false;
         this.scrollListReputations.focusable = false;
         this.scrollListReputations.itemRendererName = "SrvReputationRenderer";
         this.scrollListReputations.itemRendererInstanceName = "";
         this.scrollListReputations.margin = 0;
         this.scrollListReputations.inspectablePadding = {
            "top":0,
            "right":0,
            "bottom":0,
            "left":0
         };
         this.scrollListReputations.rowHeight = 102;
         this.scrollListReputations.scrollBar = "SrvScrollBar";
         this.scrollListReputations.visible = true;
         this.scrollListReputations.wrapping = "normal";
         try
         {
            this.scrollListReputations["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


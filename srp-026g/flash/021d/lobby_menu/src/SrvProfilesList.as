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
   import survarium.controls.ProfilesList;
   
   public dynamic class SrvProfilesList extends ProfilesList
   {
      
      public function SrvProfilesList()
      {
         super();
         this.__setProp_itemsTileList_SrvProfilesList_();
         this.__setProp_btnLock_SrvProfilesList_();
      }
      
      internal function __setProp_itemsTileList_SrvProfilesList_() : *
      {
         try
         {
            itemsTileList["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         itemsTileList.columnWidth = 395;
         itemsTileList.direction = "vertical";
         itemsTileList.draggable = false;
         itemsTileList.enabled = true;
         itemsTileList.enableInitCallback = false;
         itemsTileList.externalColumnCount = 0;
         itemsTileList.focusable = true;
         itemsTileList.itemRendererName = "ProfileItemRenderer";
         itemsTileList.itemRendererInstanceName = "";
         itemsTileList.margin = 0;
         itemsTileList.noIndexOnLostFocus = false;
         itemsTileList.inspectablePadding = {
            "top":0,
            "right":0,
            "bottom":0,
            "left":0
         };
         itemsTileList.rowHeight = 50;
         itemsTileList.scrollBar = "scroller";
         itemsTileList.scrollYPadding = 0;
         itemsTileList.visible = true;
         itemsTileList.wrapping = "normal";
         try
         {
            itemsTileList["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btnLock_SrvProfilesList_() : *
      {
         try
         {
            btnLock["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btnLock.autoRepeat = false;
         btnLock.autoSize = "none";
         btnLock.data = "";
         btnLock.enabled = true;
         btnLock.enableInitCallback = false;
         btnLock.focusable = true;
         btnLock.label = "";
         btnLock.selected = false;
         btnLock.tooltipRendererName = "";
         btnLock.toggle = true;
         btnLock.visible = true;
         try
         {
            btnLock["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


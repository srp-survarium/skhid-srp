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
   
   public dynamic class ItemSelector2 extends MovieClip
   {
      
      public var background:item_control_back;
      
      public var itemsTileList:FilterInventoryList;
      
      public function ItemSelector2()
      {
         super();
         this.__setProp_itemsTileList_ItemSelector2_();
      }
      
      internal function __setProp_itemsTileList_ItemSelector2_() : *
      {
         try
         {
            this.itemsTileList["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         this.itemsTileList.columnWidth = 125;
         this.itemsTileList.direction = "vertical";
         this.itemsTileList.draggable = false;
         this.itemsTileList.enabled = true;
         this.itemsTileList.enableInitCallback = false;
         this.itemsTileList.externalColumnCount = 0;
         this.itemsTileList.focusable = true;
         this.itemsTileList.itemRendererName = "SrvItemSelectSlot";
         this.itemsTileList.itemRendererInstanceName = "";
         this.itemsTileList.margin = 0;
         this.itemsTileList.noIndexOnLostFocus = false;
         this.itemsTileList.inspectablePadding = {
            "top":0,
            "right":0,
            "bottom":0,
            "left":0
         };
         this.itemsTileList.rowHeight = 84;
         this.itemsTileList.scrollBar = "SrvScrollBar";
         this.itemsTileList.scrollYPadding = 0;
         this.itemsTileList.visible = true;
         this.itemsTileList.wrapping = "normal";
         try
         {
            this.itemsTileList["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


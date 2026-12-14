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
   import survarium.controls.GangShop;
   
   public dynamic class SrvGangShop extends GangShop
   {
      
      public function SrvGangShop()
      {
         super();
         this.__setProp_btn_close_ShopGangTM_Layer0_0();
         this.__setProp_itemsTileList_ShopGangTM_Layer0_0();
         this.__setProp_inventoryTabPage_ShopGangTM_Layer0_0();
         this.__setProp_scrollBar_ShopGangTM_Layer0_0();
         this.__setProp_mainTabBar_ShopGangTM_Layer0_0();
         this.__setProp_sellersTabPage_ShopGangTM_Layer0_0();
      }
      
      internal function __setProp_btn_close_ShopGangTM_Layer0_0() : *
      {
         try
         {
            btn_close["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_close.autoRepeat = false;
         btn_close.autoSize = "none";
         btn_close.data = "";
         btn_close.enabled = true;
         btn_close.enableInitCallback = false;
         btn_close.focusable = true;
         btn_close.label = "";
         btn_close.selected = false;
         btn_close.tooltipRendererName = "";
         btn_close.toggle = false;
         btn_close.visible = true;
         try
         {
            btn_close["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_itemsTileList_ShopGangTM_Layer0_0() : *
      {
         try
         {
            itemsTileList["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         itemsTileList.columnWidth = 219;
         itemsTileList.direction = "vertical";
         itemsTileList.draggable = false;
         itemsTileList.enabled = true;
         itemsTileList.enableInitCallback = false;
         itemsTileList.externalColumnCount = 0;
         itemsTileList.focusable = true;
         itemsTileList.itemRendererName = "SrvInventoryItem";
         itemsTileList.itemRendererInstanceName = "";
         itemsTileList.margin = 0;
         itemsTileList.noIndexOnLostFocus = false;
         itemsTileList.inspectablePadding = {
            "top":0,
            "right":0,
            "bottom":0,
            "left":0
         };
         itemsTileList.rowHeight = 96;
         itemsTileList.scrollBar = "";
         itemsTileList.scrollYPadding = -10;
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
      
      internal function __setProp_inventoryTabPage_ShopGangTM_Layer0_0() : *
      {
         try
         {
            inventoryTabPage["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         inventoryTabPage.autoSize = "none";
         inventoryTabPage.buttonWidth = 120;
         inventoryTabPage.direction = "horizontal";
         inventoryTabPage.enabled = true;
         inventoryTabPage.enableInitCallback = false;
         inventoryTabPage.focusable = true;
         inventoryTabPage.itemRendererName = "SrvInventoryTabButton";
         inventoryTabPage.spacing = -11;
         inventoryTabPage.visible = true;
         try
         {
            inventoryTabPage["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_scrollBar_ShopGangTM_Layer0_0() : *
      {
         try
         {
            scrollBar["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         scrollBar.enabled = true;
         scrollBar.enableInitCallback = false;
         scrollBar.minThumbSize = 10;
         scrollBar.offsetBottom = 0;
         scrollBar.offsetTop = 0;
         scrollBar.scrollTarget = "itemsTileList";
         scrollBar.trackMode = "scrollPage";
         scrollBar.visible = true;
         try
         {
            scrollBar["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_mainTabBar_ShopGangTM_Layer0_0() : *
      {
         try
         {
            mainTabBar["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         mainTabBar.autoSize = "none";
         mainTabBar.buttonWidth = 120;
         mainTabBar.direction = "horizontal";
         mainTabBar.enabled = true;
         mainTabBar.enableInitCallback = false;
         mainTabBar.focusable = true;
         mainTabBar.itemRendererName = "SrvInventoryTabButton";
         mainTabBar.spacing = -11;
         mainTabBar.visible = true;
         try
         {
            mainTabBar["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_sellersTabPage_ShopGangTM_Layer0_0() : *
      {
         try
         {
            sellersTabPage["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         sellersTabPage.autoSize = "none";
         sellersTabPage.buttonWidth = 112;
         sellersTabPage.direction = "horizontal";
         sellersTabPage.enabled = true;
         sellersTabPage.enableInitCallback = false;
         sellersTabPage.focusable = true;
         sellersTabPage.itemRendererName = "SellerItemRenderer";
         sellersTabPage.spacing = 0;
         sellersTabPage.visible = true;
         try
         {
            sellersTabPage["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


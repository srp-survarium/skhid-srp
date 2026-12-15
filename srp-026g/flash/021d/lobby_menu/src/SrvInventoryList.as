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
   import survarium.controls.InventoryList;
   
   public dynamic class SrvInventoryList extends InventoryList
   {
      
      public function SrvInventoryList()
      {
         super();
         this.__setProp_btn_wear_InventoryListTM_buttona_0();
         this.__setProp_btn_sell_InventoryListTM_buttona_0();
         this.__setProp_btn_close2_InventoryListTM_buttona_0();
         this.__setProp_btn_fix_InventoryListTM_buttona_0();
         this.__setProp_itemsTileList_InventoryListTM_Layer2_0();
         this.__setProp_scrollBar_InventoryListTM_Layer2_0();
         this.__setProp_mainTabBar_InventoryListTM_Layer2_0();
         this.__setProp_checkbox_all_traders_InventoryListTM_Layer2_0();
         this.__setProp_sellersTabPage_InventoryListTM_Layer2_0();
         this.__setProp_inventoryTabPage_InventoryListTM_Layer2_0();
         this.__setProp_sortTab_InventoryListTM_();
      }
      
      internal function __setProp_btn_wear_InventoryListTM_buttona_0() : *
      {
         try
         {
            btn_wear["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_wear.autoRepeat = false;
         btn_wear.autoSize = "none";
         btn_wear.data = "";
         btn_wear.enabled = true;
         btn_wear.enableInitCallback = false;
         btn_wear.focusable = true;
         btn_wear.label = "Надеть";
         btn_wear.selected = false;
         btn_wear.toggle = false;
         btn_wear.visible = true;
         try
         {
            btn_wear["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_sell_InventoryListTM_buttona_0() : *
      {
         try
         {
            btn_sell["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_sell.autoRepeat = false;
         btn_sell.autoSize = "none";
         btn_sell.data = "";
         btn_sell.enabled = true;
         btn_sell.enableInitCallback = false;
         btn_sell.focusable = true;
         btn_sell.label = "Продать";
         btn_sell.selected = false;
         btn_sell.toggle = false;
         btn_sell.visible = true;
         try
         {
            btn_sell["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_close2_InventoryListTM_buttona_0() : *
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
         btn_close2.enabled = true;
         btn_close2.enableInitCallback = false;
         btn_close2.focusable = true;
         btn_close2.label = "Закрыть";
         btn_close2.selected = false;
         btn_close2.toggle = false;
         btn_close2.visible = true;
         try
         {
            btn_close2["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_fix_InventoryListTM_buttona_0() : *
      {
         try
         {
            btn_fix["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_fix.autoRepeat = false;
         btn_fix.autoSize = "none";
         btn_fix.data = "";
         btn_fix.enabled = true;
         btn_fix.enableInitCallback = false;
         btn_fix.focusable = true;
         btn_fix.label = "Надеть";
         btn_fix.selected = false;
         btn_fix.toggle = false;
         btn_fix.visible = true;
         try
         {
            btn_fix["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_itemsTileList_InventoryListTM_Layer2_0() : *
      {
         try
         {
            itemsTileList["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         itemsTileList.columnWidth = 183;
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
         itemsTileList.rowHeight = 132;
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
      
      internal function __setProp_scrollBar_InventoryListTM_Layer2_0() : *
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
      
      internal function __setProp_mainTabBar_InventoryListTM_Layer2_0() : *
      {
         try
         {
            mainTabBar["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         mainTabBar.autoSize = "none";
         mainTabBar.buttonWidth = 260;
         mainTabBar.direction = "horizontal";
         mainTabBar.enabled = true;
         mainTabBar.enableInitCallback = false;
         mainTabBar.focusable = true;
         mainTabBar.itemRendererName = "SrvInventoryTabButton";
         mainTabBar.spacing = 0;
         mainTabBar.visible = true;
         try
         {
            mainTabBar["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_checkbox_all_traders_InventoryListTM_Layer2_0() : *
      {
         try
         {
            checkbox_all_traders["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         checkbox_all_traders.autoSize = "none";
         checkbox_all_traders.data = "";
         checkbox_all_traders.enabled = true;
         checkbox_all_traders.enableInitCallback = false;
         checkbox_all_traders.focusable = true;
         checkbox_all_traders.label = "Все группировки";
         checkbox_all_traders.selected = false;
         checkbox_all_traders.visible = true;
         try
         {
            checkbox_all_traders["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_sellersTabPage_InventoryListTM_Layer2_0() : *
      {
         try
         {
            sellersTabPage["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         sellersTabPage.autoSize = "none";
         sellersTabPage.buttonWidth = 90;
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
      
      internal function __setProp_inventoryTabPage_InventoryListTM_Layer2_0() : *
      {
         try
         {
            inventoryTabPage["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         inventoryTabPage.autoSize = "none";
         inventoryTabPage.buttonWidth = 95;
         inventoryTabPage.direction = "horizontal";
         inventoryTabPage.enabled = true;
         inventoryTabPage.enableInitCallback = false;
         inventoryTabPage.focusable = true;
         inventoryTabPage.itemRendererName = "SrvCategoryTab";
         inventoryTabPage.spacing = 0;
         inventoryTabPage.visible = true;
         try
         {
            inventoryTabPage["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_sortTab_InventoryListTM_() : *
      {
         try
         {
            sortTab["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         sortTab.autoSize = "none";
         sortTab.buttonWidth = 152;
         sortTab.direction = "horizontal";
         sortTab.enabled = true;
         sortTab.enableInitCallback = false;
         sortTab.focusable = true;
         sortTab.itemRendererName = "SvButton4";
         sortTab.spacing = 3;
         sortTab.visible = true;
         try
         {
            sortTab["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


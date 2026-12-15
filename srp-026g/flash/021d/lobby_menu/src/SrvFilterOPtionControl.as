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
   import survarium.controls.OptionFilterControl;
   
   public dynamic class SrvFilterOPtionControl extends OptionFilterControl
   {
      
      public function SrvFilterOPtionControl()
      {
         super();
         this.__setProp_checkbox_enabled_items_SrvFilterOptionControl_unused_button_0();
         this.__setProp_filterList_SrvFilterOptionControl_();
         this.__setProp_btn_selectall_SrvFilterOptionControl_();
         this.__setProp_filterList2_SrvFilterOptionControl_();
      }
      
      internal function __setProp_checkbox_enabled_items_SrvFilterOptionControl_unused_button_0() : *
      {
         try
         {
            checkbox_enabled_items["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         checkbox_enabled_items.autoSize = "none";
         checkbox_enabled_items.data = "";
         checkbox_enabled_items.enabled = false;
         checkbox_enabled_items.enableInitCallback = false;
         checkbox_enabled_items.focusable = true;
         checkbox_enabled_items.label = "Скрывать недоступные предметы";
         checkbox_enabled_items.selected = false;
         checkbox_enabled_items.visible = false;
         try
         {
            checkbox_enabled_items["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_filterList_SrvFilterOptionControl_() : *
      {
         try
         {
            filterList["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         filterList.columnWidth = 155;
         filterList.direction = "horizontal";
         filterList.enabled = true;
         filterList.enableInitCallback = false;
         filterList.externalColumnCount = 0;
         filterList.focusable = true;
         filterList.itemRendererName = "FilterItemRenderer";
         filterList.itemRendererInstanceName = "";
         filterList.margin = 0;
         filterList.inspectablePadding = {
            "top":0,
            "right":0,
            "bottom":0,
            "left":0
         };
         filterList.rowHeight = 26;
         filterList.scrollBar = "";
         filterList.visible = true;
         filterList.wrapping = "normal";
         try
         {
            filterList["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_selectall_SrvFilterOptionControl_() : *
      {
         try
         {
            btn_selectall["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_selectall.autoRepeat = false;
         btn_selectall.autoSize = "none";
         btn_selectall.data = "";
         btn_selectall.enabled = false;
         btn_selectall.enableInitCallback = false;
         btn_selectall.focusable = true;
         btn_selectall.label = "Все";
         btn_selectall.selected = false;
         btn_selectall.toggle = false;
         btn_selectall.visible = false;
         try
         {
            btn_selectall["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_filterList2_SrvFilterOptionControl_() : *
      {
         try
         {
            filterList2["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         filterList2.columnWidth = 64;
         filterList2.direction = "vertical";
         filterList2.enabled = true;
         filterList2.enableInitCallback = false;
         filterList2.externalColumnCount = 0;
         filterList2.focusable = true;
         filterList2.itemRendererName = "FilterItemRendererShort";
         filterList2.itemRendererInstanceName = "";
         filterList2.margin = 0;
         filterList2.inspectablePadding = {
            "top":0,
            "right":0,
            "bottom":0,
            "left":0
         };
         filterList2.rowHeight = 33;
         filterList2.scrollBar = "";
         filterList2.visible = true;
         filterList2.wrapping = "normal";
         try
         {
            filterList2["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


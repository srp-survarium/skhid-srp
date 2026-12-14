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
   import survarium.controls.ItemCard;
   
   public dynamic class SrvSelectedItemControl extends ItemCard
   {
      
      public function SrvSelectedItemControl()
      {
         super();
         this.__setProp_modificatorList_SelectedItemControlCard_();
         this.__setProp_btn_show_l_SelectedItemControlCard_();
         this.__setProp_btn_show_r_SelectedItemControlCard_();
         this.__setProp_option_stepper_SelectedItemControlCard_();
         this.__setProp_btn_context3_SelectedItemControlCard_();
         this.__setProp_btn_close_SelectedItemControlCard_();
         this.__setProp_btn_context4_SelectedItemControlCard_();
         this.__setProp_label_cost_SelectedItemControlCard_();
         this.__setProp_btn_cancel_SelectedItemControlCard_();
         this.__setProp_btn_context2_SelectedItemControlCard_();
         this.__setProp_btn_context1_SelectedItemControlCard_();
      }
      
      internal function __setProp_modificatorList_SelectedItemControlCard_() : *
      {
         try
         {
            modificatorList["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         modificatorList.columnWidth = 45;
         modificatorList.direction = "horizontal";
         modificatorList.enabled = true;
         modificatorList.enableInitCallback = false;
         modificatorList.externalColumnCount = 0;
         modificatorList.focusable = true;
         modificatorList.itemRendererName = "ModificatorItemRednerer";
         modificatorList.itemRendererInstanceName = "";
         modificatorList.margin = 0;
         modificatorList.noIndexOnLostFocus = false;
         modificatorList.inspectablePadding = {
            "top":0,
            "right":0,
            "bottom":0,
            "left":0
         };
         modificatorList.rowHeight = 40;
         modificatorList.scrollBar = "";
         modificatorList.visible = true;
         modificatorList.wrapping = "normal";
         try
         {
            modificatorList["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_show_l_SelectedItemControlCard_() : *
      {
         try
         {
            btn_show_l["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_show_l.autoRepeat = false;
         btn_show_l.autoSize = "none";
         btn_show_l.data = "";
         btn_show_l.enabled = true;
         btn_show_l.enableInitCallback = false;
         btn_show_l.focusable = true;
         btn_show_l.label = "Установить";
         btn_show_l.selected = false;
         btn_show_l.toggle = false;
         btn_show_l.visible = false;
         try
         {
            btn_show_l["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_show_r_SelectedItemControlCard_() : *
      {
         try
         {
            btn_show_r["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_show_r.autoRepeat = false;
         btn_show_r.autoSize = "none";
         btn_show_r.data = "";
         btn_show_r.enabled = true;
         btn_show_r.enableInitCallback = false;
         btn_show_r.focusable = true;
         btn_show_r.label = "Установить";
         btn_show_r.selected = false;
         btn_show_r.toggle = false;
         btn_show_r.visible = false;
         try
         {
            btn_show_r["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_option_stepper_SelectedItemControlCard_() : *
      {
         try
         {
            option_stepper["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         option_stepper.editable = false;
         option_stepper.enabled = true;
         option_stepper.enableInitCallback = false;
         option_stepper.focusable = true;
         option_stepper.maximum = 10;
         option_stepper.minimum = 0;
         option_stepper.stepSize = 1;
         option_stepper.value = 0;
         option_stepper.visible = false;
         try
         {
            option_stepper["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_context3_SelectedItemControlCard_() : *
      {
         try
         {
            btn_context3["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_context3.autoRepeat = false;
         btn_context3.autoSize = "none";
         btn_context3.data = "";
         btn_context3.enabled = true;
         btn_context3.enableInitCallback = false;
         btn_context3.focusable = true;
         btn_context3.label = "Установить";
         btn_context3.selected = false;
         btn_context3.toggle = false;
         btn_context3.visible = true;
         try
         {
            btn_context3["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_close_SelectedItemControlCard_() : *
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
         btn_close.label = "Установить";
         btn_close.selected = false;
         btn_close.toggle = false;
         btn_close.visible = false;
         try
         {
            btn_close["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_context4_SelectedItemControlCard_() : *
      {
         try
         {
            btn_context4["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_context4.autoRepeat = false;
         btn_context4.autoSize = "none";
         btn_context4.data = "";
         btn_context4.enabled = true;
         btn_context4.enableInitCallback = false;
         btn_context4.focusable = true;
         btn_context4.label = "Установить";
         btn_context4.selected = false;
         btn_context4.toggle = false;
         btn_context4.visible = false;
         try
         {
            btn_context4["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_label_cost_SelectedItemControlCard_() : *
      {
         try
         {
            label_cost["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         label_cost.autoSize = "none";
         label_cost.enabled = false;
         label_cost.enableInitCallback = false;
         label_cost.text = "";
         label_cost.visible = true;
         try
         {
            label_cost["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_cancel_SelectedItemControlCard_() : *
      {
         try
         {
            btn_cancel["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_cancel.autoRepeat = false;
         btn_cancel.autoSize = "none";
         btn_cancel.data = "";
         btn_cancel.enabled = true;
         btn_cancel.enableInitCallback = false;
         btn_cancel.focusable = true;
         btn_cancel.label = "Установить";
         btn_cancel.selected = false;
         btn_cancel.toggle = false;
         btn_cancel.visible = false;
         try
         {
            btn_cancel["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_context2_SelectedItemControlCard_() : *
      {
         try
         {
            btn_context2["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_context2.autoRepeat = false;
         btn_context2.autoSize = "none";
         btn_context2.data = "";
         btn_context2.enabled = true;
         btn_context2.enableInitCallback = false;
         btn_context2.focusable = true;
         btn_context2.label = "Чинить";
         btn_context2.selected = false;
         btn_context2.toggle = false;
         btn_context2.visible = true;
         try
         {
            btn_context2["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_context1_SelectedItemControlCard_() : *
      {
         try
         {
            btn_context1["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_context1.autoRepeat = false;
         btn_context1.autoSize = "none";
         btn_context1.data = "";
         btn_context1.enabled = true;
         btn_context1.enableInitCallback = false;
         btn_context1.focusable = true;
         btn_context1.label = "Купить";
         btn_context1.selected = false;
         btn_context1.toggle = false;
         btn_context1.visible = true;
         try
         {
            btn_context1["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


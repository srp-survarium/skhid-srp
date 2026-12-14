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
   import survarium.ammo.AmmoShareElement;
   
   public dynamic class SrvAmmoShareElement extends AmmoShareElement
   {
      
      public function SrvAmmoShareElement()
      {
         super();
         addFrameScript(0,this.frame1);
         this.__setProp_btnAutoBuy_SrvAmmoShareElement_Layer1_0();
         this.__setProp_slider_SrvAmmoShareElement_Layer2_0();
         this.__setProp_stepper_storage_SrvAmmoShareElement_Layer2_0();
         this.__setProp_upBtn_SrvAmmoShareElement_Layer2_0();
         this.__setProp_label_cost_SrvAmmoShareElement_Layer2_0();
         this.__setProp_stepper_backpack_SrvAmmoShareElement_Layer2_0();
      }
      
      internal function __setProp_btnAutoBuy_SrvAmmoShareElement_Layer1_0() : *
      {
         try
         {
            btnAutoBuy["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btnAutoBuy.autoRepeat = false;
         btnAutoBuy.autoSize = "none";
         btnAutoBuy.data = "";
         btnAutoBuy.enabled = true;
         btnAutoBuy.enableInitCallback = false;
         btnAutoBuy.focusable = true;
         btnAutoBuy.label = "";
         btnAutoBuy.selected = false;
         btnAutoBuy.tooltipRendererName = "SrvProfileTipRenderer";
         btnAutoBuy.toggle = true;
         btnAutoBuy.visible = false;
         try
         {
            btnAutoBuy["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_slider_SrvAmmoShareElement_Layer2_0() : *
      {
         try
         {
            slider["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         slider.enabled = true;
         slider.enableInitCallback = false;
         slider.focusable = true;
         slider.liveDragging = true;
         slider.maximum = 100;
         slider.minimum = 0;
         slider.offsetLeft = 1;
         slider.offsetRight = 1;
         slider.snapInterval = 0;
         slider.snapping = true;
         slider.value = 0;
         slider.visible = true;
         try
         {
            slider["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_stepper_storage_SrvAmmoShareElement_Layer2_0() : *
      {
         try
         {
            stepper_storage["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         stepper_storage.enabled = false;
         stepper_storage.enableInitCallback = false;
         stepper_storage.focusable = true;
         stepper_storage.maximum = 0;
         stepper_storage.minimum = 0;
         stepper_storage.stepSize = 1;
         stepper_storage.value = 0;
         stepper_storage.visible = false;
         try
         {
            stepper_storage["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_upBtn_SrvAmmoShareElement_Layer2_0() : *
      {
         try
         {
            upBtn["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         upBtn.autoRepeat = false;
         upBtn.autoSize = "none";
         upBtn.data = "";
         upBtn.enabled = true;
         upBtn.enableInitCallback = false;
         upBtn.focusable = true;
         upBtn.label = "";
         upBtn.selected = false;
         upBtn.tooltipRendererName = "SrvProfileTipRenderer";
         upBtn.toggle = false;
         upBtn.visible = false;
         try
         {
            upBtn["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_label_cost_SrvAmmoShareElement_Layer2_0() : *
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
         label_cost.visible = false;
         try
         {
            label_cost["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_stepper_backpack_SrvAmmoShareElement_Layer2_0() : *
      {
         try
         {
            stepper_backpack["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         stepper_backpack.enabled = false;
         stepper_backpack.enableInitCallback = false;
         stepper_backpack.focusable = true;
         stepper_backpack.maximum = 0;
         stepper_backpack.minimum = 0;
         stepper_backpack.stepSize = 1;
         stepper_backpack.value = 0;
         stepper_backpack.visible = false;
         try
         {
            stepper_backpack["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function frame1() : *
      {
         stop();
      }
   }
}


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
   import survarium.ammo.ItemCountControl;
   
   public dynamic class SrvItemCountControl extends ItemCountControl
   {
      
      public function SrvItemCountControl()
      {
         super();
         this.__setProp_stepper_storage_SrvItemCountControl_();
         this.__setProp_stepper_backpack_SrvItemCountControl_();
      }
      
      internal function __setProp_stepper_storage_SrvItemCountControl_() : *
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
         stepper_storage.visible = true;
         try
         {
            stepper_storage["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_stepper_backpack_SrvItemCountControl_() : *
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
         stepper_backpack.visible = true;
         try
         {
            stepper_backpack["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


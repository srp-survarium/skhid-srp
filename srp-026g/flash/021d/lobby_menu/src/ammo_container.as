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
   import survarium.ammo.AmmoContainer;
   
   public dynamic class ammo_container extends AmmoContainer
   {
      
      public function ammo_container()
      {
         super();
         this.__setProp_btn_apply_ammo_container_();
         this.__setProp_btn_cancel_ammo_container_();
      }
      
      internal function __setProp_btn_apply_ammo_container_() : *
      {
         try
         {
            btn_apply["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_apply.autoRepeat = false;
         btn_apply.autoSize = "none";
         btn_apply.data = "";
         btn_apply.enabled = true;
         btn_apply.enableInitCallback = false;
         btn_apply.focusable = true;
         btn_apply.label = "apply";
         btn_apply.selected = false;
         btn_apply.toggle = false;
         btn_apply.visible = true;
         try
         {
            btn_apply["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_cancel_ammo_container_() : *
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
         btn_cancel.label = "apply";
         btn_cancel.selected = false;
         btn_cancel.toggle = false;
         btn_cancel.visible = true;
         try
         {
            btn_cancel["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


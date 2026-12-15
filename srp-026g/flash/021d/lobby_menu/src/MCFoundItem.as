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
   
   public dynamic class MCFoundItem extends MovieClip
   {
      
      public var itemSlot:PaperDollSlot_victory;
      
      public var itemCircle:MovieClip;
      
      public var iconContainer:MovieClip;
      
      public function MCFoundItem()
      {
         super();
         this.__setProp_itemSlot_MCFoundItem_();
      }
      
      internal function __setProp_itemSlot_MCFoundItem_() : *
      {
         try
         {
            this.itemSlot["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         this.itemSlot.visible = true;
         try
         {
            this.itemSlot["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


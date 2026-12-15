package lobby_menu_fla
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
   
   public dynamic class quests_contetn_266 extends MovieClip
   {
      
      public var list1:DefaultButtonBar;
      
      public var list2:DefaultButtonBar;
      
      public function quests_contetn_266()
      {
         super();
         this.__setProp_list1_quests_contetn_();
         this.__setProp_list2_quests_contetn_();
      }
      
      internal function __setProp_list1_quests_contetn_() : *
      {
         try
         {
            this.list1["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         this.list1.autoSize = "none";
         this.list1.buttonWidth = 120;
         this.list1.direction = "vertical";
         this.list1.enabled = true;
         this.list1.enableInitCallback = false;
         this.list1.focusable = true;
         this.list1.itemRendererName = "SrvInventoryTabButton";
         this.list1.spacing = 0;
         this.list1.visible = true;
         try
         {
            this.list1["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_list2_quests_contetn_() : *
      {
         try
         {
            this.list2["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         this.list2.autoSize = "none";
         this.list2.buttonWidth = 120;
         this.list2.direction = "vertical";
         this.list2.enabled = true;
         this.list2.enableInitCallback = false;
         this.list2.focusable = true;
         this.list2.itemRendererName = "SrvInventoryTabButton";
         this.list2.spacing = 0;
         this.list2.visible = true;
         try
         {
            this.list2["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


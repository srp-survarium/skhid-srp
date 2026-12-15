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
   
   public dynamic class frinds_list_search_clip_94 extends MovieClip
   {
      
      public var btn_close:ButtonCloseWindow2;
      
      public var btn_cancel:SvButton2;
      
      public var textFieldLabel:TextField;
      
      public var text_inpput:TextInputFriendName;
      
      public var btn_add:SvButton2;
      
      public var playersList2:SrvInventoryListcopy;
      
      public function frinds_list_search_clip_94()
      {
         super();
         this.__setProp_playersList2_frinds_list_search_clip_Layer1_0();
         this.__setProp_btn_add_frinds_list_search_clip_Layer1_0();
         this.__setProp_btn_cancel_frinds_list_search_clip_Layer1_0();
         this.__setProp_text_inpput_frinds_list_search_clip_Layer1_0();
      }
      
      internal function __setProp_playersList2_frinds_list_search_clip_Layer1_0() : *
      {
         try
         {
            this.playersList2["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         this.playersList2.columnWidth = 250;
         this.playersList2.direction = "vertical";
         this.playersList2.draggable = false;
         this.playersList2.enabled = true;
         this.playersList2.enableInitCallback = false;
         this.playersList2.externalColumnCount = 0;
         this.playersList2.focusable = true;
         this.playersList2.itemRendererName = "SrvFriendListRenderSearch";
         this.playersList2.itemRendererInstanceName = "";
         this.playersList2.margin = 0;
         this.playersList2.inspectablePadding = {
            "top":0,
            "right":0,
            "bottom":0,
            "left":0
         };
         this.playersList2.rowHeight = 25;
         this.playersList2.scrollBar = "";
         this.playersList2.visible = true;
         this.playersList2.wrapping = "normal";
         try
         {
            this.playersList2["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_add_frinds_list_search_clip_Layer1_0() : *
      {
         try
         {
            this.btn_add["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         this.btn_add.autoRepeat = false;
         this.btn_add.autoSize = "none";
         this.btn_add.data = "";
         this.btn_add.enabled = true;
         this.btn_add.enableInitCallback = false;
         this.btn_add.focusable = true;
         this.btn_add.label = "fdsdfsdf";
         this.btn_add.selected = false;
         this.btn_add.toggle = true;
         this.btn_add.visible = true;
         try
         {
            this.btn_add["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_cancel_frinds_list_search_clip_Layer1_0() : *
      {
         try
         {
            this.btn_cancel["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         this.btn_cancel.autoRepeat = false;
         this.btn_cancel.autoSize = "none";
         this.btn_cancel.data = "";
         this.btn_cancel.enabled = true;
         this.btn_cancel.enableInitCallback = false;
         this.btn_cancel.focusable = true;
         this.btn_cancel.label = "sfsdfsd";
         this.btn_cancel.selected = false;
         this.btn_cancel.toggle = true;
         this.btn_cancel.visible = true;
         try
         {
            this.btn_cancel["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_text_inpput_frinds_list_search_clip_Layer1_0() : *
      {
         try
         {
            this.text_inpput["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         this.text_inpput.actAsButton = true;
         this.text_inpput.defaultText = "";
         this.text_inpput.displayAsPassword = false;
         this.text_inpput.editable = true;
         this.text_inpput.enabled = true;
         this.text_inpput.enableInitCallback = false;
         this.text_inpput.focusable = true;
         this.text_inpput.maxChars = 120;
         this.text_inpput.text = "";
         this.text_inpput.visible = true;
         try
         {
            this.text_inpput["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


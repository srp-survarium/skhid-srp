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
   import survarium.chat.LobbyChatTab;
   
   public dynamic class SrvChatTab extends LobbyChatTab
   {
      
      public function SrvChatTab()
      {
         super();
         this.__setProp_btn_send_SrvChatTab_();
         this.__setProp_text_inpput_SrvChatTab_Layer1_0();
         this.__setProp_text_chat_SrvChatTab_Layer4_0();
         this.__setProp_labelTextField_SrvChatTab_Layer2_0();
         this.__setProp_btn_close_SrvChatTab_();
         this.__setProp_btn_hide_SrvChatTab_();
      }
      
      internal function __setProp_btn_send_SrvChatTab_() : *
      {
         try
         {
            btn_send["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_send.autoRepeat = false;
         btn_send.autoSize = "none";
         btn_send.data = "";
         btn_send.enabled = false;
         btn_send.enableInitCallback = false;
         btn_send.focusable = true;
         btn_send.label = "k";
         btn_send.selected = false;
         btn_send.toggle = false;
         btn_send.visible = false;
         try
         {
            btn_send["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_text_inpput_SrvChatTab_Layer1_0() : *
      {
         try
         {
            text_inpput["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         text_inpput.actAsButton = true;
         text_inpput.defaultText = "enter message";
         text_inpput.displayAsPassword = false;
         text_inpput.editable = true;
         text_inpput.enabled = true;
         text_inpput.enableInitCallback = false;
         text_inpput.focusable = true;
         text_inpput.maxChars = 120;
         text_inpput.text = "";
         text_inpput.visible = true;
         try
         {
            text_inpput["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_text_chat_SrvChatTab_Layer4_0() : *
      {
         try
         {
            text_chat["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         text_chat.actAsButton = false;
         text_chat.defaultText = "";
         text_chat.displayAsPassword = false;
         text_chat.editable = false;
         text_chat.enabled = true;
         text_chat.enableInitCallback = false;
         text_chat.focusable = true;
         text_chat.maxChars = 0;
         text_chat.minThumbSize = 15;
         text_chat.scrollBar = "SrvScrollBar";
         text_chat.text = "";
         text_chat.thumbOffset = {
            "top":0,
            "bottom":0
         };
         text_chat.visible = true;
         try
         {
            text_chat["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_labelTextField_SrvChatTab_Layer2_0() : *
      {
         try
         {
            labelTextField["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         labelTextField.text = "";
         try
         {
            labelTextField["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_close_SrvChatTab_() : *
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
      
      internal function __setProp_btn_hide_SrvChatTab_() : *
      {
         try
         {
            btn_hide["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_hide.autoRepeat = false;
         btn_hide.autoSize = "none";
         btn_hide.data = "";
         btn_hide.enabled = true;
         btn_hide.enableInitCallback = false;
         btn_hide.focusable = true;
         btn_hide.label = "";
         btn_hide.selected = false;
         btn_hide.tooltipRendererName = "";
         btn_hide.toggle = false;
         btn_hide.visible = true;
         try
         {
            btn_hide["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}


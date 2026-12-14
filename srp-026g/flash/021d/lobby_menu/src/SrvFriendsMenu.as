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
   import survarium.friends.FriendsMenu;
   
   public dynamic class SrvFriendsMenu extends FriendsMenu
   {
      
      public function SrvFriendsMenu()
      {
         super();
         this.__setProp_playersList_friendsMenu_Layer1_0();
         this.__setProp_friendsTab_friendsMenu_Layer1_0();
         this.__setProp_btn_friend_friendsMenu_Layer1_0();
         this.__setProp_btn_close2_friendsMenu_Layer1_0();
         this.__setProp_btn_filter_friendsMenu_Layer1_0();
         this.__setProp_text_inpput_friendsMenu_Layer1_0();
         this.__setProp_btn_find_friendsMenu_Layer4_0();
      }
      
      internal function __setProp_playersList_friendsMenu_Layer1_0() : *
      {
         try
         {
            playersList["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         playersList.draggable = false;
         playersList.enabled = true;
         playersList.enableInitCallback = false;
         playersList.focusable = true;
         playersList.itemRendererName = "SrvFriendListRender";
         playersList.itemRendererInstanceName = "";
         playersList.margin = 2;
         playersList.inspectablePadding = {
            "top":0,
            "right":0,
            "bottom":0,
            "left":0
         };
         playersList.rowHeight = 35;
         playersList.scrollBar = "";
         playersList.scrollYPadding = 0;
         playersList.visible = true;
         playersList.wrapping = "normal";
         try
         {
            playersList["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_friendsTab_friendsMenu_Layer1_0() : *
      {
         try
         {
            friendsTab["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         friendsTab.autoSize = "none";
         friendsTab.buttonWidth = 113;
         friendsTab.direction = "horizontal";
         friendsTab.enabled = true;
         friendsTab.enableInitCallback = false;
         friendsTab.focusable = true;
         friendsTab.itemRendererName = "UniTabButtonSmall";
         friendsTab.spacing = 10;
         friendsTab.visible = true;
         try
         {
            friendsTab["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_friend_friendsMenu_Layer1_0() : *
      {
         try
         {
            btn_friend["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_friend.autoRepeat = false;
         btn_friend.autoSize = "none";
         btn_friend.data = "";
         btn_friend.enabled = true;
         btn_friend.enableInitCallback = false;
         btn_friend.focusable = true;
         btn_friend.label = "Добавить";
         btn_friend.selected = false;
         btn_friend.toggle = false;
         btn_friend.visible = true;
         try
         {
            btn_friend["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_btn_close2_friendsMenu_Layer1_0() : *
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
      
      internal function __setProp_btn_filter_friendsMenu_Layer1_0() : *
      {
         try
         {
            btn_filter["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_filter.autoRepeat = false;
         btn_filter.autoSize = "none";
         btn_filter.data = "";
         btn_filter.enabled = true;
         btn_filter.enableInitCallback = false;
         btn_filter.focusable = true;
         btn_filter.label = "";
         btn_filter.selected = false;
         btn_filter.tooltipRendererName = "SrvProfileTipRenderer";
         btn_filter.toggle = true;
         btn_filter.visible = false;
         try
         {
            btn_filter["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
      
      internal function __setProp_text_inpput_friendsMenu_Layer1_0() : *
      {
         try
         {
            text_inpput["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         text_inpput.actAsButton = true;
         text_inpput.defaultText = "";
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
      
      internal function __setProp_btn_find_friendsMenu_Layer4_0() : *
      {
         try
         {
            btn_find["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         btn_find.autoRepeat = false;
         btn_find.autoSize = "none";
         btn_find.data = "";
         btn_find.enabled = false;
         btn_find.enableInitCallback = false;
         btn_find.focusable = true;
         btn_find.label = "_";
         btn_find.selected = false;
         btn_find.toggle = false;
         btn_find.visible = false;
         try
         {
            btn_find["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}

